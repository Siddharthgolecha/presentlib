use presentlib_ir::model3d::{
    ModelAmbientLight, ModelColor, ModelDirectionalLight, ModelLight, ModelLighting,
    ModelPointLight, ModelProjection, ModelRatio, ModelRotation, ModelSpotLight, ModelView,
    NAMESPACE, RELATIONSHIP,
};

use super::pic::extract_asset;
use super::scope::{ParseContext, SlideScope};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn is_model_frame(frame: &XmlNode) -> bool {
    frame
        .child("graphic")
        .and_then(|node| node.child("graphicData"))
        .and_then(|node| node.attr("uri"))
        == Some(NAMESPACE)
}

pub(super) fn parse(
    frame: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let props = frame
        .child("nvGraphicFramePr")
        .and_then(|node| node.child("cNvPr"));
    let (spid, name) = SlideScope::identity(props);
    let model = frame
        .child("graphic")?
        .child("graphicData")?
        .child("model3d")?;
    let embedded = |node: &XmlNode| {
        node.attr("r:embed")
            .or_else(|| node.attr("embed"))
            .map(ToOwned::to_owned)
    };
    let model_path = embedded(model)
        .filter(|rid| {
            scope
                .rels
                .get(rid)
                .is_some_and(|rel| rel.rel_type == RELATIONSHIP)
        })
        .and_then(|rid| extract_asset(&rid, scope, ctx))
        .filter(|path| path.ends_with(".glb"));
    let poster_path = model
        .child("raster")
        .and_then(|node| node.child("blip"))
        .and_then(embedded)
        .and_then(|rid| extract_asset(&rid, scope, ctx))
        .filter(|path| path.ends_with(".png"));
    let (Some(asset_rel_path), Some(poster_rel_path)) = (model_path, poster_path) else {
        scope.warn(
            ctx,
            name,
            "am3d:model3d",
            "Native 3D model or PNG poster is missing or unsupported".into(),
        );
        return None;
    };
    let rot = model.child("trans").and_then(|node| node.child("rot"));
    let read = |axis| {
        rot.and_then(|node| node.attr(axis))
            .unwrap_or("0")
            .parse::<i32>()
            .ok()
            .filter(|angle| (-21_600_000..=21_600_000).contains(angle))
    };
    let Some((pitch, yaw, roll)) = read("ax")
        .zip(read("ay"))
        .zip(read("az"))
        .map(|((pitch, yaw), roll)| (pitch, yaw, roll))
    else {
        scope.warn(
            ctx,
            name,
            "am3d:rot",
            "Unsupported 3D model rotation".into(),
        );
        return None;
    };
    let lighting = parse_lighting(model);
    let view = parse_view(model, lighting);
    if view.is_none() || unsupported_view_properties(model) {
        scope.warn(
            ctx,
            name.clone(),
            "am3d:model3d",
            "Native 3D view contains unsupported camera, viewport, lighting or extension settings"
                .into(),
        );
    }
    let rect = xform.apply_rect(parse_xfrm_rect(frame.child("xfrm")?)?);
    Some(ParsedElement {
        spid,
        name,
        rect,
        style: ElementStyle::default(),
        animate: scope.animation_for(spid, ctx),
        payload: ElementPayload::Model3d {
            asset_rel_path,
            poster_rel_path,
            rotation: ModelRotation { pitch, yaw, roll },
            view,
        },
    })
}

fn parse_view(model: &XmlNode, lighting: ModelLighting) -> Option<ModelView> {
    let camera = model.child("camera")?;
    let transform = model.child("trans")?;
    let projection = if let Some(perspective) = camera.child("perspective") {
        ModelProjection::Perspective(perspective.attr("fov")?.parse().ok()?)
    } else {
        let size = camera.child("orthographic")?.child("sz")?;
        ModelProjection::Orthographic([
            size.attr("n")?.parse().ok()?,
            size.attr("d")?.parse().ok()?,
        ])
    };
    let ratio = transform.child("meterPerModelUnit")?;
    let scale = transform.child("scale")?;
    let viewport_size = if let Some(viewport) = model.child("objViewport") {
        Some(viewport.attr("viewportSz")?.parse().ok()?)
    } else {
        model.child("winViewport")?;
        None
    };
    let read_point = |node: &XmlNode| {
        Some([
            node.attr_i64("x")?,
            node.attr_i64("y")?,
            node.attr_i64("z")?,
        ])
    };
    let read_vector = |node: &XmlNode| {
        Some([
            node.attr_i64("dx")?,
            node.attr_i64("dy")?,
            node.attr_i64("dz")?,
        ])
    };
    let read_scale = |name: &str| {
        let ratio = scale.child(name)?;
        Some([
            ratio.attr("n")?.parse().ok()?,
            ratio.attr("d")?.parse().ok()?,
        ])
    };
    let view = ModelView {
        position: read_point(camera.child("pos")?)?,
        up: read_vector(camera.child("up")?)?,
        look_at: read_point(camera.child("lookAt")?)?,
        projection,
        metres_per_unit: [
            ratio.attr("n")?.parse().ok()?,
            ratio.attr("d")?.parse().ok()?,
        ],
        pre_translation: read_vector(transform.child("preTrans")?)?,
        scale: [read_scale("sx")?, read_scale("sy")?, read_scale("sz")?],
        post_translation: read_vector(transform.child("postTrans")?)?,
        viewport_size,
        lighting: Some(lighting),
    };
    view.is_valid().then_some(view)
}

fn parse_lighting(model: &XmlNode) -> ModelLighting {
    let ambient = model.child("ambientLight").and_then(parse_ambient_light);
    let lights = model.children_elements().filter_map(parse_light).collect();
    ModelLighting { ambient, lights }
}

fn parse_ambient_light(light: &XmlNode) -> Option<ModelAmbientLight> {
    Some(ModelAmbientLight {
        enabled: parse_enabled(light)?,
        color: parse_color(light)?,
        illuminance: parse_ratio(light, "illuminance")?,
    })
}

fn parse_light(light: &XmlNode) -> Option<ModelLight> {
    match light.local_name.as_str() {
        "ptLight" => Some(ModelLight::Point(ModelPointLight {
            enabled: parse_enabled(light)?,
            radius: u32::try_from(light.attr_i64("rad")?).ok()?,
            color: parse_color(light)?,
            intensity: parse_ratio(light, "intensity")?,
            position: parse_point(light, "pos")?,
        })),
        "spotLight" => Some(ModelLight::Spot(ModelSpotLight {
            enabled: parse_enabled(light)?,
            radius: u32::try_from(light.attr_i64("rad")?).ok()?,
            spot_angle: u32::try_from(light.attr_i64("spotAng")?).ok()?,
            color: parse_color(light)?,
            intensity: parse_ratio(light, "intensity")?,
            position: parse_point(light, "pos")?,
            look_at: parse_point(light, "lookAt")?,
        })),
        "dirLight" => Some(ModelLight::Directional(ModelDirectionalLight {
            enabled: parse_enabled(light)?,
            angular_radius: u32::try_from(light.attr_i64("angularRad")?).ok()?,
            color: parse_color(light)?,
            illuminance: parse_ratio(light, "illuminance")?,
            position: parse_point(light, "pos")?,
            look_at: parse_point(light, "lookAt")?,
        })),
        _ => None,
    }
}

fn parse_enabled(node: &XmlNode) -> Option<Option<bool>> {
    match node.attr("enabled") {
        None => Some(None),
        Some("true" | "1") => Some(Some(true)),
        Some("false" | "0") => Some(Some(false)),
        Some(_) => None,
    }
}

fn parse_color(node: &XmlNode) -> Option<ModelColor> {
    let color = node.child("clr")?;
    if !color.attrs.is_empty() {
        return None;
    }
    let children: Vec<_> = color.children_elements().collect();
    let [rgb] = children.as_slice() else {
        return None;
    };
    if rgb.local_name != "srgbClr" || rgb.children_elements().next().is_some() {
        return None;
    }
    let value = rgb.attr("val")?;
    if value.len() != 6
        || !value.is_ascii()
        || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !rgb.attrs.iter().all(|(name, _)| name == "val")
    {
        return None;
    }
    Some([
        u8::from_str_radix(&value[0..2], 16).ok()?,
        u8::from_str_radix(&value[2..4], 16).ok()?,
        u8::from_str_radix(&value[4..6], 16).ok()?,
    ])
}

fn parse_ratio(node: &XmlNode, name: &str) -> Option<ModelRatio> {
    let ratio = node.child(name)?;
    if !attributes_are(ratio, &["n", "d"]) || ratio.children_elements().next().is_some() {
        return None;
    }
    let ratio = ModelRatio {
        numerator: ratio.attr("n")?.parse().ok()?,
        denominator: ratio.attr("d")?.parse().ok()?,
    };
    ratio.is_valid().then_some(ratio)
}

fn parse_point(node: &XmlNode, name: &str) -> Option<[i64; 3]> {
    let point = node.child(name)?;
    if !attributes_are(point, &["x", "y", "z"]) || point.children_elements().next().is_some() {
        return None;
    }
    Some([
        point.attr_i64("x")?,
        point.attr_i64("y")?,
        point.attr_i64("z")?,
    ])
}

fn unsupported_view_properties(model: &XmlNode) -> bool {
    let ambient = model.child("ambientLight");
    let ambient_unsupported = ambient.is_some_and(|light| {
        parse_ambient_light(light).is_none()
            || !attributes_are(light, &["enabled"])
            || !children_match(light, &["clr", "illuminance"])
    }) || model.children_named("ambientLight").count() > 1;
    let light_unsupported =
        model
            .children_elements()
            .any(|light| match light.local_name.as_str() {
                "ptLight" => {
                    parse_light(light).is_none()
                        || !attributes_are(light, &["enabled", "rad"])
                        || !children_match(light, &["clr", "intensity", "pos"])
                }
                "spotLight" => {
                    parse_light(light).is_none()
                        || !attributes_are(light, &["enabled", "rad", "spotAng"])
                        || !children_match(light, &["clr", "intensity", "pos", "lookAt"])
                }
                "dirLight" => {
                    parse_light(light).is_none()
                        || !attributes_are(light, &["enabled", "angularRad"])
                        || !children_match(light, &["clr", "illuminance", "pos", "lookAt"])
                }
                "unkLight" => true,
                _ => false,
            });
    ambient_unsupported
        || light_unsupported
        || ["extLst", "attrSrcUrl"]
            .into_iter()
            .any(|name| model.child(name).is_some())
        || model.children_elements().any(|node| {
            ![
                "spPr",
                "camera",
                "trans",
                "attrSrcUrl",
                "raster",
                "extLst",
                "objViewport",
                "winViewport",
                "ambientLight",
                "ptLight",
                "spotLight",
                "dirLight",
                "unkLight",
            ]
            .contains(&node.local_name.as_str())
        })
        || ["camera", "trans"].into_iter().any(|name| {
            model
                .child(name)
                .is_some_and(|node| node.child("extLst").is_some())
        })
}

fn attributes_are(node: &XmlNode, names: &[&str]) -> bool {
    node.attrs
        .iter()
        .all(|(name, _)| names.iter().any(|known| name == known))
}

fn children_match(node: &XmlNode, names: &[&str]) -> bool {
    let children: Vec<_> = node.children_elements().collect();
    children.len() == names.len()
        && names.iter().all(|name| {
            children
                .iter()
                .filter(|child| child.local_name == *name)
                .count()
                == 1
        })
}

#[cfg(test)]
mod tests {
    use super::{parse_lighting, unsupported_view_properties};
    use crate::xml_util::parse_xml;
    use presentlib_ir::model3d::{
        ModelAmbientLight, ModelDirectionalLight, ModelLight, ModelLighting, ModelPointLight,
        ModelRatio, ModelSpotLight,
    };

    #[test]
    fn supported_powerpoint_light_settings_import_without_loss_warnings() {
        let fixture = include_str!("fixtures/model3d_lighting.xml");
        let model = parse_xml(fixture).unwrap();
        let lighting = parse_lighting(&model);

        assert_eq!(
            lighting,
            ModelLighting {
                ambient: Some(ModelAmbientLight {
                    enabled: Some(false),
                    color: [124, 147, 164],
                    illuminance: ModelRatio {
                        numerator: 175_000,
                        denominator: 1_250_000,
                    },
                }),
                lights: vec![
                    ModelLight::Point(ModelPointLight {
                        enabled: Some(true),
                        radius: 1_400,
                        color: [255, 170, 51],
                        intensity: ModelRatio {
                            numerator: 875_000,
                            denominator: 250_000,
                        },
                        position: [1_234_567, -7_654_321, 41_000],
                    }),
                    ModelLight::Spot(ModelSpotLight {
                        enabled: Some(false),
                        radius: 22_000,
                        spot_angle: 3_600_000,
                        color: [85, 160, 224],
                        intensity: ModelRatio {
                            numerator: 333_333,
                            denominator: 700_000,
                        },
                        position: [-100, 200, 300],
                        look_at: [400, 500, 600],
                    }),
                    ModelLight::Directional(ModelDirectionalLight {
                        enabled: Some(true),
                        angular_radius: 45_000,
                        color: [221, 238, 255],
                        illuminance: ModelRatio {
                            numerator: 987_654,
                            denominator: 123_456,
                        },
                        position: [700, 800, 900],
                        look_at: [-1_000, -1_100, -1_200],
                    }),
                ],
            }
        );
        assert!(!unsupported_view_properties(&model));
    }
}
