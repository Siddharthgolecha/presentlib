//! Inspect container metadata only. The browser or Office decodes the audio samples.

pub(super) fn is_aac_m4a(bytes: &[u8]) -> bool {
    if bytes.get(4..8) != Some(b"ftyp") {
        return false;
    }
    let Some(movie) = child(bytes, b"moov") else {
        return false;
    };
    boxes(movie).any(|(kind, track)| kind == b"trak" && aac_track(track))
}

fn aac_track(track: &[u8]) -> bool {
    let Some(media) = child(track, b"mdia") else {
        return false;
    };
    if child(media, b"hdlr").and_then(|handler| handler.get(8..12)) != Some(b"soun") {
        return false;
    }
    let Some(entries) = child(media, b"minf")
        .and_then(|info| child(info, b"stbl"))
        .and_then(|table| child(table, b"stsd"))
        .and_then(|description| description.get(8..))
    else {
        return false;
    };
    boxes(entries).any(|(kind, entry)| {
        if kind != b"mp4a" {
            return false;
        }
        let offset = match entry.get(8..10) {
            Some([0, 0]) => 28,
            Some([0, 1]) => 44,
            Some([0, 2]) => 64,
            _ => return false,
        };
        let Some(children) = entry.get(offset..) else {
            return false;
        };
        child(children, b"esds")
            .or_else(|| child(children, b"wave").and_then(|wave| child(wave, b"esds")))
            .and_then(|full_box| full_box.get(4..))
            .is_some_and(aac_descriptor)
    })
}

fn child<'a>(bytes: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(bytes).find_map(|(kind, data)| (kind == name).then_some(data))
}

fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?);
        let kind = bytes.get(4..8)?;
        let (size, header) = match size {
            0 => (bytes.len(), 8),
            1 => (
                usize::try_from(u64::from_be_bytes(bytes.get(8..16)?.try_into().ok()?)).ok()?,
                16,
            ),
            size => (size as usize, 8),
        };
        let data = bytes.get(header..size)?;
        bytes = bytes.get(size..)?;
        Some((kind, data))
    })
}

fn descriptor(bytes: &[u8], expected: u8) -> Option<&[u8]> {
    if *bytes.first()? != expected {
        return None;
    }
    let mut len = 0usize;
    for (i, &value) in bytes.get(1..)?.iter().take(4).enumerate() {
        len = (len << 7) | usize::from(value & 0x7f);
        if value & 0x80 == 0 {
            return bytes.get(i + 2..)?.get(..len);
        }
    }
    None
}

fn aac_descriptor(bytes: &[u8]) -> bool {
    let Some(stream) = descriptor(bytes, 0x03) else {
        return false;
    };
    let Some(&flags) = stream.get(2) else {
        return false;
    };
    let mut offset = 3 + if flags & 0x80 != 0 { 2 } else { 0 };
    if flags & 0x40 != 0 {
        let Some(&url_length) = stream.get(offset) else {
            return false;
        };
        offset += 1 + usize::from(url_length);
    }
    if flags & 0x20 != 0 {
        offset += 2;
    }
    let Some(config) = stream.get(offset..).and_then(|rest| descriptor(rest, 0x04)) else {
        return false;
    };
    match config.first() {
        Some(0x66..=0x68) => config.len() >= 13,
        Some(0x40) => config
            .get(13..)
            .and_then(|rest| descriptor(rest, 0x05))
            .is_some_and(aac_config),
        _ => false,
    }
}

fn aac_config(bytes: &[u8]) -> bool {
    let [first, second, ..] = bytes else {
        return false;
    };
    let object = first >> 3;
    if object == 31 {
        return bytes.len() >= 3 && 32 + ((first & 7) << 3 | second >> 5) == 39;
    }
    matches!(object, 1..=6 | 17 | 19 | 20 | 23 | 29)
}

#[cfg(test)]
mod tests {
    use super::is_aac_m4a;

    fn mp4_box(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [
            ((body.len() + 8) as u32).to_be_bytes().as_slice(),
            name,
            body,
        ]
        .concat()
    }

    fn m4a(sample_entry: &[u8; 4], codec: u8, config: u8) -> Vec<u8> {
        let decoder = [&[0x04, 17, codec][..], &[0; 12], &[0x05, 2, config, 0x10]].concat();
        let descriptor = [&[0; 4][..], &[0x03, 22, 0, 1, 0], &decoder].concat();
        let sample = [&[0; 28][..], &mp4_box(b"esds", &descriptor)].concat();
        let desc = [
            &[0, 0, 0, 0, 0, 0, 0, 1][..],
            &mp4_box(sample_entry, &sample),
        ]
        .concat();
        let handler = mp4_box(b"hdlr", &[0, 0, 0, 0, 0, 0, 0, 0, b's', b'o', b'u', b'n']);
        let table = mp4_box(b"stbl", &mp4_box(b"stsd", &desc));
        let media = mp4_box(b"mdia", &[handler, mp4_box(b"minf", &table)].concat());
        [
            mp4_box(b"ftyp", b"M4A "),
            mp4_box(b"moov", &mp4_box(b"trak", &media)),
        ]
        .concat()
    }

    #[test]
    fn checks_the_codec_and_rejects_truncated_boxes() {
        let aac = m4a(b"mp4a", 0x40, 0x12);
        assert!(is_aac_m4a(&aac));
        assert!(!is_aac_m4a(&m4a(b"alac", 0x40, 0x12)));
        assert!(!is_aac_m4a(&m4a(b"mp4a", 0x6b, 0x12)));
        assert!(!is_aac_m4a(&m4a(b"mp4a", 0x40, 0xb2)));
        assert!(!is_aac_m4a(&aac[..aac.len() - 1]));
    }
}
