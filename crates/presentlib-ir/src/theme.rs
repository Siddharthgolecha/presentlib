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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// 0.0 (transparent) to 1.0 (opaque)
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub font_family: String,
    pub font_size: f32,
    pub weight: Weight,
    pub color: Color,
    pub line_height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub heading_font: String,
    pub body_font: String,
    pub mono_font: String,
    pub background: Color,
    pub colors: HashMap<String, Color>,
    pub text_styles: HashMap<String, TextStyle>,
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
            if let Some(color) = self.resolve_color(val) {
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
        for (k, &v) in colors {
            self.colors.insert(k.clone(), v);
            if k == "background" || k == "bg" {
                self.background = v;
            }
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
        }
    }

    fn standard_text_styles(
        heading: &str,
        body: &str,
        text: Color,
        muted: Color,
    ) -> HashMap<String, TextStyle> {
        let mut m = HashMap::new();
        let mut add = |k: &str, font: &str, size: f32, weight: Weight, color: Color, lh: f32| {
            m.insert(
                k.to_string(),
                TextStyle {
                    font_family: font.to_string(),
                    font_size: size,
                    weight,
                    color,
                    line_height: lh,
                },
            );
        };
        add("display", heading, 44.0, Weight::Bold, text, 1.1);
        add("title", heading, 34.0, Weight::Bold, text, 1.15);
        add("h1", heading, 28.0, Weight::Bold, text, 1.2);
        add("h2", heading, 20.0, Weight::SemiBold, text, 1.25);
        add("h3", heading, 16.0, Weight::SemiBold, text, 1.25);
        add("h4", heading, 14.5, Weight::SemiBold, text, 1.3);
        add("h5", heading, 13.0, Weight::SemiBold, muted, 1.3);
        add("h6", heading, 11.5, Weight::SemiBold, muted, 1.3);
        add("subtitle", body, 18.0, Weight::Regular, muted, 1.3);
        add("lead", body, 16.0, Weight::Regular, text, 1.35);
        add("body", body, 14.0, Weight::Regular, text, 1.35);
        add("blockquote", body, 14.0, Weight::Regular, muted, 1.4);
        add("figcaption", body, 11.0, Weight::Regular, muted, 1.25);
        add("dt", heading, 14.0, Weight::SemiBold, text, 1.3);
        add("dd", body, 13.5, Weight::Regular, muted, 1.35);
        add("legend", heading, 12.0, Weight::SemiBold, text, 1.2);
        add("small", body, 12.0, Weight::Regular, muted, 1.3);
        add("caption", body, 10.5, Weight::Regular, muted, 1.25);
        add("label", body, 11.0, Weight::SemiBold, muted, 1.2);
        add("stat", heading, 40.0, Weight::Bold, text, 1.05);
        add("stat_label", body, 13.0, Weight::Regular, muted, 1.25);
        m
    }
}
