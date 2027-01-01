use crate::{BASE_V1_ANIMATE, BASE_V1_ATTRS, Element, Kind, Presentation, Slide};
use std::collections::BTreeMap;

impl Presentation {
    /// Validate and replace the authored document as a single transaction.
    pub fn replace_authored(&mut self, replacement: Self) -> Result<(), String> {
        replacement.validate_authored()?;
        *self = replacement;
        Ok(())
    }

    /// An empty authored document is valid to edit but cannot be compiled.
    pub fn validate_authored(&self) -> Result<(), String> {
        if self.slides.is_empty() {
            let mut probe = self.clone();
            probe.slides.push(Slide {
                id: "validation".into(),
                notes: String::new(),
                fade: false,
                layout: None,
                transition: None,
                transition_duration: None,
                transition_dir: None,
                advance_on_click: None,
                advance_after: None,
                attrs: BTreeMap::new(),
                children: Vec::new(),
            });
            probe.nodes()?;
        } else {
            self.nodes()?;
        }
        Ok(())
    }

    pub(crate) fn has_structured_charts(&self) -> bool {
        let mut pending: Vec<&Element> = self
            .slides
            .iter()
            .flat_map(|slide| &slide.children)
            .collect();
        while let Some(element) = pending.pop() {
            if element.chart_data.is_some() {
                return true;
            }
            pending.extend(&element.children);
        }
        false
    }

    pub(crate) fn uses_rich_document(&self) -> bool {
        if self.transition.is_some() || self.transition_duration.is_some() {
            return true;
        }
        for slide in &self.slides {
            if slide.transition.is_some()
                || slide.transition_duration.is_some()
                || slide.transition_dir.is_some()
                || slide.advance_on_click.is_some()
                || slide.advance_after.is_some()
                || !slide.attrs.is_empty()
            {
                return true;
            }
        }
        let mut pending: Vec<&Element> = self
            .slides
            .iter()
            .flat_map(|slide| &slide.children)
            .collect();
        while let Some(element) = pending.pop() {
            if !is_base_v1_kind(element.kind) {
                return true;
            }
            if let Some(data) = &element.chart_data
                && (data.series.iter().any(|s| s.has_rich_options())
                    || element.attrs.get("kind").is_some_and(|k| {
                        !matches!(
                            k.as_str(),
                            "column" | "bar" | "line" | "area" | "pie" | "doughnut" | "radar"
                        )
                    }))
            {
                return true;
            }
            for (key, value) in &element.attrs {
                if !BASE_V1_ATTRS.contains(&key.as_str()) {
                    return true;
                }
                if key == "animate" && !BASE_V1_ANIMATE.contains(&value.as_str()) {
                    return true;
                }
            }
            pending.extend(&element.children);
        }
        false
    }
}

fn is_base_v1_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::H1
            | Kind::P
            | Kind::Span
            | Kind::Row
            | Kind::Column
            | Kind::Grid
            | Kind::Box
            | Kind::Shape
            | Kind::Img
            | Kind::Table
            | Kind::Tr
            | Kind::Td
            | Kind::Chart
            | Kind::Series
    )
}
