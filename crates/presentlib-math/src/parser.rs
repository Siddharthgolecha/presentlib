//! Pure-Rust LaTeX math parser into a typed `MathNode` AST.

#[derive(Debug, Clone, PartialEq)]
pub enum MathNode {
    Row(Vec<MathNode>),
    Ident(String),
    Number(String),
    Operator(String),
    Text(String),
    Bold(Box<MathNode>),
    Frac(Box<MathNode>, Box<MathNode>),
    Sqrt(Box<MathNode>),
    Sup(Box<MathNode>, Box<MathNode>),
    Sub(Box<MathNode>, Box<MathNode>),
    SubSup {
        base: Box<MathNode>,
        sub: Box<MathNode>,
        sup: Box<MathNode>,
    },
    Nary {
        op: String,
        sub: Option<Box<MathNode>>,
        sup: Option<Box<MathNode>>,
        body: Option<Box<MathNode>>,
    },
    GroupChr {
        chr: char,
        pos_bottom: bool,
        expr: Box<MathNode>,
        label: Option<Box<MathNode>>,
    },
    Delim {
        left: String,
        right: String,
        inner: Box<MathNode>,
    },
    Cases(Vec<(MathNode, Option<MathNode>)>),
    Aligned(Vec<Vec<MathNode>>),
    Matrix {
        left: String,
        right: String,
        rows: Vec<Vec<MathNode>>,
    },
}

/// Operators that are typeset with extra space around them (relations and binary connectives).
pub fn is_spaced_operator(op: &str) -> bool {
    matches!(
        op,
        "=" | "+"
            | "−"
            | "<"
            | ">"
            | "≤"
            | "≥"
            | "≠"
            | "≈"
            | "≡"
            | "∧"
            | "∨"
            | "∈"
            | "∉"
            | "→"
            | "⇒"
            | "⟶"
            | "↦"
    )
}

/// Parse a LaTeX math string into a `MathNode` AST.
pub fn parse_latex(input: &str) -> MathNode {
    parse_latex_with_diagnostics(input).0
}

/// Parse a LaTeX math string and also return any unrecognized `\command` names.
pub fn parse_latex_with_diagnostics(input: &str) -> (MathNode, Vec<String>) {
    let mut p = Parser::new(input);
    let nodes = p.parse_sequence(&[]);
    (flatten_row(nodes), p.unknown_commands)
}

fn flatten_row(mut nodes: Vec<MathNode>) -> MathNode {
    match nodes.pop() {
        Some(only) if nodes.is_empty() => only,
        Some(last) => {
            nodes.push(last);
            MathNode::Row(nodes)
        }
        None => MathNode::Row(nodes),
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    unknown_commands: Vec<String>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            unknown_commands: Vec::new(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    fn parse_sequence(&mut self, stops: &[&str]) -> Vec<MathNode> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            if self.is_eof() {
                break;
            }
            if stops.iter().any(|st| self.starts_with(st)) {
                break;
            }
            if self.peek() == Some('}') {
                break;
            }
            if let Some(atom) = self.parse_scripted_atom() {
                out.push(atom);
            } else {
                self.bump();
            }
        }
        out
    }

    fn starts_nary_stop(&self) -> bool {
        let r = self.rest().trim_start();
        let Some(first) = r.chars().next() else {
            return true;
        };
        if matches!(
            first,
            '=' | '<'
                | '>'
                | '+'
                | '-'
                | ','
                | ';'
                | ')'
                | ']'
                | '}'
                | '&'
                | '∧'
                | '∨'
                | '≤'
                | '≥'
                | '≠'
        ) {
            return true;
        }
        for kw in [
            "\\\\",
            "\\right",
            "\\end",
            "\\le",
            "\\leq",
            "\\ge",
            "\\geq",
            "\\ne",
            "\\neq",
            "\\approx",
            "\\equiv",
            "\\land",
            "\\wedge",
            "\\lor",
            "\\vee",
            "\\to",
            "\\rightarrow",
            "\\Rightarrow",
            "\\implies",
            "\\iff",
            "\\Leftrightarrow",
            "\\in",
            "\\notin",
        ] {
            if let Some(after) = r.strip_prefix(kw)
                && (!kw.starts_with('\\')
                    || kw == "\\\\"
                    || !after.starts_with(|c: char| c.is_ascii_alphabetic()))
            {
                return true;
            }
        }
        false
    }

    fn parse_scripted_atom(&mut self) -> Option<MathNode> {
        let base = self.parse_atom()?;
        let mut sub: Option<MathNode> = None;
        let mut sup: Option<MathNode> = None;

        loop {
            self.skip_ws();
            if self.peek() == Some('_') && sub.is_none() {
                self.bump();
                self.skip_ws();
                sub = self.parse_atom();
            } else if self.peek() == Some('^') && sup.is_none() {
                self.bump();
                self.skip_ws();
                sup = self.parse_atom();
            } else {
                break;
            }
        }

        // Attach sub/sup and trailing operand term onto Nary operators (\sum, \prod, \int, \bigvee, \bigwedge)
        if let MathNode::Nary { op, .. } = base {
            let mut body_items = Vec::new();
            while !self.starts_nary_stop() {
                if let Some(next) = self.parse_scripted_atom() {
                    body_items.push(next);
                } else {
                    break;
                }
            }
            let body = if body_items.is_empty() {
                None
            } else {
                Some(Box::new(flatten_row(body_items)))
            };
            return Some(MathNode::Nary {
                op,
                sub: sub.map(Box::new),
                sup: sup.map(Box::new),
                body,
            });
        }

        Some(match (sub, sup) {
            (Some(sb), Some(sp)) => MathNode::SubSup {
                base: Box::new(base),
                sub: Box::new(sb),
                sup: Box::new(sp),
            },
            (Some(sb), None) => MathNode::Sub(Box::new(base), Box::new(sb)),
            (None, Some(sp)) => MathNode::Sup(Box::new(base), Box::new(sp)),
            (None, None) => base,
        })
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        self.skip_ws();
        let ch = self.peek()?;
        match ch {
            '{' => {
                self.bump();
                let inner = self.parse_sequence(&["}"]);
                if self.peek() == Some('}') {
                    self.bump();
                }
                Some(flatten_row(inner))
            }
            '\\' => Some(self.parse_command()),
            c if c.is_ascii_digit() => {
                let start = self.pos;
                while let Some(d) = self.peek() {
                    if d.is_ascii_digit() || d == '.' {
                        self.bump();
                    } else {
                        break;
                    }
                }
                Some(MathNode::Number(self.src[start..self.pos].to_string()))
            }
            c if c.is_ascii_alphabetic() => {
                let start = self.pos;
                while let Some(a) = self.peek() {
                    if a.is_ascii_alphabetic() {
                        self.bump();
                    } else {
                        break;
                    }
                }
                Some(MathNode::Ident(self.src[start..self.pos].to_string()))
            }
            '-' => {
                self.bump();
                Some(MathNode::Operator("−".to_string()))
            }
            // Everything else, including `+ = < > , : ; ! / ( ) [ ] |`, is a literal operator.
            _ => {
                self.bump();
                Some(MathNode::Operator(ch.to_string()))
            }
        }
    }

    fn read_braced_raw(&mut self) -> String {
        self.skip_ws();
        if self.peek() != Some('{') {
            return String::new();
        }
        self.bump();
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(c) = self.peek() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    let s = self.src[start..self.pos].to_string();
                    self.bump();
                    return s;
                }
            }
            self.bump();
        }
        self.src[start..self.pos].to_string()
    }

    fn read_delim_token(&mut self) -> String {
        self.skip_ws();
        if self.peek() == Some('\\') {
            self.bump();
            if let Some(c) = self.peek()
                && !c.is_ascii_alphabetic()
            {
                self.bump();
                return c.to_string();
            }
            let cmd = self.read_command_name();
            if let Some(sym) = symbol_lookup(&cmd) {
                return sym.to_string();
            }
            if !self.unknown_commands.contains(&cmd) {
                self.unknown_commands.push(cmd.clone());
            }
            return cmd;
        }
        if let Some(c) = self.bump() {
            if c == '.' {
                String::new()
            } else {
                c.to_string()
            }
        } else {
            String::new()
        }
    }

    fn read_command_name(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                self.bump();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    /// Parse one required argument, or an empty text node when the input ends.
    fn parse_required_atom(&mut self) -> MathNode {
        self.parse_atom()
            .unwrap_or_else(|| MathNode::Text(String::new()))
    }

    fn parse_command(&mut self) -> MathNode {
        self.bump(); // '\'
        if let Some(c) = self.peek()
            && !c.is_ascii_alphabetic()
        {
            self.bump();
            return match c {
                ',' | ';' | ':' | ' ' => MathNode::Text(" ".to_string()),
                _ => MathNode::Operator(c.to_string()),
            };
        }

        let cmd = self.read_command_name();
        if let Some(op) = nary_operator(&cmd) {
            return MathNode::Nary {
                op: op.to_string(),
                sub: None,
                sup: None,
                body: None,
            };
        }
        match cmd.as_str() {
            "frac" | "dfrac" | "tfrac" => {
                let num = self.parse_required_atom();
                let den = self.parse_required_atom();
                MathNode::Frac(Box::new(num), Box::new(den))
            }
            "sqrt" => {
                self.skip_ws();
                if self.peek() == Some('[') {
                    // The optional root index is not rendered.
                    while let Some(c) = self.bump() {
                        if c == ']' {
                            break;
                        }
                    }
                }
                MathNode::Sqrt(Box::new(self.parse_required_atom()))
            }
            "text" | "textrm" | "mathrm" | "operatorname" | "mathsf" | "mathtt" => {
                MathNode::Text(self.read_braced_raw())
            }
            "mathbb" => MathNode::Text(map_blackboard_bold(&self.read_braced_raw())),
            "mathcal" => MathNode::Text(map_mathcal(&self.read_braced_raw())),
            "mathbf" | "boldsymbol" | "bm" => MathNode::Bold(Box::new(self.parse_required_atom())),
            "underbrace" => self.parse_group_chr('⏟', true, '_'),
            "overbrace" => self.parse_group_chr('⏞', false, '^'),
            "quad" => MathNode::Text("  ".to_string()),
            "qquad" => MathNode::Text("    ".to_string()),
            "left" => self.parse_delimited(),
            "begin" => {
                let env = self.read_braced_raw();
                self.parse_environment(&env)
            }
            other => self.symbol_or_unknown(other),
        }
    }

    /// `\underbrace{expr}_{label}` / `\overbrace{expr}^{label}`.
    fn parse_group_chr(&mut self, chr: char, pos_bottom: bool, label_marker: char) -> MathNode {
        let expr = self.parse_required_atom();
        self.skip_ws();
        let label = if self.peek() == Some(label_marker) {
            self.bump();
            self.skip_ws();
            self.parse_atom().map(Box::new)
        } else {
            None
        };
        MathNode::GroupChr {
            chr,
            pos_bottom,
            expr: Box::new(expr),
            label,
        }
    }

    /// `\left( ... \right)` after the `\left` keyword has been consumed.
    fn parse_delimited(&mut self) -> MathNode {
        const RIGHT: &str = "\\right";
        let left = self.read_delim_token();
        let inner = self.parse_sequence(&[RIGHT]);
        let right = if self.starts_with(RIGHT) {
            for _ in 0..RIGHT.len() {
                self.bump();
            }
            self.read_delim_token()
        } else {
            String::new()
        };
        MathNode::Delim {
            left,
            right,
            inner: Box::new(flatten_row(inner)),
        }
    }

    fn symbol_or_unknown(&mut self, name: &str) -> MathNode {
        if let Some(sym) = symbol_lookup(name) {
            return MathNode::Operator(sym.to_string());
        }
        if !name.is_empty() && !self.unknown_commands.iter().any(|c| c == name) {
            self.unknown_commands.push(name.to_string());
        }
        MathNode::Text(name.to_string())
    }

    fn parse_environment(&mut self, env: &str) -> MathNode {
        let end_marker = format!("\\end{{{env}}}");
        let mut rows: Vec<Vec<MathNode>> = Vec::new();
        let mut current_row: Vec<MathNode> = Vec::new();

        loop {
            let cell_nodes = self.parse_sequence(&["&", "\\\\", &end_marker]);
            current_row.push(flatten_row(cell_nodes));

            self.skip_ws();
            if self.starts_with(&end_marker) {
                for _ in 0..end_marker.len() {
                    self.bump();
                }
                rows.push(current_row);
                break;
            } else if self.starts_with("&") {
                self.bump();
            } else if self.starts_with("\\\\") {
                self.bump();
                self.bump();
                rows.push(std::mem::take(&mut current_row));
            } else {
                rows.push(current_row);
                break;
            }
        }

        match env {
            "cases" => {
                let pairs = rows
                    .into_iter()
                    .filter(|r| !r.is_empty())
                    .map(|mut r| {
                        let first = r.remove(0);
                        let cond = if !r.is_empty() {
                            Some(r.remove(0))
                        } else {
                            None
                        };
                        (first, cond)
                    })
                    .collect();
                MathNode::Cases(pairs)
            }
            "aligned" | "align" | "align*" => MathNode::Aligned(rows),
            "pmatrix" => MathNode::Matrix {
                left: "(".into(),
                right: ")".into(),
                rows,
            },
            "bmatrix" => MathNode::Matrix {
                left: "[".into(),
                right: "]".into(),
                rows,
            },
            "vmatrix" => MathNode::Matrix {
                left: "|".into(),
                right: "|".into(),
                rows,
            },
            _ => MathNode::Matrix {
                left: String::new(),
                right: String::new(),
                rows,
            },
        }
    }
}

fn map_blackboard_bold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'N' => 'ℕ',
            'Z' => 'ℤ',
            'R' => 'ℝ',
            'C' => 'ℂ',
            'Q' => 'ℚ',
            'F' => '𝔽',
            'P' => 'ℙ',
            'E' => '𝔼',
            'H' => 'ℍ',
            _ => c,
        })
        .collect()
}

fn map_mathcal(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'B' => 'ℬ',
            'E' => 'ℰ',
            'F' => 'ℱ',
            'H' => 'ℋ',
            'I' => 'ℐ',
            'L' => 'ℒ',
            'M' => 'ℳ',
            'R' => 'ℛ',
            'A'..='Z' => char::from_u32(0x1D49C + (c as u32 - 'A' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Big operators (`\sum`, `\int`, ...) that take limits and a body.
fn nary_operator(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "bigvee" => "⋁",
        "bigwedge" => "⋀",
        "bigoplus" => "⨁",
        "bigotimes" => "⨂",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        _ => return None,
    })
}

fn symbol_lookup(cmd: &str) -> Option<&'static str> {
    greek_symbol(cmd)
        .or_else(|| operator_symbol(cmd))
        .or_else(|| arrow_symbol(cmd))
        .or_else(|| misc_symbol(cmd))
        .or_else(|| function_name(cmd))
}

/// Greek letters.
fn greek_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        _ => return None,
    })
}

/// Relations, binary operators and set/logic symbols.
fn operator_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "times" => "×",
        "cdot" => "·",
        "pm" => "±",
        "mp" => "∓",
        "div" => "÷",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "circ" => "∘",
        "star" => "⋆",
        "dagger" => "†",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "neg" | "lnot" => "¬",
        "in" => "∈",
        "notin" => "∉",
        "emptyset" | "varnothing" => "∅",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "subsetneq" => "⊊",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "setminus" => "∖",
        "forall" => "∀",
        "exists" => "∃",
        "therefore" => "∴",
        "because" => "∵",
        _ => return None,
    })
}

/// Arrows and implications.
fn arrow_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "longrightarrow" => "⟶",
        "longleftarrow" => "⟵",
        "mapsto" => "↦",
        "Rightarrow" | "implies" => "⇒",
        "iff" | "Leftrightarrow" => "⇔",
        _ => return None,
    })
}

/// Calculus symbols, dots and delimiters.
fn misc_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "dots" | "ldots" => "…",
        "cdots" => "⋯",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "mid" => "∣",
        _ => return None,
    })
}

/// Upright function names such as `\log` and `\sin`.
fn function_name(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "log" => "log",
        "ln" => "ln",
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "min" => "min",
        "max" => "max",
        "arg" => "arg",
        "lim" => "lim",
        "exp" => "exp",
        _ => return None,
    })
}
