use std::collections::BTreeMap;

use presentlib_xml::El;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::{ImportError, Relationship};

fn attribute(reader: &Reader<&[u8]>, element: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    element
        .try_get_attribute(key)
        .ok()
        .flatten()
        .and_then(|attr| {
            attr.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .ok()
                .map(|value| value.into_owned())
        })
}

fn elements(
    bytes: &[u8],
    mut inspect: impl FnMut(&Reader<&[u8]>, &BytesStart<'_>) -> Result<(), ImportError>,
) -> Result<(), ImportError> {
    let mut reader = Reader::from_reader(bytes);
    loop {
        match reader.read_event()? {
            Event::Start(element) | Event::Empty(element) => inspect(&reader, &element)?,
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

pub(super) fn relationships(bytes: &[u8]) -> Result<Vec<Relationship>, ImportError> {
    let mut result = Vec::new();
    elements(bytes, |reader, element| {
        if element.local_name().as_ref() == b"Relationship" {
            let required = |name| {
                attribute(reader, element, name).ok_or_else(|| {
                    ImportError::new("a package relationship is missing a required attribute")
                })
            };
            result.push(Relationship {
                id: required(b"Id")?,
                kind: required(b"Type")?,
                target: required(b"Target")?,
                mode: attribute(reader, element, b"TargetMode"),
            });
        }
        Ok(())
    })?;
    Ok(result)
}

pub(super) fn relationships_document(relationships: &[Relationship]) -> String {
    El::new("Relationships")
        .attr(
            "xmlns",
            "http://schemas.openxmlformats.org/package/2006/relationships",
        )
        .children(relationships.iter().map(Relationship::element))
        .to_document()
}

pub(super) struct ContentTypes {
    pub overrides: BTreeMap<String, String>,
    pub defaults: BTreeMap<String, String>,
}

impl ContentTypes {
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        let mut types = Self {
            overrides: BTreeMap::new(),
            defaults: BTreeMap::new(),
        };
        elements(bytes, |reader, element| {
            let mime = || attribute(reader, element, b"ContentType");
            match element.local_name().as_ref() {
                b"Override" => {
                    if let (Some(part), Some(mime)) =
                        (attribute(reader, element, b"PartName"), mime())
                    {
                        types
                            .overrides
                            .insert(part.trim_start_matches('/').to_string(), mime);
                    }
                }
                b"Default" => {
                    if let (Some(ext), Some(mime)) =
                        (attribute(reader, element, b"Extension"), mime())
                    {
                        types.defaults.insert(ext.to_ascii_lowercase(), mime);
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(types)
    }

    pub fn for_part(&self, path: &str) -> Option<&str> {
        self.overrides
            .get(path)
            .or_else(|| {
                let (_, ext) = path.rsplit_once('.')?;
                self.defaults.get(&ext.to_ascii_lowercase())
            })
            .map(String::as_str)
    }
}

pub(super) fn presentation(bytes: &[u8]) -> Result<((i64, i64), Vec<String>), ImportError> {
    let mut size = None;
    let mut ids = Vec::new();
    elements(bytes, |reader, element| {
        match element.local_name().as_ref() {
            b"sldSz" => {
                let dim = |key| attribute(reader, element, key)?.parse::<i64>().ok();
                size = dim(b"cx").zip(dim(b"cy"));
            }
            b"sldId" => {
                // The numeric presentation ID is unqualified. Relationship IDs have a prefix.
                if let Some(attr) = element.attributes().flatten().find(|attr| {
                    attr.key.local_name().as_ref() == b"id" && attr.key.prefix().is_some()
                }) {
                    ids.push(
                        attr.decoded_and_normalized_value(
                            quick_xml::XmlVersion::Implicit1_0,
                            reader.decoder(),
                        )
                        .map_err(|error| ImportError::new(error.to_string()))?
                        .into_owned(),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok((
        size.ok_or_else(|| ImportError::new("the source presentation has no slide size"))?,
        ids,
    ))
}

/// Imported masters need layout IDs distinct from other masters in the destination.
pub(super) fn offset_layout_ids(bytes: &[u8], offset: &mut u32) -> Result<Vec<u8>, ImportError> {
    let mut reader = Reader::from_reader(bytes);
    let mut writer = quick_xml::Writer::new(Vec::with_capacity(bytes.len()));
    loop {
        let event = match reader.read_event()? {
            Event::Start(element) if element.local_name().as_ref() == b"sldLayoutId" => {
                Event::Start(layout_id(element, offset)?)
            }
            Event::Empty(element) if element.local_name().as_ref() == b"sldLayoutId" => {
                Event::Empty(layout_id(element, offset)?)
            }
            Event::Eof => return Ok(writer.into_inner()),
            event => event,
        };
        writer
            .write_event(event)
            .map_err(|error| ImportError::new(error.to_string()))?;
    }
}

fn layout_id<'a>(element: BytesStart<'a>, offset: &mut u32) -> Result<BytesStart<'a>, ImportError> {
    let id = 0xA000_0000u32
        .checked_add(*offset)
        .ok_or_else(|| ImportError::new("too many slide layout IDs"))?;
    *offset += 1;
    let mut updated = element.clone();
    updated.clear_attributes();
    for attr in element.attributes() {
        let attr = attr.map_err(|error| ImportError::new(error.to_string()))?;
        if attr.key.as_ref() != b"id" {
            updated.push_attribute(attr);
        }
    }
    updated.push_attribute(("id", id.to_string().as_str()));
    Ok(updated)
}
