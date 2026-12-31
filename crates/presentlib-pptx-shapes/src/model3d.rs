//! Office 2019 native 3D model frame with its backward-compatible picture.

use presentlib_ir::model3d::{
    ModelDirectionalLight, ModelLight, ModelLighting, ModelPointLight, ModelProjection, ModelRatio,
    ModelRotation, ModelSpotLight, ModelView, NAMESPACE, RELATIONSHIP, default_view, glb_document,
};
use presentlib_ir::units::pt_to_emu;
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::object_properties;
use presentlib_pptx_core::parts::{add_rel, office_rel_type};
use presentlib_xml::El;

pub(crate) fn emit(
    em: &mut SlideEmitter<'_>,
    node: &LayoutNode,
    src: &str,
    poster: &str,
    rotation: ModelRotation,
    view: Option<ModelView>,
) {
    let Some(model) = em.assets.read(src) else {
        return;
    };
    let Some(document) = glb_document(&model) else {
        return;
    };
    let Some(("image/png", poster)) = em.assets.read_image(poster) else {
        return;
    };
    let target = em.parts.embed_model3d(model);
    let model_rid = add_rel(&mut em.rels, RELATIONSHIP.into(), target, false);
    let target = em.parts.embed_media_bytes("png", poster);
    let poster_rid = add_rel(&mut em.rels, office_rel_type("image"), target, false);
    let id = em.reserved_shape_id(node).unwrap_or_else(|| em.alloc_id());
    let properties = object_properties(id, "3D Model", &node.node);
    let rect = node.rect;
    let origin = || {
        El::new("a:off")
            .attr("x", pt_to_emu(rect.x))
            .attr("y", pt_to_emu(rect.y))
    };
    let extent = || {
        El::new("a:ext")
            .attr("cx", pt_to_emu(rect.width.max(1.0)))
            .attr("cy", pt_to_emu(rect.height.max(1.0)))
    };
    let rectangle = || {
        El::new("a:prstGeom")
            .attr("prst", "rect")
            .child(El::new("a:avLst"))
    };
    let view = view.unwrap_or_else(|| {
        default_view(
            &document,
            pt_to_emu(rect.width.min(rect.height).max(1.0)) as u64,
        )
    });
    let default_lighting = ModelLighting::presentlib_default();
    let lighting = view.lighting.as_ref().unwrap_or(&default_lighting);
    let mut model_part = El::new("am3d:model3d")
        .attr("r:embed", model_rid)
        .child(
            El::new("am3d:spPr")
                .child(
                    El::new("a:xfrm")
                        .child(El::new("a:off").attr("x", 0).attr("y", 0))
                        .child(extent()),
                )
                .child(rectangle()),
        )
        .child(camera(&view))
        .child(transform(rotation, &view))
        .child(
            El::new("am3d:raster")
                .attr("rName", "Office3DRenderer")
                .attr("rVer", "16.0.8326")
                .child(El::new("am3d:blip").attr("r:embed", &poster_rid)),
        )
        .child(match view.viewport_size {
            Some(pixels) => El::new("am3d:objViewport").attr("viewportSz", pixels),
            None => El::new("am3d:winViewport"),
        });
    if let Some(ambient) = lighting.ambient {
        model_part = model_part.child(ambient_light(ambient));
    }
    for light in &lighting.lights {
        model_part = model_part.child(match light {
            ModelLight::Point(light) => point_light(*light),
            ModelLight::Spot(light) => spot_light(*light),
            ModelLight::Directional(light) => directional_light(*light),
        });
    }
    let frame = El::new("p:graphicFrame")
        .child(
            El::new("p:nvGraphicFramePr")
                .child(properties.clone())
                .child(El::new("p:cNvGraphicFramePr"))
                .child(El::new("p:nvPr")),
        )
        .child(El::new("p:xfrm").child(origin()).child(extent()))
        .child(
            El::new("a:graphic").child(
                El::new("a:graphicData")
                    .attr("uri", NAMESPACE)
                    .child(model_part),
            ),
        );
    let fallback = El::new("p:pic")
        .child(
            El::new("p:nvPicPr")
                .child(properties)
                .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
                .child(El::new("p:nvPr")),
        )
        .child(
            El::new("p:blipFill")
                .child(El::new("a:blip").attr("r:embed", poster_rid))
                .child(El::new("a:stretch").child(El::new("a:fillRect"))),
        )
        .child(
            El::new("p:spPr")
                .child(El::new("a:xfrm").child(origin()).child(extent()))
                .child(rectangle()),
        );
    em.out.push_str(
        &El::new("mc:AlternateContent")
            .attr(
                "xmlns:mc",
                "http://schemas.openxmlformats.org/markup-compatibility/2006",
            )
            .child(
                El::new("mc:Choice")
                    .attr("xmlns:am3d", NAMESPACE)
                    .attr("Requires", "am3d")
                    .child(frame),
            )
            .child(El::new("mc:Fallback").child(fallback))
            .to_xml(),
    );
}

fn camera(view: &ModelView) -> El {
    El::new("am3d:camera")
        .child(point("am3d:pos", view.position))
        .child(vector("am3d:up", view.up))
        .child(point("am3d:lookAt", view.look_at))
        .child(match view.projection {
            ModelProjection::Perspective(fov) => El::new("am3d:perspective").attr("fov", fov),
            ModelProjection::Orthographic([n, d]) => {
                El::new("am3d:orthographic").child(El::new("am3d:sz").attr("n", n).attr("d", d))
            }
        })
}

fn transform(rotation: ModelRotation, view: &ModelView) -> El {
    let [n, d] = view.metres_per_unit;
    El::new("am3d:trans")
        .child(El::new("am3d:meterPerModelUnit").attr("n", n).attr("d", d))
        .child(vector("am3d:preTrans", view.pre_translation))
        .child(
            El::new("am3d:scale")
                .child(ratio("am3d:sx", view.scale[0]))
                .child(ratio("am3d:sy", view.scale[1]))
                .child(ratio("am3d:sz", view.scale[2])),
        )
        .child(
            El::new("am3d:rot")
                .attr("ax", rotation.pitch)
                .attr("ay", rotation.yaw)
                .attr("az", rotation.roll),
        )
        .child(vector("am3d:postTrans", view.post_translation))
}

fn vector(name: &'static str, [x, y, z]: [i64; 3]) -> El {
    El::new(name).attr("dx", x).attr("dy", y).attr("dz", z)
}

fn point(name: &'static str, [x, y, z]: [i64; 3]) -> El {
    El::new(name).attr("x", x).attr("y", y).attr("z", z)
}

fn ratio(name: &'static str, [n, d]: [i32; 2]) -> El {
    El::new(name).attr("n", n).attr("d", d)
}

fn lighting_ratio(name: &'static str, ratio: ModelRatio) -> El {
    El::new(name)
        .attr("n", ratio.numerator)
        .attr("d", ratio.denominator)
}

fn light_color([red, green, blue]: [u8; 3]) -> El {
    let value = format!("{red:02X}{green:02X}{blue:02X}");
    El::new("am3d:clr").child(El::new("a:srgbClr").attr("val", value))
}

fn enabled(enabled: Option<bool>, element: El) -> El {
    match enabled {
        Some(true) => element.attr("enabled", "1"),
        Some(false) => element.attr("enabled", "0"),
        None => element,
    }
}

fn ambient_light(light: presentlib_ir::model3d::ModelAmbientLight) -> El {
    enabled(
        light.enabled,
        El::new("am3d:ambientLight")
            .child(light_color(light.color))
            .child(lighting_ratio("am3d:illuminance", light.illuminance)),
    )
}

fn point_light(light: ModelPointLight) -> El {
    enabled(
        light.enabled,
        El::new("am3d:ptLight")
            .attr("rad", light.radius)
            .child(light_color(light.color))
            .child(lighting_ratio("am3d:intensity", light.intensity))
            .child(point("am3d:pos", light.position)),
    )
}

fn spot_light(light: ModelSpotLight) -> El {
    enabled(
        light.enabled,
        El::new("am3d:spotLight")
            .attr("rad", light.radius)
            .attr("spotAng", light.spot_angle)
            .child(light_color(light.color))
            .child(lighting_ratio("am3d:intensity", light.intensity))
            .child(point("am3d:pos", light.position))
            .child(point("am3d:lookAt", light.look_at)),
    )
}

fn directional_light(light: ModelDirectionalLight) -> El {
    enabled(
        light.enabled,
        El::new("am3d:dirLight")
            .attr("angularRad", light.angular_radius)
            .child(light_color(light.color))
            .child(lighting_ratio("am3d:illuminance", light.illuminance))
            .child(point("am3d:pos", light.position))
            .child(point("am3d:lookAt", light.look_at)),
    )
}
