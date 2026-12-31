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

const DRAWINGML_MAIN_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(super) fn is_model_frame(frame: &XmlNode) -> bool {
    drawingml_child(frame, "graphic")
        .and_then(|node| drawingml_child(node, "graphicData"))
        .is_some_and(|data| {
            data.attr("uri") == Some(NAMESPACE) && model_child(data, "model3d").is_some()
        })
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
    let model = model_child(
        drawingml_child(drawingml_child(frame, "graphic")?, "graphicData")?,
        "model3d",
    )?;
    let embedded = |node: &XmlNode| {
        node.attr("r:embed")
            .or_else(|| node.attr_local("embed"))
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
    let poster_path = model_child(model, "raster")
        .and_then(|node| model_child(node, "blip"))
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
    let rot = model_child(model, "trans").and_then(|node| model_child(node, "rot"));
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
    let camera = model_child(model, "camera")?;
    let transform = model_child(model, "trans")?;
    let projection = if let Some(perspective) = model_child(camera, "perspective") {
        ModelProjection::Perspective(perspective.attr("fov")?.parse().ok()?)
    } else {
        let size = model_child(model_child(camera, "orthographic")?, "sz")?;
        ModelProjection::Orthographic([
            size.attr("n")?.parse().ok()?,
            size.attr("d")?.parse().ok()?,
        ])
    };
    let ratio = model_child(transform, "meterPerModelUnit")?;
    let scale = model_child(transform, "scale")?;
    let viewport_size = if let Some(viewport) = model_child(model, "objViewport") {
        Some(viewport.attr("viewportSz")?.parse().ok()?)
    } else {
        model_child(model, "winViewport")?;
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
        let ratio = model_child(scale, name)?;
        Some([
            ratio.attr("n")?.parse().ok()?,
            ratio.attr("d")?.parse().ok()?,
        ])
    };
    let view = ModelView {
        position: read_point(model_child(camera, "pos")?)?,
        up: read_vector(model_child(camera, "up")?)?,
        look_at: read_point(model_child(camera, "lookAt")?)?,
        projection,
        metres_per_unit: [
            ratio.attr("n")?.parse().ok()?,
            ratio.attr("d")?.parse().ok()?,
        ],
        pre_translation: read_vector(model_child(transform, "preTrans")?)?,
        scale: [read_scale("sx")?, read_scale("sy")?, read_scale("sz")?],
        post_translation: read_vector(model_child(transform, "postTrans")?)?,
        viewport_size,
        lighting: Some(lighting),
    };
    view.is_valid().then_some(view)
}

fn parse_lighting(model: &XmlNode) -> ModelLighting {
    let ambient = model_child(model, "ambientLight").and_then(parse_ambient_light);
    let lights = model_children(model).filter_map(parse_light).collect();
    ModelLighting { ambient, lights }
}

fn parse_ambient_light(light: &XmlNode) -> Option<ModelAmbientLight> {
    if !children_in_order(light, &["clr", "illuminance"]) {
        return None;
    }
    Some(ModelAmbientLight {
        enabled: parse_enabled(light)?,
        color: parse_color(light)?,
        illuminance: parse_ratio(light, "illuminance")?,
    })
}

fn parse_light(light: &XmlNode) -> Option<ModelLight> {
    if light.namespace != Some(NAMESPACE) {
        return None;
    }
    match light.local_name.as_str() {
        "ptLight" if children_in_order(light, &["clr", "intensity", "pos"]) => {
            Some(ModelLight::Point(ModelPointLight {
                enabled: parse_enabled(light)?,
                radius: u32::try_from(light.attr_i64("rad")?).ok()?,
                color: parse_color(light)?,
                intensity: parse_ratio(light, "intensity")?,
                position: parse_point(light, "pos")?,
            }))
        }
        "spotLight" if children_in_order(light, &["clr", "intensity", "pos", "lookAt"]) => {
            Some(ModelLight::Spot(ModelSpotLight {
                enabled: parse_enabled(light)?,
                radius: u32::try_from(light.attr_i64("rad")?).ok()?,
                spot_angle: u32::try_from(light.attr_i64("spotAng")?).ok()?,
                color: parse_color(light)?,
                intensity: parse_ratio(light, "intensity")?,
                position: parse_point(light, "pos")?,
                look_at: parse_point(light, "lookAt")?,
            }))
        }
        "dirLight" if children_in_order(light, &["clr", "illuminance", "pos", "lookAt"]) => {
            Some(ModelLight::Directional(ModelDirectionalLight {
                enabled: parse_enabled(light)?,
                angular_radius: u32::try_from(light.attr_i64("angularRad")?).ok()?,
                color: parse_color(light)?,
                illuminance: parse_ratio(light, "illuminance")?,
                position: parse_point(light, "pos")?,
                look_at: parse_point(light, "lookAt")?,
            }))
        }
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
    let color = model_child(node, "clr")?;
    if !color.attrs.is_empty() {
        return None;
    }
    let children: Vec<_> = color.children_elements().collect();
    let [rgb] = children.as_slice() else {
        return None;
    };
    if rgb.local_name != "srgbClr"
        || rgb.namespace != Some(DRAWINGML_MAIN_NS)
        || rgb.children_elements().next().is_some()
    {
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
    let ratio = model_child(node, name)?;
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
    let point = model_child(node, name)?;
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
    let ambient = model_child(model, "ambientLight");
    let ambient_unsupported = ambient.is_some_and(|light| {
        parse_ambient_light(light).is_none()
            || !attributes_are(light, &["enabled"])
            || !children_in_order(light, &["clr", "illuminance"])
    }) || model_children(model)
        .filter(|node| node.local_name == "ambientLight")
        .count()
        > 1;
    let light_unsupported = model_children(model).any(|light| match light.local_name.as_str() {
        "ptLight" => {
            parse_light(light).is_none()
                || !attributes_are(light, &["enabled", "rad"])
                || !children_in_order(light, &["clr", "intensity", "pos"])
        }
        "spotLight" => {
            parse_light(light).is_none()
                || !attributes_are(light, &["enabled", "rad", "spotAng"])
                || !children_in_order(light, &["clr", "intensity", "pos", "lookAt"])
        }
        "dirLight" => {
            parse_light(light).is_none()
                || !attributes_are(light, &["enabled", "angularRad"])
                || !children_in_order(light, &["clr", "illuminance", "pos", "lookAt"])
        }
        "unkLight" => true,
        _ => false,
    });
    let foreign_light_names = model.children_elements().any(|light| {
        light.namespace != Some(NAMESPACE)
            && matches!(
                light.local_name.as_str(),
                "ambientLight" | "ptLight" | "spotLight" | "dirLight" | "unkLight"
            )
    });
    ambient_unsupported
        || light_unsupported
        || foreign_light_names
        || !lighting_sequence_in_order(model)
        || ["extLst", "attrSrcUrl"]
            .into_iter()
            .any(|name| model_child(model, name).is_some())
        || model.children_elements().any(|node| {
            node.namespace != Some(NAMESPACE)
                || ![
                    "spPr",
                    "camera",
                    "trans",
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
            model_child(model, name).is_some_and(|node| model_child(node, "extLst").is_some())
        })
}

fn attributes_are(node: &XmlNode, names: &[&str]) -> bool {
    node.attrs
        .iter()
        .all(|(name, _)| names.iter().any(|known| name == known))
}

fn model_child<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children_elements()
        .find(|child| child.namespace == Some(NAMESPACE) && child.local_name == name)
}

fn model_children(node: &XmlNode) -> impl Iterator<Item = &XmlNode> {
    node.children_elements()
        .filter(|child| child.namespace == Some(NAMESPACE))
}

fn lighting_sequence_in_order(model: &XmlNode) -> bool {
    let mut local_lights_started = false;
    for node in model_children(model) {
        match node.local_name.as_str() {
            "ambientLight" if local_lights_started => return false,
            "ptLight" | "spotLight" | "dirLight" | "unkLight" => {
                local_lights_started = true;
            }
            _ => {}
        }
    }
    true
}

fn drawingml_child<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children_elements()
        .find(|child| child.namespace == Some(DRAWINGML_MAIN_NS) && child.local_name == name)
}

fn children_in_order(node: &XmlNode, names: &[&str]) -> bool {
    let children: Vec<_> = node.children_elements().collect();
    children.len() == names.len()
        && children
            .iter()
            .zip(names)
            .all(|(child, name)| child.namespace == Some(NAMESPACE) && child.local_name == *name)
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

    #[test]
    fn rejects_lighting_children_in_the_wrong_namespace_or_schema_order() {
        let wrong_namespace = parse_xml(
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:x="urn:unexpected"><am3d:ptLight rad="1"><am3d:clr><a:srgbClr val="AABBCC"/></am3d:clr><x:intensity n="3" d="2"/><am3d:pos x="1" y="2" z="3"/></am3d:ptLight></am3d:model3d>"#,
        )
        .unwrap();
        assert!(parse_lighting(&wrong_namespace).lights.is_empty());
        assert!(unsupported_view_properties(&wrong_namespace));

        let namespaced_attribute = parse_xml(
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:x="urn:unexpected"><am3d:ptLight x:rad="22000"><am3d:clr><a:srgbClr val="AABBCC"/></am3d:clr><am3d:intensity n="3" d="2"/><am3d:pos x="1" y="2" z="3"/></am3d:ptLight></am3d:model3d>"#,
        )
        .unwrap();
        assert!(parse_lighting(&namespaced_attribute).lights.is_empty());
        assert!(unsupported_view_properties(&namespaced_attribute));

        let wrong_order = parse_xml(
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><am3d:ptLight rad="1"><am3d:clr><a:srgbClr val="AABBCC"/></am3d:clr><am3d:pos x="1" y="2" z="3"/><am3d:intensity n="3" d="2"/></am3d:ptLight></am3d:model3d>"#,
        )
        .unwrap();
        assert!(parse_lighting(&wrong_order).lights.is_empty());
        assert!(unsupported_view_properties(&wrong_order));

        let wrong_light_order = parse_xml(
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><am3d:ptLight rad="1"><am3d:clr><a:srgbClr val="AABBCC"/></am3d:clr><am3d:intensity n="3" d="2"/><am3d:pos x="1" y="2" z="3"/></am3d:ptLight><am3d:ambientLight><am3d:clr><a:srgbClr val="AABBCC"/></am3d:clr><am3d:illuminance n="3" d="2"/></am3d:ambientLight></am3d:model3d>"#,
        )
        .unwrap();
        assert!(unsupported_view_properties(&wrong_light_order));
    }
}
