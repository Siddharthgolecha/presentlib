//! Embedded OpenType wrapping for the fonts in `ppt/fonts/*.fntdata`.
//!
//! PowerPoint reads each embedded font part as EOT: a little-endian header that repeats the
//! font's names and OS/2 metadata, followed by the unchanged font file. It ignores a bare
//! TrueType file in that part and substitutes its default face.

/// EOT header version 2.1, whose header ends with an (empty) root string.
const EOT_VERSION: u32 = 0x0002_0001;
const EOT_MAGIC: u16 = 0x504C;
/// GDI `DEFAULT_CHARSET`.
const DEFAULT_CHARSET: u8 = 1;
/// Size of the EOT fields before the PANOSE bytes: EOTSize, FontDataSize, Version and Flags.
const EOT_PREFIX_LEN: usize = 16;
/// Name IDs in EOT order: family, subfamily, version and full name.
const EOT_NAME_IDS: [u16; 4] = [1, 2, 5, 4];
const SFNT_TABLE_RECORDS: usize = 12;
const SFNT_TABLE_RECORD_LEN: usize = 16;
const WINDOWS_US_ENGLISH: u16 = 0x0409;

/// The bytes to store for an embedded font: TrueType fonts wrapped in an EOT header, anything
/// else (or a font whose tables cannot be read) unchanged.
pub(crate) fn fntdata(font: &[u8]) -> Vec<u8> {
    eot(font).unwrap_or_else(|| font.to_vec())
}

fn eot(font: &[u8]) -> Option<Vec<u8>> {
    if !matches!(font.get(..4)?, [0, 1, 0, 0] | b"true") {
        return None;
    }
    let os2 = table(font, b"OS/2")?;
    let head = table(font, b"head")?;
    let name = table(font, b"name")?;

    let mut header = Vec::with_capacity(160);
    header.extend_from_slice(os2.get(32..42)?); // PANOSE
    header.push(DEFAULT_CHARSET);
    header.push(u8::from(be16(os2, 62)? & 1 != 0)); // fsSelection ITALIC
    header.extend(u32::from(be16(os2, 4)?).to_le_bytes()); // usWeightClass
    header.extend(be16(os2, 8)?.to_le_bytes()); // fsType
    header.extend(EOT_MAGIC.to_le_bytes());
    for offset in [42, 46, 50, 54] {
        header.extend(be32(os2, offset)?.to_le_bytes()); // ulUnicodeRange1-4
    }
    let code_pages = if be16(os2, 0)? >= 1 {
        [be32(os2, 78)?, be32(os2, 82)?]
    } else {
        [0, 0]
    };
    for range in code_pages {
        header.extend(range.to_le_bytes());
    }
    header.extend(be32(head, 8)?.to_le_bytes()); // checkSumAdjustment
    header.extend([0u8; 16]); // Reserved1-4
    for id in EOT_NAME_IDS {
        let text = name_utf16le(name, id).unwrap_or_default();
        header.extend(0u16.to_le_bytes()); // padding
        header.extend(u16::try_from(text.len()).ok()?.to_le_bytes());
        header.extend(text);
    }
    header.extend(0u16.to_le_bytes()); // padding
    header.extend(0u16.to_le_bytes()); // RootStringSize

    let total = u32::try_from(EOT_PREFIX_LEN + header.len() + font.len()).ok()?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend(total.to_le_bytes());
    out.extend(u32::try_from(font.len()).ok()?.to_le_bytes());
    out.extend(EOT_VERSION.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // Flags: not subset, compressed or obfuscated
    out.extend(header);
    out.extend_from_slice(font);
    Some(out)
}

/// The table with `tag` from the sfnt table directory.
fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = usize::from(be16(font, 4)?);
    (0..count).find_map(|i| {
        let start = SFNT_TABLE_RECORDS + i * SFNT_TABLE_RECORD_LEN;
        let record = font.get(start..start + SFNT_TABLE_RECORD_LEN)?;
        if &record[..4] != tag {
            return None;
        }
        let offset = usize::try_from(be32(record, 8)?).ok()?;
        let len = usize::try_from(be32(record, 12)?).ok()?;
        font.get(offset..offset.checked_add(len)?)
    })
}

/// A name-table string as UTF-16LE. Prefers the Windows Unicode US-English record, then any
/// Unicode record, then Macintosh Roman (converted byte for byte, which is exact for ASCII).
fn name_utf16le(name: &[u8], id: u16) -> Option<Vec<u8>> {
    let count = usize::from(be16(name, 2)?);
    let storage = usize::from(be16(name, 4)?);
    let mut best: Option<(u8, Vec<u8>)> = None;
    for i in 0..count {
        let record = 6 + i * 12;
        let field = |at: usize| be16(name, record + at);
        let (
            Some(platform),
            Some(encoding),
            Some(language),
            Some(name_id),
            Some(len),
            Some(offset),
        ) = (field(0), field(2), field(4), field(6), field(8), field(10))
        else {
            break;
        };
        if name_id != id {
            continue;
        }
        let start = storage + usize::from(offset);
        let Some(raw) = name.get(start..start + usize::from(len)) else {
            continue;
        };
        let (rank, text): (u8, Vec<u8>) = match (platform, encoding) {
            (3, 1) | (0, _) => {
                let rank = if platform == 3 && language == WINDOWS_US_ENGLISH {
                    0
                } else {
                    1
                };
                (
                    rank,
                    raw.as_chunks::<2>()
                        .0
                        .iter()
                        .flat_map(|&[high, low]| [low, high])
                        .collect(),
                )
            }
            (1, 0) => (2, raw.iter().flat_map(|&b| [b, 0]).collect()),
            _ => continue,
        };
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, text));
        }
    }
    best.map(|(_, text)| text)
}

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal TrueType file with OS/2, head and name tables.
    fn tiny_font() -> Vec<u8> {
        let mut os2 = vec![0u8; 86];
        os2[1] = 1; // version 1
        os2[4..6].copy_from_slice(&700u16.to_be_bytes());
        os2[32] = 2; // PANOSE family type
        os2[62..64].copy_from_slice(&1u16.to_be_bytes()); // italic
        let mut head = vec![0u8; 54];
        head[8..12].copy_from_slice(&0xAABB_CCDDu32.to_be_bytes());
        let family: Vec<u8> = "Brand".encode_utf16().flat_map(u16::to_be_bytes).collect();
        let mut name = Vec::new();
        for v in [0u16, 1, 18, 3, 1, 0x0409, 1, family.len() as u16, 0] {
            name.extend(v.to_be_bytes());
        }
        name.extend(&family);
        let tables: [(&[u8; 4], &[u8]); 3] = [(b"OS/2", &os2), (b"head", &head), (b"name", &name)];
        let mut font = vec![0, 1, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0];
        let mut offset = 12 + 16 * tables.len();
        for (tag, data) in tables {
            font.extend(tag.as_slice());
            font.extend([0u8; 4]);
            font.extend((offset as u32).to_be_bytes());
            font.extend((data.len() as u32).to_be_bytes());
            offset += data.len();
        }
        for (_, data) in tables {
            font.extend(data);
        }
        font
    }

    #[test]
    fn wraps_truetype_in_an_eot_header() {
        let font = tiny_font();
        let out = fntdata(&font);
        let le32 = |at: usize| u32::from_le_bytes(out[at..at + 4].try_into().unwrap());
        assert_eq!(le32(0) as usize, out.len());
        assert_eq!(le32(4) as usize, font.len());
        assert_eq!(le32(8), EOT_VERSION);
        assert_eq!(out[16], 2, "PANOSE copied");
        assert_eq!(out[27], 1, "italic flag");
        assert_eq!(le32(28), 700, "weight");
        assert_eq!(u16::from_le_bytes([out[34], out[35]]), EOT_MAGIC);
        assert_eq!(le32(60), 0xAABB_CCDD, "checkSumAdjustment");
        let family_len = u16::from_le_bytes([out[82], out[83]]) as usize;
        let family: Vec<u16> = out[84..84 + family_len]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        assert_eq!(String::from_utf16(&family).unwrap(), "Brand");
        assert!(out.ends_with(&font));
    }

    #[test]
    fn leaves_other_and_malformed_fonts_unchanged() {
        assert_eq!(fntdata(b"OTTO-not-wrapped"), b"OTTO-not-wrapped");
        let mut truncated = tiny_font();
        truncated.truncate(40);
        assert_eq!(fntdata(&truncated), truncated);
    }
}
