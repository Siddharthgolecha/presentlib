use presentlib_ir::freeform::{
    AdjustmentHandle, FreeformGeometry, FreeformPath, GeometryGuide, GuidePoint, MAX_COMMANDS,
    MAX_PATHS, NativeGeometryMetadata, PathCommand, Point,
};
use presentlib_ir::units::pt_to_emu;
use presentlib_layout::Rect;

use crate::xml_util::XmlNode;

pub(super) fn parse_geometry(custom: &XmlNode, rect: Rect) -> Option<FreeformGeometry> {
    // Empty standard lists are common; connection sites and custom text bounds remain unsupported.
    if !custom
        .children_elements()
        .all(|child| match child.local_name.as_str() {
            "pathLst" => true,
            "avLst" | "gdLst" | "ahLst" => true,
            "cxnLst" => child.children_elements().next().is_none(),
            "rect" => {
                matches!(child.attr("l"), Some("l" | "0"))
                    && matches!(child.attr("t"), Some("t" | "0"))
                    && child.attr("r") == Some("r")
                    && child.attr("b") == Some("b")
            }
            _ => false,
        })
    {
        return None;
    }
    let paths = custom
        .child("pathLst")?
        .children_elements()
        .take(MAX_PATHS + 1)
        .map(|path| parse_path(path, rect))
        .collect::<Option<Vec<_>>>()?;
    let geometry = FreeformGeometry { paths };
    geometry.is_valid().then_some(geometry)
}

pub(super) fn parse_native_geometry(
    custom: &XmlNode,
) -> Result<Option<NativeGeometryMetadata>, &'static str> {
    let adjustments = parse_guides(custom.child("avLst"))?;
    let guides = parse_guides(custom.child("gdLst"))?;
    let handles = parse_handles(custom.child("ahLst"))?;
    if adjustments.is_empty() && guides.is_empty() && handles.is_empty() {
        return Ok(None);
    }
    let metadata = NativeGeometryMetadata {
        adjustments,
        guides,
        handles,
    };
    metadata
        .is_valid()
        .then_some(Some(metadata))
        .ok_or("guide or handle values exceed the supported bounds")
}

fn parse_guides(list: Option<&XmlNode>) -> Result<Vec<GeometryGuide>, &'static str> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    if has_non_whitespace_text(list) {
        return Err("guide list contains text content");
    }
    let mut guides = Vec::new();
    for guide in list.children_elements() {
        if guide.local_name != "gd" || !only_attributes(guide, &["name", "fmla"]) {
            return Err("guide list contains unsupported content");
        }
        if guide.children_elements().next().is_some() || has_non_whitespace_text(guide) {
            return Err("guide contains unsupported child content");
        }
        guides.push(GeometryGuide {
            name: guide.attr("name").ok_or("guide has no name")?.to_owned(),
            formula: guide.attr("fmla").ok_or("guide has no formula")?.to_owned(),
        });
        if guides.len() > 2048 {
            return Err("guide list exceeds the supported entry count");
        }
    }
    Ok(guides)
}

fn parse_handles(list: Option<&XmlNode>) -> Result<Vec<AdjustmentHandle>, &'static str> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    if has_non_whitespace_text(list) {
        return Err("adjustment handle list contains text content");
    }
    let mut handles = Vec::new();
    for handle in list.children_elements() {
        let (allowed, position) = match handle.local_name.as_str() {
            "ahXY" => (
                &["gdRefX", "minX", "maxX", "gdRefY", "minY", "maxY"][..],
                parse_handle_position(handle)?,
            ),
            "ahPolar" => (
                &["gdRefR", "minR", "maxR", "gdRefAng", "minAng", "maxAng"][..],
                parse_handle_position(handle)?,
            ),
            _ => return Err("adjustment handle type is unsupported"),
        };
        if !only_attributes(handle, allowed) {
            return Err("adjustment handle contains unsupported attributes");
        }
        let value = |name| handle.attr(name).map(str::to_owned);
        let handle = match handle.local_name.as_str() {
            "ahXY" => AdjustmentHandle::XY {
                gd_ref_x: value("gdRefX"),
                min_x: value("minX"),
                max_x: value("maxX"),
                gd_ref_y: value("gdRefY"),
                min_y: value("minY"),
                max_y: value("maxY"),
                position,
            },
            "ahPolar" => AdjustmentHandle::Polar {
                gd_ref_r: value("gdRefR"),
                min_r: value("minR"),
                max_r: value("maxR"),
                gd_ref_ang: value("gdRefAng"),
                min_ang: value("minAng"),
                max_ang: value("maxAng"),
                position,
            },
            _ => unreachable!(),
        };
        handles.push(handle);
        if handles.len() > 256 {
            return Err("adjustment handle list exceeds the supported entry count");
        }
    }
    Ok(handles)
}

fn parse_handle_position(handle: &XmlNode) -> Result<GuidePoint, &'static str> {
    if has_non_whitespace_text(handle) {
        return Err("adjustment handle contains text content");
    }
    let mut children = handle.children_elements();
    let position = children
        .next()
        .filter(|position| position.local_name == "pos")
        .ok_or("adjustment handle has no position")?;
    if children.next().is_some()
        || !only_attributes(position, &["x", "y"])
        || position.children_elements().next().is_some()
        || has_non_whitespace_text(position)
    {
        return Err("adjustment handle position contains unsupported content");
    }
    Ok(GuidePoint {
        x: position
            .attr("x")
            .ok_or("adjustment handle position has no x")?
            .to_owned(),
        y: position
            .attr("y")
            .ok_or("adjustment handle position has no y")?
            .to_owned(),
    })
}

fn has_non_whitespace_text(node: &XmlNode) -> bool {
    node.children.iter().any(
        |child| matches!(child, crate::xml_util::XmlChild::Text(value) if !value.trim().is_empty()),
    )
}

fn only_attributes(node: &XmlNode, allowed: &[&str]) -> bool {
    node.attrs.iter().all(|(name, _)| {
        name == "xmlns"
            || name.starts_with("xmlns:")
            || allowed.contains(&crate::xml_util::strip_ns(name))
    })
}

fn parse_path(path: &XmlNode, rect: Rect) -> Option<FreeformPath> {
    if path.local_name != "path" {
        return None;
    }
    let width = match path.attr("w") {
        Some(value) => value.parse().ok()?,
        None => pt_to_emu(rect.width),
    };
    let height = match path.attr("h") {
        Some(value) => value.parse().ok()?,
        None => pt_to_emu(rect.height),
    };
    let no_fill = match path.attr("fill") {
        None | Some("norm") => false,
        Some("none") => true,
        _ => return None,
    };
    let no_stroke = match path.attr("stroke") {
        None | Some("1" | "true") => false,
        Some("0" | "false") => true,
        _ => return None,
    };
    let extrusion_ok = match path.attr("extrusionOk") {
        None => None,
        Some("1" | "true") => Some(true),
        Some("0" | "false") => Some(false),
        _ => return None,
    };
    let commands = path
        .children_elements()
        .take(MAX_COMMANDS + 1)
        .map(parse_command)
        .collect::<Option<_>>()?;
    Some(FreeformPath {
        width,
        height,
        no_fill,
        no_stroke,
        extrusion_ok,
        commands,
    })
}

fn parse_command(command: &XmlNode) -> Option<PathCommand> {
    let mut points = command.children_elements();
    let mut point = || {
        let child = points.next()?;
        (child.local_name == "pt").then_some(())?;
        Some::<Point>([child.attr_i64("x")?, child.attr_i64("y")?])
    };
    let command = match command.local_name.as_str() {
        "moveTo" => PathCommand::Move(point()?),
        "lnTo" => PathCommand::Line(point()?),
        "quadBezTo" => PathCommand::Quadratic([point()?, point()?]),
        "cubicBezTo" => PathCommand::Cubic([point()?, point()?, point()?]),
        "close" => PathCommand::Close,
        _ => return None,
    };
    points.next().is_none().then_some(command)
}
