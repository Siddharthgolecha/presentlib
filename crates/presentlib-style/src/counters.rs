use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Counters(Vec<HashMap<String, i32>>);

impl Counters {
    pub(crate) fn enter(&mut self) {
        self.0.push(HashMap::new());
    }

    pub(crate) fn leave(&mut self) {
        self.0.pop();
    }

    pub(crate) fn apply(&mut self, resets: &[(String, i32)], increments: &[(String, i32)]) {
        let Some(scope) = self.0.last_mut() else {
            return;
        };
        scope.extend(resets.iter().cloned());
        for (name, amount) in increments {
            if let Some(value) = self
                .0
                .iter_mut()
                .rev()
                .find_map(|scope| scope.get_mut(name))
            {
                *value = value.saturating_add(*amount);
            } else if let Some(scope) = self.0.last_mut() {
                scope.insert(name.clone(), *amount);
            }
        }
    }

    pub(crate) fn value(&self, name: &str) -> i32 {
        self.0
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .copied()
            .unwrap_or(0)
    }
}

pub(crate) fn counter_name(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic()
        || first == '_'
        || first == '-'
            && chars
                .clone()
                .next()
                .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '-'))
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        && ![
            "none",
            "initial",
            "inherit",
            "unset",
            "revert",
            "revert-layer",
            "default",
        ]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

pub(crate) fn parse_counter_list(value: &str, default: i32) -> Option<Vec<(String, i32)>> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut tokens = value.split_whitespace().peekable();
    let mut values = Vec::new();
    while let Some(name) = tokens.next() {
        if !counter_name(name) {
            return None;
        }
        let amount = tokens.peek().and_then(|token| token.parse::<i32>().ok());
        if amount.is_some() {
            tokens.next();
        }
        values.push((name.to_owned(), amount.unwrap_or(default)));
    }
    (!values.is_empty()).then_some(values)
}
