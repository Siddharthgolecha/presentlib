use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Presentlib colour tokens carried by the DrawingML theme scheme.
pub const DRAWINGML_THEME_TOKENS: [(&str, &str); 10] = [
    ("dk1", "text"),
    ("lt1", "background"),
    ("dk2", "muted"),
    ("lt2", "surface"),
    ("accent1", "primary"),
    ("accent2", "purple"),
    ("accent3", "teal"),
    ("accent4", "navy"),
    ("accent5", "red"),
    ("accent6", "orange"),
];

/// A colour slot of a DrawingML theme, as written in `<a:schemeClr val="…">`.
///
/// `Tx1`, `Bg1`, `Tx2` and `Bg2` go through the master's colour map; `Dk1`, `Lt1`, `Dk2` and
/// `Lt2` name the theme's colours directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeSlot {
    Tx1,
    Bg1,
    Tx2,
    Bg2,
    Dk1,
    Lt1,
    Dk2,
    Lt2,
    Accent1,
    Accent2,
    Accent3,
    Accent4,
    Accent5,
    Accent6,
    Hlink,
    FolHlink,
}

impl ThemeSlot {
    /// The `val` of `<a:schemeClr>`.
    pub const fn scheme_val(self) -> &'static str {
        match self {
            Self::Tx1 => "tx1",
            Self::Bg1 => "bg1",
            Self::Tx2 => "tx2",
            Self::Bg2 => "bg2",
            Self::Dk1 => "dk1",
            Self::Lt1 => "lt1",
            Self::Dk2 => "dk2",
            Self::Lt2 => "lt2",
            Self::Accent1 => "accent1",
            Self::Accent2 => "accent2",
            Self::Accent3 => "accent3",
            Self::Accent4 => "accent4",
            Self::Accent5 => "accent5",
            Self::Accent6 => "accent6",
            Self::Hlink => "hlink",
            Self::FolHlink => "folHlink",
        }
    }

    /// The slot a `<a:schemeClr val="…">` or `<a:clrScheme>` child names.
    pub fn from_scheme_val(val: &str) -> Option<Self> {
        Some(match val {
            "tx1" => Self::Tx1,
            "bg1" => Self::Bg1,
            "tx2" => Self::Tx2,
            "bg2" => Self::Bg2,
            "dk1" => Self::Dk1,
            "lt1" => Self::Lt1,
            "dk2" => Self::Dk2,
            "lt2" => Self::Lt2,
            "accent1" => Self::Accent1,
            "accent2" => Self::Accent2,
            "accent3" => Self::Accent3,
            "accent4" => Self::Accent4,
            "accent5" => Self::Accent5,
            "accent6" => Self::Accent6,
            "hlink" => Self::Hlink,
            "folHlink" => Self::FolHlink,
            _ => return None,
        })
    }

    /// The colour-mapped slot a presentlib token stands for: `text` is `tx1`, `background` is
    /// `bg1`, `muted` is `tx2` and `surface` is `bg2`, so they follow the master's colour map.
    pub fn mapped(self) -> Self {
        match self {
            Self::Dk1 => Self::Tx1,
            Self::Lt1 => Self::Bg1,
            Self::Dk2 => Self::Tx2,
            Self::Lt2 => Self::Bg2,
            other => other,
        }
    }
}

/// An RGBA colour, optionally linked to a theme slot.
///
/// A linked colour is written as `<a:schemeClr>`, so it follows the template's theme when the
/// theme changes; `r`, `g` and `b` hold today's value for layout and previews. Equality
/// compares the RGBA value only.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// 0.0 (transparent) to 1.0 (opaque)
    pub a: f32,
    /// The theme slot this colour comes from, when it is a template theme colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeSlot>,
}

impl PartialEq for Color {
    fn eq(&self, other: &Self) -> bool {
        self.r == other.r && self.g == other.g && self.b == other.b && self.a == other.a
    }
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            a: 1.0,
            theme: None,
        }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r,
            g,
            b,
            a,
            theme: None,
        }
    }

    /// This colour linked to a theme slot.
    #[must_use]
    pub const fn with_theme(self, slot: ThemeSlot) -> Self {
        Self {
            theme: Some(slot),
            ..self
        }
    }

    /// This colour's value with no theme link.
    #[must_use]
    pub const fn literal(self) -> Self {
        Self {
            theme: None,
            ..self
        }
    }

    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0.0);

    /// Light-theme `text` colour; fallback when a theme defines no `text` token.
    pub const DEFAULT_TEXT: Self = Self::rgb(22, 22, 22);
    /// Light-theme `muted` colour; fallback when a theme defines no `muted` token.
    pub const DEFAULT_MUTED: Self = Self::rgb(82, 82, 82);
    /// Light-theme `border` colour; fallback when a theme defines no `border` token.
    pub const DEFAULT_BORDER: Self = Self::rgb(224, 224, 224);
    /// Light-theme `primary` colour; fallback when a theme defines no `primary` token.
    pub const DEFAULT_PRIMARY: Self = Self::rgb(15, 98, 254);

    pub fn from_hex(raw: &str) -> Option<Self> {
        let s = raw.trim().strip_prefix('#')?;
        if !s.is_ascii() {
            return None;
        }
        match s.len() {
            3 | 4 => {
                let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
                let a = if s.len() == 4 {
                    u8::from_str_radix(&s[3..4], 16).ok()? as f32 / 15.0
                } else {
                    1.0
                };
                Some(Self::rgba(r, g, b, a))
            }
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()? as f32 / 255.0;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }

    /// The DrawingML colour element for this colour, without alpha: `a:schemeClr` and the slot
    /// when it is linked to a theme slot, `a:srgbClr` and its hex value otherwise.
    pub fn ooxml_element(&self) -> (&'static str, String) {
        match self.theme {
            Some(slot) => ("a:schemeClr", slot.scheme_val().to_owned()),
            None => ("a:srgbClr", self.to_ooxml_hex()),
        }
    }

    /// Format as uppercase 6-char hex for OOXML (`RRGGBB`, no leading `#`).
    pub fn to_ooxml_hex(&self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Format as CSS `#rrggbb` or `rgba(r, g, b, a)`.
    pub fn to_css(&self) -> String {
        if (self.a - 1.0).abs() < 0.001 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("rgba({}, {}, {}, {:.3})", self.r, self.g, self.b, self.a)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Light,
    Regular,
    Medium,
    SemiBold,
    Bold,
}

impl Weight {
    pub fn numeric(self) -> u16 {
        match self {
            Self::Light => 300,
            Self::Regular => 400,
            Self::Medium => 500,
            Self::SemiBold => 600,
            Self::Bold => 700,
        }
    }

    pub fn is_bold(self) -> bool {
        self.numeric() >= 600
    }

    /// Bold shapes must use the face selected by DrawingML's binary bold flag.
    pub fn native_numeric(self) -> u16 {
        if self.is_bold() { 700 } else { self.numeric() }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" | "300" => Some(Self::Light),
            "normal" | "regular" | "400" => Some(Self::Regular),
            "medium" | "500" => Some(Self::Medium),
            "semibold" | "semi-bold" | "600" => Some(Self::SemiBold),
            "bold" | "700" | "800" | "900" => Some(Self::Bold),
            _ => None,
        }
    }
}

/// A theme font: the heading (major) or body (minor) face of a DrawingML theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeFont {
    Major,
    Minor,
}

impl ThemeFont {
    /// The `typeface` that refers to this theme font for Latin, East Asian and complex-script
    /// text: `+mj-lt`, `+mj-ea`, `+mj-cs` or the `+mn-` forms.
    pub const fn typefaces(self) -> [&'static str; 3] {
        match self {
            Self::Major => ["+mj-lt", "+mj-ea", "+mj-cs"],
            Self::Minor => ["+mn-lt", "+mn-ea", "+mn-cs"],
        }
    }
}

/// The major and minor Latin faces of a template's theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateFonts {
    pub major: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub font_family: String,
    pub font_size: f32,
    pub weight: Weight,
    pub color: Color,
    pub line_height: f32,
    /// Whether `font_family` is the theme's heading or body font.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_role: Option<ThemeFont>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub heading_font: String,
    pub body_font: String,
    pub mono_font: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub math_font: Option<String>,
    pub background: Color,
    pub colors: HashMap<String, Color>,
    pub text_styles: HashMap<String, TextStyle>,
    /// The template theme's own fonts, when the deck uses a template. Text in these faces, by
    /// way of the heading or body font, refers to the theme font instead of naming the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_fonts: Option<TemplateFonts>,
}

/// The named colours of a built-in theme.
struct Palette {
    background: Color,
    surface: Color,
    text: Color,
    muted: Color,
    subtle: Color,
    border: Color,
    primary: Color,
    primary_light: Color,
    purple: Color,
    navy: Color,
    teal: Color,
    green: Color,
    red: Color,
    orange: Color,
    neutral: Color,
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        Self::named(name).unwrap_or_else(Self::default_theme)
    }

    pub fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "dark" => Self::dark(),
            "plex" => Self::plex(),
            "default" => Self::default_theme(),
            _ => return None,
        })
    }

    pub fn resolve_color(&self, raw: &str) -> Option<Color> {
        let mut s = raw.trim();
        // Support var(--token) directly in attributes like color="var(--accent)" or colors="var(--primary), ..."
        if let Some(inner) = s.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
            let var_name = inner.split(',').next().unwrap_or("").trim();
            let fallback = inner.split_once(',').map(|(_, fb)| fb.trim());
            let key = var_name
                .strip_prefix("--color-")
                .or_else(|| var_name.strip_prefix("--"))
                .unwrap_or(var_name)
                .to_ascii_lowercase();
            if let Some(c) = self
                .colors
                .get(&key)
                .or_else(|| self.colors.get(&key.replace('-', "_")))
            {
                return Some(*c);
            }
            if let Some(fb) = fallback {
                s = fb;
            }
        }
        if s.eq_ignore_ascii_case("transparent") || s.eq_ignore_ascii_case("none") {
            return Some(Color::TRANSPARENT);
        }
        let lower = s.to_ascii_lowercase();
        if let Some(c) = self
            .colors
            .get(&lower)
            .or_else(|| self.colors.get(&lower.replace('-', "_")))
            .or_else(|| self.colors.get(&lower.replace('_', "-")))
        {
            return Some(*c);
        }
        if let Some(c) = Color::from_hex(s) {
            return Some(c);
        }
        if let Some(inner) = s
            .strip_prefix("rgba(")
            .or_else(|| s.strip_prefix("rgb("))
            .and_then(|v| v.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 3 || parts.len() == 4 {
                let r: u8 = parts[0].parse().ok()?;
                let g: u8 = parts[1].parse().ok()?;
                let b: u8 = parts[2].parse().ok()?;
                let a: f32 = if parts.len() == 4 {
                    parts[3].parse().ok()?
                } else {
                    1.0
                };
                return Some(Color::rgba(r, g, b, a.clamp(0.0, 1.0)));
            }
        }
        match s.to_ascii_lowercase().as_str() {
            "white" => Some(Color::WHITE),
            "black" => Some(Color::BLACK),
            "gray" | "grey" => Some(Color::rgb(128, 128, 128)),
            _ => None,
        }
    }

    /// `role` when `family` is still the template theme's face for it, so text in it can refer
    /// to the theme font. `None` without a template, or once CSS replaced the face.
    pub fn font_link(&self, role: ThemeFont, family: &str) -> Option<ThemeFont> {
        let fonts = self.template_fonts.as_ref()?;
        let face = match role {
            ThemeFont::Major => (&fonts.major, &self.heading_font),
            ThemeFont::Minor => (&fonts.minor, &self.body_font),
        };
        (face.0 == face.1 && face.0 == family).then_some(role)
    }

    /// Scale every text style's size, for a canvas `factor` times the 960 pt width the sizes
    /// are designed for.
    pub fn scale_text_styles(&mut self, factor: f32) {
        if (factor - 1.0).abs() < 0.01 || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        for style in self.text_styles.values_mut() {
            style.font_size *= factor;
        }
    }

    /// The theme font a `font-family` token names: `heading` or `body`.
    pub fn font_token_role(token: &str) -> Option<ThemeFont> {
        match token.trim().to_ascii_lowercase().as_str() {
            "heading" => Some(ThemeFont::Major),
            "body" => Some(ThemeFont::Minor),
            _ => None,
        }
    }

    pub fn resolve_font(&self, token: &str) -> String {
        match token.trim().to_ascii_lowercase().as_str() {
            "heading" => self.heading_font.clone(),
            "body" => self.body_font.clone(),
            "mono" | "monospace" => self.mono_font.clone(),
            _ => token
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string(),
        }
    }

    /// Apply CSS `:root { --font-heading: ...; --color-primary: ...; --purple: ...; }` overrides
    /// directly onto this `Theme` (updating fonts, palette colors, background, and text styles).
    pub fn apply_css_vars(&mut self, vars: &HashMap<String, String>) {
        // 1. Font overrides
        for (key, val) in vars {
            let clean = val
                .split(',')
                .next()
                .unwrap_or(val)
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            if clean.is_empty() {
                continue;
            }
            match key.to_ascii_lowercase().as_str() {
                "--font-heading" | "--heading-font" => self.heading_font = clean.to_string(),
                "--font-body" | "--body-font" | "--font-sans" => self.body_font = clean.to_string(),
                "--font-mono" | "--mono-font" => self.mono_font = clean.to_string(),
                "--font-math" => self.math_font = Some(clean.to_string()),
                _ => {}
            }
        }

        // 2. Color overrides (`--color-<name>` or any `--<name>` whose value parses as a color)
        for (key, val) in vars {
            let Some(raw_name) = key.strip_prefix("--") else {
                continue;
            };
            let lower = raw_name.to_ascii_lowercase();
            let token = lower.strip_prefix("color-").unwrap_or(&lower);
            if let Some(mut color) = self.resolve_color(val) {
                // Restating a template theme colour keeps it a theme reference.
                if let Some(linked) = self.colors.get(token).filter(|c| c.theme.is_some())
                    && *linked == color
                    && color.theme.is_none()
                {
                    color = *linked;
                }
                self.colors.insert(token.to_string(), color);
                self.colors.insert(token.replace('-', "_"), color);
                if token == "bg" || token == "background" {
                    self.background = color;
                    self.colors.insert("bg".into(), color);
                    self.colors.insert("background".into(), color);
                }
            }
        }

        self.rebuild_text_styles();
    }

    /// Apply colors and fonts extracted from a `.pptx`/`.potx` template theme.
    pub fn apply_template_theme(
        &mut self,
        colors: &HashMap<String, Color>,
        heading_font: Option<&str>,
        body_font: Option<&str>,
    ) {
        if let Some(h) = heading_font.filter(|s| !s.is_empty()) {
            self.heading_font = h.to_string();
        }
        if let Some(b) = body_font.filter(|s| !s.is_empty()) {
            self.body_font = b.to_string();
        }
        if let (Some(major), Some(minor)) = (
            heading_font.filter(|s| !s.is_empty()),
            body_font.filter(|s| !s.is_empty()),
        ) {
            self.template_fonts = Some(TemplateFonts {
                major: major.to_owned(),
                minor: minor.to_owned(),
            });
        }
        for (k, &v) in colors {
            self.colors.insert(k.clone(), v);
            if k == "background" || k == "bg" {
                self.background = v;
            }
        }
        if let Some(text) = colors
            .get("text")
            .copied()
            .filter(|color| color.theme.is_some())
        {
            self.colors.insert(
                "subtle".to_owned(),
                Color {
                    a: text.a * 0.62,
                    ..text
                },
            );
        }
        self.rebuild_text_styles();
    }

    fn rebuild_text_styles(&mut self) {
        let text = self
            .colors
            .get("text")
            .copied()
            .unwrap_or(Color::DEFAULT_TEXT);
        let muted = self
            .colors
            .get("muted")
            .copied()
            .unwrap_or(Color::DEFAULT_MUTED);
        self.text_styles =
            Self::standard_text_styles(&self.heading_font, &self.body_font, text, muted);
    }

    pub fn default_theme() -> Self {
        Self::build_light("default", "Helvetica Neue", "Helvetica Neue")
    }

    pub fn plex() -> Self {
        Self::build_light("plex", "IBM Plex Sans", "IBM Plex Sans")
    }

    fn build_light(name: &str, heading: &str, body: &str) -> Self {
        Self::from_palette(
            name,
            heading,
            body,
            Palette {
                background: Color::WHITE,
                surface: Color::rgb(244, 244, 244),
                text: Color::DEFAULT_TEXT,
                muted: Color::DEFAULT_MUTED,
                subtle: Color::rgb(141, 141, 141),
                border: Color::DEFAULT_BORDER,
                primary: Color::DEFAULT_PRIMARY,
                primary_light: Color::rgb(112, 161, 255),
                purple: Color::rgb(165, 110, 255),
                navy: Color::rgb(0, 45, 92),
                teal: Color::rgb(0, 157, 154),
                green: Color::rgb(25, 128, 56),
                red: Color::rgb(250, 77, 86),
                orange: Color::rgb(255, 131, 43),
                neutral: Color::rgb(220, 220, 220),
            },
        )
    }

    pub fn dark() -> Self {
        Self::from_palette(
            "dark",
            "Helvetica Neue",
            "Helvetica Neue",
            Palette {
                background: Color::rgb(22, 22, 22),
                surface: Color::rgb(38, 38, 38),
                text: Color::rgb(244, 244, 244),
                muted: Color::rgb(198, 198, 198),
                subtle: Color::rgb(141, 141, 141),
                border: Color::rgb(57, 57, 57),
                primary: Color::rgb(69, 137, 255),
                primary_light: Color::rgb(166, 200, 255),
                purple: Color::rgb(165, 110, 255),
                navy: Color::rgb(0, 67, 206),
                teal: Color::rgb(8, 189, 186),
                green: Color::rgb(66, 190, 101),
                red: Color::rgb(250, 77, 86),
                orange: Color::rgb(255, 131, 43),
                neutral: Color::rgb(141, 141, 141),
            },
        )
    }

    fn from_palette(name: &str, heading: &str, body: &str, palette: Palette) -> Self {
        let colors = HashMap::from([
            ("background".to_string(), palette.background),
            ("bg".to_string(), palette.background),
            ("surface".to_string(), palette.surface),
            ("text".to_string(), palette.text),
            ("muted".to_string(), palette.muted),
            ("subtle".to_string(), palette.subtle),
            ("border".to_string(), palette.border),
            ("primary".to_string(), palette.primary),
            ("primary_light".to_string(), palette.primary_light),
            ("purple".to_string(), palette.purple),
            ("navy".to_string(), palette.navy),
            ("teal".to_string(), palette.teal),
            ("green".to_string(), palette.green),
            ("red".to_string(), palette.red),
            ("orange".to_string(), palette.orange),
            ("neutral".to_string(), palette.neutral),
        ]);
        Self {
            name: name.into(),
            heading_font: heading.into(),
            body_font: body.into(),
            mono_font: "Menlo".into(),
            background: palette.background,
            colors,
            text_styles: Self::standard_text_styles(heading, body, palette.text, palette.muted),
            template_fonts: None,
            math_font: None,
        }
    }

    fn standard_text_styles(
        heading: &str,
        body: &str,
        text: Color,
        muted: Color,
    ) -> HashMap<String, TextStyle> {
        let mut m = HashMap::new();
        let mut add =
            |k: &str, role: ThemeFont, size: f32, weight: Weight, color: Color, lh: f32| {
                let font = match role {
                    ThemeFont::Major => heading,
                    ThemeFont::Minor => body,
                };
                m.insert(
                    k.to_string(),
                    TextStyle {
                        font_family: font.to_string(),
                        font_size: size,
                        weight,
                        color,
                        line_height: lh,
                        font_role: Some(role),
                    },
                );
            };
        add("display", ThemeFont::Major, 44.0, Weight::Bold, text, 1.1);
        add("title", ThemeFont::Major, 34.0, Weight::Bold, text, 1.15);
        add("h1", ThemeFont::Major, 28.0, Weight::Bold, text, 1.2);
        add("h2", ThemeFont::Major, 20.0, Weight::SemiBold, text, 1.25);
        add("h3", ThemeFont::Major, 16.0, Weight::SemiBold, text, 1.25);
        add("h4", ThemeFont::Major, 14.5, Weight::SemiBold, text, 1.3);
        add("h5", ThemeFont::Major, 13.0, Weight::SemiBold, muted, 1.3);
        add("h6", ThemeFont::Major, 11.5, Weight::SemiBold, muted, 1.3);
        add(
            "subtitle",
            ThemeFont::Minor,
            18.0,
            Weight::Regular,
            muted,
            1.3,
        );
        add("lead", ThemeFont::Minor, 16.0, Weight::Regular, text, 1.35);
        add("body", ThemeFont::Minor, 14.0, Weight::Regular, text, 1.35);
        add(
            "blockquote",
            ThemeFont::Minor,
            14.0,
            Weight::Regular,
            muted,
            1.4,
        );
        add(
            "figcaption",
            ThemeFont::Minor,
            11.0,
            Weight::Regular,
            muted,
            1.25,
        );
        add("dt", ThemeFont::Major, 14.0, Weight::SemiBold, text, 1.3);
        add("dd", ThemeFont::Minor, 13.5, Weight::Regular, muted, 1.35);
        add(
            "legend",
            ThemeFont::Major,
            12.0,
            Weight::SemiBold,
            text,
            1.2,
        );
        add("small", ThemeFont::Minor, 12.0, Weight::Regular, muted, 1.3);
        add(
            "caption",
            ThemeFont::Minor,
            10.5,
            Weight::Regular,
            muted,
            1.25,
        );
        add(
            "label",
            ThemeFont::Minor,
            11.0,
            Weight::SemiBold,
            muted,
            1.2,
        );
        add("stat", ThemeFont::Major, 40.0, Weight::Bold, text, 1.05);
        add(
            "stat_label",
            ThemeFont::Minor,
            13.0,
            Weight::Regular,
            muted,
            1.25,
        );
        m
    }
}
/// Shared theme defaults for the table grid.
pub struct TablePalette {
    pub border: Color,
    pub header_fill: Color,
    pub zebra_fill: Color,
}

impl TablePalette {
    pub fn resolve(theme: &Theme, header_fill: Option<&str>) -> Self {
        let surface = theme.resolve_color("surface");
        Self {
            border: theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER),
            header_fill: header_fill
                .and_then(|color| theme.resolve_color(color))
                .or(surface)
                .unwrap_or(Color::rgb(244, 244, 244)),
            zebra_fill: surface.unwrap_or(Color::rgb(248, 248, 248)),
        }
    }
}
