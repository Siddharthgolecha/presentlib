//! Authored presentation audio and supported project asset formats.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::AssetSource;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlideAudio {
    pub transition: Option<String>,
    pub background: Option<String>,
    pub range: MusicRange,
    pub loop_playback: bool,
}

impl SlideAudio {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MusicRange {
    Slides(u32),
    End,
}

impl Default for MusicRange {
    fn default() -> Self {
        Self::Slides(1)
    }
}

impl MusicRange {
    pub fn count(self, remaining: usize) -> Option<u32> {
        let remaining = u32::try_from(remaining).ok()?;
        match self {
            Self::Slides(count) if (1..=remaining).contains(&count) => Some(count),
            Self::End if remaining > 0 => Some(remaining),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioUse {
    Cue,
    Music,
}

pub struct AudioAsset {
    pub extension: &'static str,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

impl AudioUse {
    pub fn read(self, assets: AssetSource<'_>, src: &str) -> Result<AudioAsset, String> {
        let extension = Path::new(src)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase);
        let (extension, mime) = match (self, extension.as_deref()) {
            (_, Some("wav")) => ("wav", "audio/wav"),
            (Self::Music, Some("mp3")) => ("mp3", "audio/mpeg"),
            (Self::Music, Some("m4a")) => ("m4a", "audio/mp4"),
            (Self::Cue, _) => return Err("sound cues require PCM WAV (.wav)".into()),
            (Self::Music, _) => {
                return Err("background audio requires MP3, PCM WAV, or AAC M4A".into());
            }
        };
        let bytes = assets
            .try_read(src)
            .map_err(|error| format!("missing-asset: {error}"))?;
        if !self.supports_bytes(extension, &bytes)
            || !crate::security::validate_package_part(src, &bytes)
        {
            return Err(format!(
                "'{src}' does not contain supported {extension} audio"
            ));
        }
        Ok(AudioAsset {
            extension,
            mime,
            bytes,
        })
    }

    pub fn supports_bytes(self, extension: &str, bytes: &[u8]) -> bool {
        match extension {
            "wav" => is_pcm_wav(bytes),
            "mp3" if self == Self::Music => {
                bytes.starts_with(b"ID3")
                    || bytes.first() == Some(&0xff)
                        && bytes.get(1).is_some_and(|byte| byte & 0xe0 == 0xe0)
            }
            "m4a" if self == Self::Music => bytes.get(4..8) == Some(b"ftyp"),
            _ => false,
        }
    }
}

fn is_pcm_wav(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return false;
    }
    let mut chunks = &bytes[12..];
    let mut pcm = false;
    let mut has_data = false;
    while let Some(header) = chunks.get(..8) {
        let size =
            u32::from_le_bytes(header[4..8].try_into().expect("four-byte chunk size")) as usize;
        let Some(body) = chunks[8..].get(..size) else {
            return false;
        };
        match &header[..4] {
            b"fmt " => {
                pcm = pcm_format(body);
            }
            b"data" => has_data = !body.is_empty(),
            _ => {}
        }
        if pcm && has_data {
            return true;
        }
        chunks = chunks[8 + size..].get(size % 2..).unwrap_or_default();
    }
    false
}

fn pcm_format(format: &[u8]) -> bool {
    // WAVE_FORMAT_EXTENSIBLE permits the same PCM samples with a channel mask.
    const PCM_SUBFORMAT: [u8; 16] = [
        1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
    ];
    format.len() >= 16
        && (format[..2] == [1, 0]
            || format[..2] == [0xfe, 0xff] && format.get(24..40) == Some(&PCM_SUBFORMAT))
        && format[2..4] != [0, 0]
        && format[4..8] != [0, 0, 0, 0]
        && matches!(&format[14..16], [8 | 16 | 24 | 32, 0])
}
