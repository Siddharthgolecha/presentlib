//! Applying individual CSS declarations and presentational HTML attributes to a [`ComputedStyle`].

mod attrs;
pub(crate) mod audio;
mod background;
mod border;
mod box_model;
mod decoration;
mod grid;
mod kind;
mod layout;
mod smartart;
#[cfg(test)]
mod snapshot_tests;
mod text;

use presentlib_ir::Theme;

pub(crate) use attrs::{AttrContext, CascadePass, apply_html_attrs};
pub(crate) use kind::{TypographyOverrides, apply_kind_defaults};

use crate::ComputedStyle;
use box_model::apply_box_model_declaration;
use decoration::apply_decoration_declaration;
use layout::apply_layout_declaration;
use smartart::apply_smartart_declaration;
use text::apply_text_declaration;

/// Apply one CSS declaration; unknown properties are ignored.
pub(crate) fn apply_declaration(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    let v = value.trim();
    apply_layout_declaration(name, v, style)
        || apply_box_model_declaration(name, v, style)
        || apply_decoration_declaration(name, v, style, theme)
        || apply_text_declaration(name, v, style, theme)
        || apply_smartart_declaration(name, v, style)
}
