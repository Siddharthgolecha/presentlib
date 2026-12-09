//! Thin wrapper emitting `<p:graphicFrame>` for native OOXML SmartArt built by `presentlib-smartart`.

use presentlib_ir::units::pt_to_emu;
use presentlib_layout::Rect;

use crate::ooxml::xml_escape;

/// Emit a `<p:graphicFrame>` referencing the 4 SmartArt diagram relationship IDs
/// (`dm` = data, `lo` = layout, `qs` = quickStyle, `cs` = colors).
pub fn smartart_graphic_frame_xml(
    id: u32,
    name: &str,
    rect: Rect,
    dm_rid: &str,
    lo_rid: &str,
    qs_rid: &str,
    cs_rid: &str,
) -> String {
    let x = pt_to_emu(rect.x);
    let y = pt_to_emu(rect.y);
    let cx = pt_to_emu(rect.width.max(10.0));
    let cy = pt_to_emu(rect.height.max(10.0));
    format!(
        r#"      <p:graphicFrame>
        <p:nvGraphicFramePr>
          <p:cNvPr id="{id}" name="{name}"/>
          <p:cNvGraphicFramePr/>
          <p:nvPr/>
        </p:nvGraphicFramePr>
        <p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm>
        <a:graphic>
          <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram">
            <dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:dm="{dm_rid}" r:lo="{lo_rid}" r:qs="{qs_rid}" r:cs="{cs_rid}"/>
          </a:graphicData>
        </a:graphic>
      </p:graphicFrame>
"#,
        name = xml_escape(name)
    )
}
