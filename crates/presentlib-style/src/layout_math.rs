//! Carry mixed length/percentage expressions through the cascade to layout.

use crate::ComputedStyle;
use crate::css_math::{MathValue, ValueEnv, layout_length, resolve_lengths};
use crate::values::split_top_level_ws;
use presentlib_ir::Theme;

pub use crate::css_math::LayoutLengthExpression;

#[derive(Clone, Copy)]
pub enum LayoutMathProperty {
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Top,
    Right,
    Bottom,
    Left,
}

use LayoutMathProperty::*;

impl LayoutMathProperty {
    fn from_css(name: &str) -> Option<Self> {
        Some(match name {
            "width" => Width,
            "height" => Height,
            "min-width" => MinWidth,
            "min-height" => MinHeight,
            "max-width" => MaxWidth,
            "max-height" => MaxHeight,
            "top" => Top,
            "right" => Right,
            "bottom" => Bottom,
            "left" => Left,
            _ => return None,
        })
    }

    pub fn is_inset(self) -> bool {
        matches!(self, Top | Right | Bottom | Left)
    }
}

pub type LayoutMath = [Option<LayoutLengthExpression>; 10];

impl ComputedStyle {
    pub fn layout_length_expression(
        &self,
        property: LayoutMathProperty,
    ) -> Option<&LayoutLengthExpression> {
        self.layout_math.as_ref()?[property as usize].as_ref()
    }

    fn set_layout_length_expression(
        &mut self,
        property: LayoutMathProperty,
        expression: Option<LayoutLengthExpression>,
    ) {
        if expression.is_some() || self.layout_math.is_some() {
            let math = self.layout_math.get_or_insert_with(Default::default);
            math[property as usize] = expression;
            if math.iter().all(Option::is_none) {
                self.layout_math = None;
            }
        }
    }

    pub(crate) fn clear_explicit_size_math(&mut self) {
        self.set_layout_length_expression(Width, None);
        self.set_layout_length_expression(Height, None);
    }

    pub(crate) fn copy_layout_math_property(&mut self, name: &str, source: &Self) {
        if let Some(property) = LayoutMathProperty::from_css(name) {
            self.set_layout_length_expression(
                property,
                source.layout_length_expression(property).cloned(),
            );
        }
    }
}

struct ResolvedValue {
    css: String,
    expression: Option<LayoutLengthExpression>,
}

fn resolve(value: &str, env: ValueEnv) -> Option<ResolvedValue> {
    if let Some(MathValue::Mixed(expression)) = layout_length(value, env) {
        // Keep the matching ordinary property explicit for placeholder and
        // sizing defaults. The layout engine substitutes the actual expression.
        Some(ResolvedValue {
            css: "0pt".into(),
            expression: Some(expression),
        })
    } else {
        Some(ResolvedValue {
            css: resolve_lengths(value, env)?,
            expression: None,
        })
    }
}

pub(crate) fn apply_layout_math(
    name: &str,
    value: &str,
    env: ValueEnv,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> Option<bool> {
    let apply_declaration = crate::declarations::apply_declaration;
    if name == "inset" {
        let properties = [Top, Right, Bottom, Left];
        let values = split_top_level_ws(value);
        let Some(indices) = (match values.len() {
            1 => Some([0, 0, 0, 0]),
            2 => Some([0, 1, 0, 1]),
            3 => Some([0, 1, 2, 1]),
            4 => Some([0, 1, 2, 3]),
            _ => None,
        }) else {
            return Some(false);
        };
        let Some(mut values) = values
            .into_iter()
            .map(|value| resolve(value, env))
            .collect::<Option<Vec<_>>>()
        else {
            return Some(false);
        };
        let css = values
            .iter()
            .map(|value| value.css.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let applied = apply_declaration(name, &css, style, theme);
        if applied {
            let expressions: Vec<_> = values
                .iter_mut()
                .map(|value| value.expression.take())
                .collect();
            for (property, index) in properties.into_iter().zip(indices) {
                style.set_layout_length_expression(property, expressions[index].clone());
            }
        }
        return Some(applied);
    }
    let property = LayoutMathProperty::from_css(name)?;
    let Some(value) = resolve(value, env) else {
        return Some(false);
    };
    let applied = apply_declaration(name, &value.css, style, theme);
    if applied {
        style.set_layout_length_expression(property, value.expression);
    }
    Some(applied)
}
