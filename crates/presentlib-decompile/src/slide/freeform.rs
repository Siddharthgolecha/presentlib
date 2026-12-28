use presentlib_ir::freeform::{
    FreeformGeometry, FreeformPath, MAX_COMMANDS, MAX_PATHS, PathCommand, Point,
};
use presentlib_ir::units::pt_to_emu;
use presentlib_layout::Rect;

use crate::xml_util::XmlNode;

pub(super) fn parse_geometry(custom: &XmlNode, rect: Rect) -> Option<FreeformGeometry> {
    // Empty standard lists are common. Preserve the supported path subset and make any
    // other native geometry (guides, handles, connection sites or custom text bounds) explicit loss.
    if !custom
        .children_elements()
        .all(|child| match child.local_name.as_str() {
            "pathLst" => true,
            "avLst" | "gdLst" | "ahLst" | "cxnLst" => child.children_elements().next().is_none(),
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
