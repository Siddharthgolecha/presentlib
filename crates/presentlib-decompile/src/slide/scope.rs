use std::collections::{HashMap, HashSet};

use presentlib_ir::Animation;

use crate::package::{PptxPackage, Relationship};
use crate::theme::{LayoutInheritance, PptxTheme};
use crate::xml_util::XmlNode;
use crate::{DecompileWarning, ElementStats, ExtractedAsset};

pub struct ParseContext<'a, 'b> {
    pub pkg: &'a mut PptxPackage<'b>,
    pub theme: &'a PptxTheme,
    pub assets: &'a mut Vec<ExtractedAsset>,
    pub asset_map: &'a mut HashMap<String, String>,
    pub stats: &'a mut ElementStats,
    pub(crate) zoom_targets: &'a crate::package::ZoomTargets,
    pub(crate) custom_show_names: &'a HashMap<usize, String>,
    pub warnings: &'a mut Vec<DecompileWarning>,
}

/// Read-only inputs shared by every element parser of a single slide.
pub(super) struct SlideScope<'s> {
    pub(super) slide_index: usize,
    pub(super) slide_path: &'s str,
    pub(super) rels: &'s HashMap<String, Relationship>,
    pub(super) inheritance: &'s LayoutInheritance,
    pub(super) connector_targets: &'s HashSet<u32>,
    pub(super) media: &'s HashMap<u32, crate::animations::MediaPlayback>,
    pub(super) animations: &'s HashMap<u32, Animation>,
}

impl SlideScope<'_> {
    /// Read `(spid, name)` from a `cNvPr` element.
    pub(super) fn identity(cnvpr: Option<&XmlNode>) -> (Option<u32>, Option<String>) {
        let spid = cnvpr.and_then(|c| c.attr_i64("id")).map(|v| v as u32);
        let name = cnvpr.and_then(|c| c.attr("name")).map(String::from);
        (spid, name)
    }

    /// Look up the animation for `spid`, counting it in `ctx.stats`.
    pub(super) fn animation_for(
        &self,
        spid: Option<u32>,
        ctx: &mut ParseContext<'_, '_>,
    ) -> Option<Animation> {
        let animate = spid.and_then(|id| self.animations.get(&id).copied());
        if animate.is_some() {
            ctx.stats.animations += 1;
        }
        animate
    }

    pub(super) fn warn(
        &self,
        ctx: &mut ParseContext<'_, '_>,
        element: Option<String>,
        ooxml_tag: &str,
        message: String,
    ) {
        ctx.warnings.push(DecompileWarning {
            slide: Some(self.slide_index + 1),
            element,
            ooxml_tag: ooxml_tag.into(),
            message,
        });
    }
}
