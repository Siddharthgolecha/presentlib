use crate::{Element, Presentation, Slide};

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
}
