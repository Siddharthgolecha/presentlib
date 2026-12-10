use crate::theme::{Color, Theme};

use super::TokenKind;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodePalette {
    pub is_dark: bool,
    pub bg: Color,
    pub border: Color,
    pub title_bg: Color,
    pub title_text: Color,
    pub line_num: Color,
    pub highlight_bg: Color,
    pub plain: Color,
    pub keyword: Color,
    pub ty: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
    pub function: Color,
    pub operator: Color,
    pub attribute: Color,
    pub tag: Color,
}

impl CodePalette {
    /// Light theme (GitHub / One-Light inspired).
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color::rgb(246, 248, 250),
            border: Color::rgb(208, 215, 222),
            title_bg: Color::rgb(234, 238, 242),
            title_text: Color::rgb(87, 96, 106),
            line_num: Color::rgb(140, 149, 159),
            highlight_bg: Color::rgba(255, 243, 163, 0.55),
            plain: Color::rgb(36, 41, 47),
            keyword: Color::rgb(207, 34, 46),
            ty: Color::rgb(149, 56, 0),
            string: Color::rgb(10, 48, 105),
            number: Color::rgb(5, 80, 174),
            comment: Color::rgb(110, 119, 129),
            function: Color::rgb(130, 80, 223),
            operator: Color::rgb(5, 80, 174),
            attribute: Color::rgb(17, 99, 41),
            tag: Color::rgb(17, 99, 41),
        }
    }

    /// Dark theme (One-Dark inspired).
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color::rgb(30, 34, 42),
            border: Color::rgb(55, 62, 75),
            title_bg: Color::rgb(39, 44, 54),
            title_text: Color::rgb(171, 178, 191),
            line_num: Color::rgb(92, 99, 112),
            highlight_bg: Color::rgba(62, 68, 81, 0.7),
            plain: Color::rgb(220, 223, 228),
            keyword: Color::rgb(198, 120, 221),
            ty: Color::rgb(229, 192, 123),
            string: Color::rgb(152, 195, 121),
            number: Color::rgb(209, 154, 102),
            comment: Color::rgb(127, 132, 142),
            function: Color::rgb(97, 175, 239),
            operator: Color::rgb(86, 182, 194),
            attribute: Color::rgb(209, 154, 102),
            tag: Color::rgb(224, 108, 117),
        }
    }

    /// Pick dark or light palette based on explicit `override_mode` (`"light"`/`"dark"`)
    /// or the deck theme background's relative luminance.
    pub fn for_theme(theme: &Theme, override_mode: Option<&str>) -> Self {
        match override_mode
            .map(|m| m.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("dark") => Self::dark(),
            Some("light") => Self::light(),
            _ => {
                let bg = theme.background;
                let lum = 0.2126 * (bg.r as f32 / 255.0)
                    + 0.7152 * (bg.g as f32 / 255.0)
                    + 0.0722 * (bg.b as f32 / 255.0);
                if lum < 0.5 {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }

    pub fn color_for(&self, kind: TokenKind) -> Color {
        match kind {
            TokenKind::Plain => self.plain,
            TokenKind::Keyword => self.keyword,
            TokenKind::Type => self.ty,
            TokenKind::String => self.string,
            TokenKind::Number => self.number,
            TokenKind::Comment => self.comment,
            TokenKind::Function => self.function,
            TokenKind::Operator => self.operator,
            TokenKind::Attribute => self.attribute,
            TokenKind::Tag => self.tag,
        }
    }
}
