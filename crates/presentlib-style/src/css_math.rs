//! Resolve CSS math using fixed slide dimensions and computed font sizes.

use presentlib_ir::units::parse_length;
use presentlib_ir::{Length, SlideSize};
use serde::{Deserialize, Serialize};

use crate::LayoutLengthExpression as Expr;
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
                        mixed_budget: 0,
                    };
                    let value = parser.function(&name)?;
                    if !parser.rest.trim().is_empty() {
                        return None;
                    }
                    out.push_str(&value.css()?);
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
                out.push_str(&MathValue::new(number * factor, "pt")?.css()?);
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

/// A CSS length whose percentage depends on the layout engine's containing size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LayoutLengthExpression {
    Points(f32),
    Percent(f32),
    Sum(Box<Self>, Box<Self>),
    Scale(Box<Self>, f32),
    Min(Box<Self>, Box<Self>),
    Max(Box<Self>, Box<Self>),
}

impl LayoutLengthExpression {
    pub fn resolve(&self, basis: f32) -> f32 {
        match self {
            Self::Points(value) => *value,
            Self::Percent(value) => basis * (*value / 100.0),
            Self::Sum(left, right) => left.resolve(basis) + right.resolve(basis),
            Self::Scale(value, scale) => value.resolve(basis) * scale,
            Self::Min(left, right) => left.resolve(basis).min(right.resolve(basis)),
            Self::Max(left, right) => left.resolve(basis).max(right.resolve(basis)),
        }
    }
}

pub(crate) enum MathValue {
    Constant { number: f32, unit: &'static str },
    Mixed(LayoutLengthExpression),
}

impl MathValue {
    fn new(number: f32, unit: &'static str) -> Option<Self> {
        number
            .is_finite()
            .then_some(Self::Constant { number, unit })
    }

    pub(crate) fn css(self) -> Option<String> {
        match self {
            Self::Constant { number, unit } => Some(format!("{number}{unit}")),
            Self::Mixed(_) => None,
        }
    }

    fn scalar(&self) -> Option<f32> {
        match self {
            Self::Constant { number, unit: "" } => Some(*number),
            _ => None,
        }
    }

    fn into_length(self) -> Option<LayoutLengthExpression> {
        match self {
            Self::Constant { number, unit: "pt" } => Some(LayoutLengthExpression::Points(number)),
            Self::Constant { number, unit: "%" } => Some(LayoutLengthExpression::Percent(number)),
            Self::Mixed(expr) => Some(expr),
            _ => None,
        }
    }

    fn scale(self, scale: f32, parser: &mut MathParser<'_>) -> Option<Self> {
        match self {
            Self::Constant { number, unit } => Self::new(number * scale, unit),
            Self::Mixed(expr) if scale.is_finite() => {
                parser.mixed(LayoutLengthExpression::Scale(Box::new(expr), scale))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Add,
    Sub,
    Min,
    Max,
}

impl Operation {
    fn apply(
        self,
        left: MathValue,
        right: MathValue,
        parser: &mut MathParser<'_>,
    ) -> Option<MathValue> {
        if let (
            MathValue::Constant { number: lhs, unit },
            MathValue::Constant {
                number: rhs,
                unit: right_unit,
            },
        ) = (&left, &right)
            && unit == right_unit
        {
            let result = match self {
                Self::Add => lhs + rhs,
                Self::Sub => lhs - rhs,
                Self::Min => lhs.min(*rhs),
                Self::Max => lhs.max(*rhs),
            };
            return MathValue::new(result, unit);
        }

        let left = Box::new(left.into_length()?);
        let right = Box::new(right.into_length()?);
        parser.mixed(match self {
            Self::Add => Expr::Sum(left, right),
            Self::Sub => Expr::Sum(left, Box::new(Expr::Scale(right, -1.0))),
            Self::Min => Expr::Min(left, right),
            Self::Max => Expr::Max(left, right),
        })
    }
}

/// A standalone authored length, optionally dependent on the containing block.
pub(crate) fn layout_length(input: &str, env: ValueEnv) -> Option<MathValue> {
    let (name, arguments) = function_start(input.trim())?;
    let end = function_end(arguments)?;
    if !arguments[end + 1..].trim().is_empty() {
        return None;
    }
    let mut parser = MathParser {
        rest: &arguments[..end],
        env,
        depth: 0,
        mixed_budget: 128,
    };
    let result = parser.function(&name)?;
    parser.rest.trim().is_empty().then_some(result)
}

struct MathParser<'a> {
    rest: &'a str,
    env: ValueEnv,
    depth: usize,
    mixed_budget: usize,
}

impl MathParser<'_> {
    // Bound the depth and total evaluation cost of expressions even when the
    // authored source contains one long, unparenthesized sum.
    fn mixed(&mut self, value: LayoutLengthExpression) -> Option<MathValue> {
        self.mixed_budget = self.mixed_budget.checked_sub(1)?;
        Some(MathValue::Mixed(value))
    }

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
            let operation = if self.consume('+') {
                Operation::Add
            } else if self.consume('-') {
                Operation::Sub
            } else {
                break;
            };
            let right = self.product()?;
            left = operation.apply(left, right, self)?;
        }
        Some(left)
    }

    fn product(&mut self) -> Option<MathValue> {
        let mut left = self.factor()?;
        loop {
            if self.consume('*') {
                let right = self.factor()?;
                left = if let Some(scale) = left.scalar() {
                    right.scale(scale, self)?
                } else {
                    left.scale(right.scalar()?, self)?
                };
            } else if self.consume('/') {
                let right = self.factor()?.scalar()?;
                if right == 0.0 {
                    return None;
                }
                left = match left {
                    MathValue::Constant { number, unit } => MathValue::new(number / right, unit)?,
                    MathValue::Mixed(_) => left.scale(right.recip(), self)?,
                };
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
                let operation = if function == "min" {
                    Operation::Min
                } else {
                    Operation::Max
                };
                let mut value = first;
                while self.consume(',') {
                    let right = self.expression()?;
                    value = operation.apply(value, right, self)?;
                }
                Some(value)
            }
            "clamp" => {
                self.consume(',').then_some(())?;
                let middle = self.expression()?;
                self.consume(',').then_some(())?;
                let max = self.expression()?;
                let bounded = Operation::Min.apply(middle, max, self)?;
                Operation::Max.apply(first, bounded, self)
            }
            _ => None,
        }
    }
}
