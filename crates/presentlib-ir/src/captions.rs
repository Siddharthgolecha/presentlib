//! WebVTT captions for an embedded video.
use serde::{Deserialize, Serialize};

/// [MS-PPTX] 2.1.3 and 2.2.4.1.
pub const TRACK_RELATIONSHIP: &str =
    "http://schemas.microsoft.com/office/2017/04/relationships/track";
pub const TRACK_INFO_URI: &str = "{3AFAAA56-56D3-431D-BCD4-E75A35582382}";
pub const TRACK_NAMESPACE: &str = "http://schemas.microsoft.com/office/powerpoint/2017/3/main";

/// The native track format has no fields for these two HTML options.
pub const TRACK_OPTIONS_URI: &str = "{BF9A5C4B-71CB-42F8-8328-0FABE03A1456}";
pub const TRACK_OPTIONS_NAMESPACE: &str = "https://presentlib.dev/ooxml/captions";

/// [MS-PPTX] 2.13.4.1 ST_DisplayLocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionPlacement {
    #[default]
    Media,
    Slide,
}

impl CaptionPlacement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Slide => "slide",
        }
    }

    pub fn is_media(&self) -> bool {
        *self == Self::Media
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionTrack {
    pub src: String,
    pub label: String,
    pub language: Option<String>,
    pub kind: CaptionKind,
    pub default: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionKind {
    #[default]
    Captions,
    Subtitles,
}

impl CaptionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Captions => "captions",
            Self::Subtitles => "subtitles",
        }
    }
}

pub fn valid_webvtt(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let header = text.split(['\r', '\n']).next().unwrap_or_default();
    header.strip_prefix("WEBVTT").is_some_and(|suffix| {
        suffix.is_empty() || (suffix.starts_with([' ', '\t']) && !suffix.contains("-->"))
    }) && !text.contains('\0')
}
