//! Shared parsing and formatting for internal presentation links.

use std::collections::HashMap;

/// A hyperlink to a named custom show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomShowHref {
    pub name: String,
    pub show_and_return: bool,
}

/// Parse `#show:<name>[?return=true|false]` links.
///
/// Percent escapes in the name are decoded as UTF-8. `None` means this is not a custom-show
/// link; malformed custom-show links return `Some(Err(_))` so callers can reject them.
pub fn parse_custom_show_href(href: &str) -> Option<Result<CustomShowHref, &'static str>> {
    let target = href.strip_prefix("#show:")?;
    let (encoded_name, show_and_return) = match target.rsplit_once("?return=") {
        Some((name, value)) if value.eq_ignore_ascii_case("true") => (name, true),
        Some((name, value)) if value.eq_ignore_ascii_case("false") => (name, false),
        Some(_) => {
            return Some(Err(
                "custom-show links accept only '?return=true' or '?return=false'",
            ));
        }
        None => (target, false),
    };
    let name = match percent_decode(encoded_name) {
        Ok(name) => name,
        Err(_) => return Some(Err("custom-show link name has invalid percent encoding")),
    };
    if name.trim().is_empty() {
        return Some(Err("custom-show link requires a non-empty show name"));
    }
    Some(Ok(CustomShowHref {
        name,
        show_and_return,
    }))
}

/// Format a custom-show hyperlink, percent-encoding the name so reserved characters round-trip.
pub fn format_custom_show_href(name: &str, show_and_return: bool) -> String {
    let mut href = format!("#show:{}", percent_encode(name));
    if show_and_return {
        href.push_str("?return=true");
    }
    href
}

/// Resolve a named custom-show href from lowercase names to 1-based PowerPoint show IDs.
pub fn resolve_custom_show_target(
    href: &str,
    targets: &HashMap<String, usize>,
) -> Option<(usize, bool)> {
    let link = parse_custom_show_href(href)?.ok()?;
    let id = *targets.get(&link.name.to_ascii_lowercase())?;
    Some((id, link.show_and_return))
}

/// Parse the native PowerPoint action URI and return `(custom show id, show-and-return)`.
pub fn parse_custom_show_action(action: &str) -> Option<(usize, bool)> {
    let scheme_len = "ppaction://".len();
    if !action
        .get(..scheme_len)?
        .eq_ignore_ascii_case("ppaction://")
    {
        return None;
    }
    let action = action.get(scheme_len..)?;
    let prefix_len = "customshow?id=".len();
    if !action
        .get(..prefix_len)?
        .eq_ignore_ascii_case("customshow?id=")
    {
        return None;
    }
    let query = action.get(prefix_len..)?;
    let (id, show_and_return) = match query.split_once("&return=") {
        Some((id, value)) if value.eq_ignore_ascii_case("true") => (id, true),
        Some((id, value)) if value.eq_ignore_ascii_case("false") => (id, false),
        Some(_) => return None,
        None => (query, false),
    };
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((id.parse().ok()?, show_and_return))
}

/// Format the native PowerPoint custom-show action URI.
pub fn format_custom_show_action(id: usize, show_and_return: bool) -> String {
    if show_and_return {
        format!("ppaction://customshow?id={id}&return=true")
    } else {
        format!("ppaction://customshow?id={id}")
    }
}

fn percent_decode(encoded: &str) -> Result<String, &'static str> {
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut input = encoded.bytes();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input
                .next()
                .and_then(hex_value)
                .ok_or("invalid percent escape")?;
            let low = input
                .next()
                .and_then(hex_value)
                .ok_or("invalid percent escape")?;
            bytes.push((high << 4) | low);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).map_err(|_| "invalid UTF-8 encoding")
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_show_hrefs_round_trip_names_and_return_setting() {
        for (name, returns) in [
            ("Executive", false),
            ("Quarterly review? Q&A", true),
            ("招待", false),
        ] {
            let href = format_custom_show_href(name, returns);
            assert_eq!(
                parse_custom_show_href(&href),
                Some(Ok(CustomShowHref {
                    name: name.to_string(),
                    show_and_return: returns,
                }))
            );
        }
        assert_eq!(
            parse_custom_show_href("#show:Executive?return=FALSE"),
            Some(Ok(CustomShowHref {
                name: "Executive".into(),
                show_and_return: false,
            }))
        );
    }

    #[test]
    fn custom_show_href_rejects_empty_and_malformed_targets() {
        for href in ["#show:", "#show:Executive?return=maybe", "#show:Q%2G"] {
            assert!(parse_custom_show_href(href).unwrap().is_err(), "{href}");
        }
        assert_eq!(parse_custom_show_href("#slide-2"), None);
    }

    #[test]
    fn custom_show_actions_use_numeric_ids_and_optional_return_flag() {
        for (id, returns) in [(0, false), (7, true)] {
            let action = format_custom_show_action(id, returns);
            assert_eq!(parse_custom_show_action(&action), Some((id, returns)));
        }
        for action in [
            "ppaction://customshow?id=",
            "ppaction://customshow?id=7&return=maybe",
            "ppaction://customshow?id=7&other=true",
            "ppaction://customshow?id=-1",
        ] {
            assert_eq!(parse_custom_show_action(action), None, "{action}");
        }
    }
}
