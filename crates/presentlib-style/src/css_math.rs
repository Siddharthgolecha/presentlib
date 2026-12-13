//! Resolve CSS math using fixed slide dimensions and computed font sizes.

use presentlib_ir::units::parse_length;
use presentlib_ir::{Length, SlideSize};

use crate::values::function_end;

#[derive(Clone, Copy)]
pub(crate) struct ValueEnv {
    pub(crate) font: f32,
    pub(crate) root_font: f32,
    pub(crate) viewport: SlideSize,
}

impl ValueEnv {
    pub(crate) fn resolve_font_percentage(self, value: String) -> String {
        match parse_length(&value) {
            Ok(Length::Percent(pct)) => format!("{}pt", self.font * pct / 100.0),
            _ => value,
        }
    }

    fn unit(self, unit: &str) -> Option<f32> {
        let width = self.viewport.width_pt / 100.0;
        let height = self.viewport.height_pt / 100.0;
        Some(match unit.to_ascii_lowercase().as_str() {
            "em" => self.font,
            "rem" => self.root_font,
            "vw" => width,
            "vh" => height,
            "vmin" => width.min(height),
            "vmax" => width.max(height),
            _ => return None,
        })
    }
}

pub(crate) fn resolve_lengths(input: &str, env: ValueEnv) -> Option<String> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        let ch = rest.chars().next()?;
        if matches!(ch, '\'' | '"') {
            let end = quoted_end(rest, ch)?;
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        if let Some((name, arguments)) = function_start(rest) {
            if matches!(name.as_str(), "calc" | "min" | "max" | "clamp" | "url") {
                let end = function_end(arguments)?;
                if name == "url" {
                    out.push_str(&rest[..name.len() + end + 2]);
                } else {
                    let mut parser = MathParser {
                        rest: &arguments[..end],
                        env,
                        depth: 0,
                    };
                    let value = parser.function(&name)?;
                    if !parser.rest.trim().is_empty() {
                        return None;
                    }
                    out.push_str(&value.css());
                }
                rest = &arguments[end + 1..];
                continue;
            }
            // Keep the name and opening parenthesis, then visit arguments normally.
            out.push_str(&rest[..name.len() + 1]);
            rest = arguments;
            continue;
        }
        if let Some((number, unit, remaining)) = numeric_token(rest) {
            let consumed = rest.len() - remaining.len();
            if let Some(factor) = env.unit(unit) {
                out.push_str(&MathValue::new(number * factor, "pt")?.css());
            } else {
                out.push_str(&rest[..consumed]);
            }
            rest = remaining;
            continue;
        }
        if is_ident(ch) {
            let end = rest.find(|c| !is_ident(c)).unwrap_or(rest.len());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    Some(out)
}

fn is_ident(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '-' || ch == '_'
}

fn quoted_end(text: &str, quote: char) -> Option<usize> {
    let mut chars = text.char_indices().skip(1);
    while let Some((i, ch)) = chars.next() {
        if ch == quote {
            return Some(i + 1);
        }
        if ch == '\\' {
            chars.next();
        }
    }
    None
}

fn function_start(text: &str) -> Option<(String, &str)> {
    let end = text.find(|c: char| !(c.is_ascii_alphabetic() || c == '-'))?;
    if end == 0 {
        return None;
    }
    Some((
        text[..end].to_ascii_lowercase(),
        text[end..].strip_prefix('(')?,
    ))
}

fn numeric_token(text: &str) -> Option<(f32, &str, &str)> {
    let mut n = 0;
    let bytes = text.as_bytes();
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        n += 1;
    }
    while bytes.get(n).is_some_and(u8::is_ascii_digit) {
        n += 1;
    }
    if bytes.get(n) == Some(&b'.') {
        n += 1;
        while bytes.get(n).is_some_and(u8::is_ascii_digit) {
            n += 1;
        }
    }
    if matches!(bytes.get(n), Some(b'e' | b'E')) {
        let mut digits = n + 1;
        if matches!(bytes.get(digits), Some(b'+' | b'-')) {
            digits += 1;
        }
        let end = digits
            + bytes[digits..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
        if end > digits {
            n = end;
        }
    }
    let number: f32 = text[..n].parse().ok()?;
    let end = if bytes.get(n) == Some(&b'%') {
        n + 1
    } else {
        n + text[n..]
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count()
    };
    Some((number, &text[n..end], &text[end..]))
}

#[derive(Clone, Copy)]
struct MathValue {
    number: f32,
    unit: &'static str,
}

impl MathValue {
    fn new(number: f32, unit: &'static str) -> Option<Self> {
        number.is_finite().then_some(Self { number, unit })
    }

    fn css(self) -> String {
        format!("{}{}", self.number, self.unit)
    }

    fn same_unit(self, other: Self) -> Option<()> {
        (self.unit == other.unit).then_some(())
    }
}

struct MathParser<'a> {
    rest: &'a str,
    env: ValueEnv,
    depth: usize,
}

impl MathParser<'_> {
    fn consume(&mut self, ch: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(rest) = self.rest.strip_prefix(ch) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn expression(&mut self) -> Option<MathValue> {
        let mut left = self.product()?;
        loop {
            let add = if self.consume('+') {
                true
            } else if self.consume('-') {
                false
            } else {
                break;
            };
            let right = self.product()?;
            left.same_unit(right)?;
            left = MathValue::new(
                if add {
                    left.number + right.number
                } else {
                    left.number - right.number
                },
                left.unit,
            )?;
        }
        Some(left)
    }

    fn product(&mut self) -> Option<MathValue> {
        let mut left = self.factor()?;
        loop {
            if self.consume('*') {
                let right = self.factor()?;
                let unit = match (left.unit, right.unit) {
                    ("", unit) | (unit, "") => unit,
                    _ => return None,
                };
                left = MathValue::new(left.number * right.number, unit)?;
            } else if self.consume('/') {
                let right = self.factor()?;
                if !right.unit.is_empty() || right.number == 0.0 {
                    return None;
                }
                left = MathValue::new(left.number / right.number, left.unit)?;
            } else {
                break;
            }
        }
        Some(left)
    }

    fn factor(&mut self) -> Option<MathValue> {
        if self.depth >= 32 {
            return None;
        }
        if self.consume('(') {
            self.depth += 1;
            let result = self.expression()?;
            self.depth -= 1;
            return self.consume(')').then_some(result);
        }
        if let Some((name, args)) = function_start(self.rest) {
            self.rest = args;
            self.depth += 1;
            let value = self.function(&name)?;
            self.depth -= 1;
            return self.consume(')').then_some(value);
        }
        let (number, unit, rest) = numeric_token(self.rest)?;
        self.rest = rest;
        match unit {
            "" => MathValue::new(number, ""),
            "%" => MathValue::new(number, "%"),
            _ => {
                if let Some(factor) = self.env.unit(unit) {
                    return MathValue::new(number * factor, "pt");
                }
                let unit = unit.to_ascii_lowercase();
                match parse_length(&format!("{number}{unit}")).ok()? {
                    Length::Pt(points) => MathValue::new(points, "pt"),
                    _ => None,
                }
            }
        }
    }

    fn function(&mut self, function: &str) -> Option<MathValue> {
        let first = self.expression()?;
        match function {
            "calc" => Some(first),
            "min" | "max" => {
                let mut value = first;
                while self.consume(',') {
                    let right = self.expression()?;
                    value.same_unit(right)?;
                    value.number = if function == "min" {
                        value.number.min(right.number)
                    } else {
                        value.number.max(right.number)
                    };
                }
                Some(value)
            }
            "clamp" => {
                self.consume(',').then_some(())?;
                let middle = self.expression()?;
                self.consume(',').then_some(())?;
                let max = self.expression()?;
                first.same_unit(middle)?;
                first.same_unit(max)?;
                MathValue::new(middle.number.min(max.number).max(first.number), first.unit)
            }
            _ => None,
        }
    }
}
