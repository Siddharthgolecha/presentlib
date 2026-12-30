use presentlib_ir::model3d::{ModelProjection, ModelRotation, ModelView, NAMESPACE, RELATIONSHIP};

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
    let view = parse_view(model);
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

fn parse_view(model: &XmlNode) -> Option<ModelView> {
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
    };
    view.is_valid().then_some(view)
}

fn unsupported_view_properties(model: &XmlNode) -> bool {
    let ambient = model.child("ambientLight");
    let standard_ambient = ambient.is_some_and(|light| {
        standard_light(light)
            && light.child("illuminance").is_some_and(|ratio| {
                ratio.attr("n") == Some("500000") && ratio.attr("d") == Some("1000000")
            })
    });
    let expected_lights = [
        ([21_959_998, 70_920_001, 16_344_003], "9765625"),
        ([-37_964_106, 51_130_435, 57_631_972], "12250000"),
    ];
    let point_lights: Vec<_> = model.children_named("ptLight").collect();
    let standard_points = point_lights.len() == expected_lights.len()
        && point_lights
            .iter()
            .zip(expected_lights)
            .all(|(light, ([x, y, z], intensity))| {
                standard_light(light)
                    && light.attr("rad") == Some("0")
                    && light.child("intensity").is_some_and(|ratio| {
                        ratio.attr("n") == Some(intensity) && ratio.attr("d") == Some("1000000")
                    })
                    && light.child("pos").is_some_and(|pos| {
                        pos.attr_i64("x") == Some(x)
                            && pos.attr_i64("y") == Some(y)
                            && pos.attr_i64("z") == Some(z)
                    })
            });
    !standard_ambient
        || !standard_points
        || ["extLst", "spotLight", "dirLight", "unkLight", "attrSrcUrl"]
            .into_iter()
            .any(|name| model.child(name).is_some())
        || ["camera", "trans"].into_iter().any(|name| {
            model
                .child(name)
                .is_some_and(|node| node.child("extLst").is_some())
        })
}

fn standard_light(light: &XmlNode) -> bool {
    light
        .attr("enabled")
        .is_none_or(|value| matches!(value, "true" | "1"))
        && light.child("extLst").is_none()
        && light
            .child("clr")
            .and_then(|clr| clr.child("srgbClr"))
            .and_then(|color| color.attr("val"))
            == Some("FFFFFF")
}
