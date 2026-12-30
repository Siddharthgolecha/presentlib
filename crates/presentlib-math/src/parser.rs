//! Pure-Rust LaTeX math parser into a typed `MathNode` AST.

use crate::spacing::{MEDIUM, QUAD, THICK, THIN, space_em};

#[derive(Debug, Clone, PartialEq)]
pub enum MathNode {
    Row(Vec<MathNode>),
    Ident(String),
    Number(String),
    Operator(String),
    OperatorName(String),
    Space(String),
    Text(String),
    Bold(Box<MathNode>),
    Upright(Box<MathNode>),
    Phantom(Box<MathNode>),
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

/// Parse a LaTeX math string into a `MathNode` AST.
pub fn parse_latex(input: &str) -> MathNode {
    parse_latex_with_diagnostics(input).0
}

/// Parse a LaTeX math string and also return any unrecognized `\command` names.
pub fn parse_latex_with_diagnostics(input: &str) -> (MathNode, Vec<String>) {
    match parse_latex_checked(input) {
        Ok(parsed) => parsed,
        Err(error) => (MathNode::Text(error.clone()), vec![error]),
    }
}

/// Parse math with a recoverable error when recursive grammar limits are exceeded.
/// The older infallible API returns an explicit placeholder in that case.
pub fn parse_latex_checked(input: &str) -> Result<(MathNode, Vec<String>), String> {
    let mut p = Parser::new(input);
    let nodes = p.parse_sequence(&[]);
    if p.depth_exceeded {
        return Err(format!("LaTeX recursion exceeds limit of {}", p.max_depth));
    }
    Ok((flatten_row(nodes), p.unknown_commands))
}

const MAX_MATH_DEPTH: usize = 64;

fn flatten_row(mut nodes: Vec<MathNode>) -> MathNode {
    match nodes.pop() {
        Some(only) if nodes.is_empty() => only,
        Some(last) => {
            nodes.push(last);
            for i in 1..nodes.len() - 1 {
                if matches!(&nodes[i - 1], MathNode::Operator(s) if s == "|")
                    && matches!(&nodes[i + 1], MathNode::Operator(s) | MathNode::Ident(s) if s == "⟩")
                    && let MathNode::Operator(sign) = &nodes[i]
                    && matches!(sign.as_str(), "+" | "−")
                {
                    nodes[i] = MathNode::Upright(Box::new(MathNode::Ident(sign.clone())));
                }
            }
            MathNode::Row(nodes)
        }
        None => MathNode::Row(nodes),
    }
}

/// Separates the cells of an environment row.
const CELL_SEPARATOR: &str = "&";
/// Separates the rows of an environment.
const ROW_SEPARATOR: &str = "\\\\";

/// Characters that end the operand of an n-ary operator.
const NARY_STOP_CHARS: &[char] = &[
    '=', '<', '>', '+', '-', '−', ',', ';', ')', ']', '}', '&', '∧', '∨', '≤', '≥', '≠', '∈', '∉',
    '→', '←', '↔', '↦', '⇒', '⇔', '⟶', '⟵',
];
/// Commands that end the operand of an n-ary operator (relations, connectives, group ends).
const NARY_STOP_COMMANDS: &[&str] = &[
    ROW_SEPARATOR,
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
];

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    unknown_commands: Vec<String>,
    depth: usize,
    depth_exceeded: bool,
    max_depth: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            unknown_commands: Vec::new(),
            depth: 0,
            depth_exceeded: false,
            max_depth: presentlib_ir::security::limits()
                .math_depth
                .min(MAX_MATH_DEPTH),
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

    /// Consume and return the longest prefix whose characters satisfy `pred`.
    fn take_while(&mut self, pred: impl Fn(char) -> bool) -> &'a str {
        let start = self.pos;
        while let Some(c) = self.peek()
            && pred(c)
        {
            self.bump();
        }
        &self.src[start..self.pos]
    }

    fn skip_ws(&mut self) {
        self.take_while(|c| c.is_whitespace() && space_em(c).is_none());
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    /// Advance past `s`, which the caller has already matched with [`Self::starts_with`].
    fn consume(&mut self, s: &str) {
        self.pos += s.len();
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

    /// Whether the operand of an n-ary operator (`\sum`, `\int`, ...) ends at the current position.
    fn starts_nary_stop(&self) -> bool {
        let r = self.rest().trim_start();
        let Some(first) = r.chars().next() else {
            return true;
        };
        if NARY_STOP_CHARS.contains(&first) {
            return true;
        }
        NARY_STOP_COMMANDS.iter().any(|cmd| {
            r.strip_prefix(cmd).is_some_and(|after| {
                *cmd == ROW_SEPARATOR || !after.starts_with(|c: char| c.is_ascii_alphabetic())
            })
        })
    }

    // Guard both recursive entry points: bare command arguments recurse via
    // parse_atom, while n-ary operator bodies recurse via parse_scripted_atom.
    fn enter(&mut self) -> bool {
        if self.depth >= self.max_depth {
            self.depth_exceeded = true;
            self.pos = self.src.len();
            return false;
        }
        self.depth += 1;
        true
    }

    fn parse_scripted_atom(&mut self) -> Option<MathNode> {
        if !self.enter() {
            return None;
        }
        let node = self.parse_scripted_atom_inner();
        self.depth -= 1;
        node
    }

    fn parse_scripted_atom_inner(&mut self) -> Option<MathNode> {
        let base = self.parse_atom()?;
        let (sub, sup) = self.parse_scripts();

        // Attach sub/sup and trailing operand term onto Nary operators (\sum, \prod, \int, \bigvee, \bigwedge)
        if let MathNode::Nary { op, .. } = base {
            let body = self.parse_nary_body();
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

    /// Parse any `_sub` / `^sup` pair that follows an atom, in either order.
    fn parse_scripts(&mut self) -> (Option<MathNode>, Option<MathNode>) {
        let mut sub: Option<MathNode> = None;
        let mut sup: Option<MathNode> = None;
        loop {
            self.skip_ws();
            if self.peek() == Some('_') && sub.is_none() {
                self.bump();
                self.skip_ws();
                sub = Some(self.parse_required_atom());
            } else if matches!(self.peek(), Some('\'' | '′')) && sup.is_none() {
                let primes = self.take_while(|c| matches!(c, '\'' | '′'));
                sup = Some(MathNode::Operator("′".repeat(primes.chars().count())));
            } else if self.peek() == Some('^') && sup.is_none() {
                self.bump();
                self.skip_ws();
                sup = Some(self.parse_required_atom());
            } else {
                break;
            }
        }
        (sub, sup)
    }

    /// Parse the operand term trailing an n-ary operator, up to the next stop token.
    fn parse_nary_body(&mut self) -> Option<Box<MathNode>> {
        let mut items = Vec::new();
        while !self.starts_nary_stop() {
            let Some(next) = self.parse_scripted_atom() else {
                break;
            };
            items.push(next);
        }
        (!items.is_empty()).then(|| Box::new(flatten_row(items)))
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        if !self.enter() {
            return None;
        }
        let node = self.parse_atom_inner();
        self.depth -= 1;
        node
    }

    fn parse_atom_inner(&mut self) -> Option<MathNode> {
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
            c if space_em(c).is_some() => {
                self.bump();
                Some(MathNode::Space(c.to_string()))
            }
            c if c.is_ascii_digit() => Some(self.parse_number()),
            c if c.is_ascii_alphabetic() => {
                let letters = self.take_while(|a| a.is_ascii_alphabetic());
                Some(MathNode::Ident(letters.to_string()))
            }
            '-' => {
                self.bump();
                Some(MathNode::Operator("−".to_string()))
            }
            c if c.is_alphabetic()
                && !matches!(c, 'ℂ' | 'ℍ' | 'ℕ' | 'ℙ' | 'ℚ' | 'ℝ' | 'ℤ')
                && !matches!(c, '\u{1d400}'..='\u{1d7ff}') =>
            {
                self.bump();
                Some(MathNode::Ident(c.to_string()))
            }
            // Everything else, including `+ = < > , : ; ! / ( ) [ ] |`, is a literal operator.
            _ => {
                self.bump();
                Some(MathNode::Operator(ch.to_string()))
            }
        }
    }

    fn parse_number(&mut self) -> MathNode {
        let start = self.pos;
        let mut digits = self.take_while(|d| d.is_ascii_digit() || d == '.');
        while digits.ends_with(|ch: char| ch.is_ascii_digit())
            && let Some(tail) = self.rest().strip_prefix(',')
            && tail
                .as_bytes()
                .get(..3)
                .is_some_and(|group| group.iter().all(u8::is_ascii_digit))
            && !tail.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
        {
            self.bump();
            digits = self.take_while(|d| d.is_ascii_digit() || d == '.');
        }
        MathNode::Number(self.src[start..self.pos].to_owned())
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
            self.note_unknown_command(&cmd);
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
        self.take_while(|c| c.is_ascii_alphabetic()).to_string()
    }

    /// Skip a `[...]` argument. The optional root index of `\sqrt` is not rendered.
    fn skip_optional_bracket_arg(&mut self) {
        self.skip_ws();
        if self.peek() == Some('[') {
            while let Some(c) = self.bump() {
                if c == ']' {
                    break;
                }
            }
        }
    }

    /// Parse one required argument, or an empty text node when the input ends.
    fn parse_required_atom(&mut self) -> MathNode {
        self.skip_ws();
        if let Some(token) = self.peek() {
            if token.is_ascii_digit() {
                self.bump();
                return MathNode::Number(token.to_string());
            }
            if token.is_ascii_alphabetic() {
                self.bump();
                return MathNode::Ident(token.to_string());
            }
        }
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
                '!' => MathNode::Space(String::new()),
                ',' => MathNode::Space(THIN.to_string()),
                ':' | '>' | ' ' => MathNode::Space(MEDIUM.to_string()),
                ';' => MathNode::Space(THICK.to_string()),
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
                self.skip_optional_bracket_arg();
                MathNode::Sqrt(Box::new(self.parse_required_atom()))
            }
            "text" | "textrm" | "mathsf" | "mathtt" => MathNode::Text(self.read_braced_raw()),
            "operatorname" => MathNode::OperatorName(self.read_braced_raw()),
            "mathrm" => MathNode::Upright(Box::new(self.parse_required_atom())),
            "mathbb" => MathNode::Upright(Box::new(MathNode::Ident(map_blackboard_bold(
                &self.read_braced_raw(),
            )))),
            "mathcal" => MathNode::Upright(Box::new(MathNode::Ident(map_mathcal(
                &self.read_braced_raw(),
            )))),
            "mathbf" | "boldsymbol" | "bm" => MathNode::Bold(Box::new(self.parse_required_atom())),
            "underbrace" => self.parse_group_chr('⏟', true, '_'),
            "overbrace" => self.parse_group_chr('⏞', false, '^'),
            "bar" | "overline" => MathNode::GroupChr {
                chr: '¯',
                pos_bottom: false,
                expr: Box::new(self.parse_required_atom()),
                label: None,
            },
            "overset" | "underset" => {
                let label = self.parse_required_atom();
                MathNode::GroupChr {
                    chr: '\0',
                    pos_bottom: cmd == "underset",
                    expr: Box::new(self.parse_required_atom()),
                    label: Some(Box::new(label)),
                }
            }
            "xrightarrow" => {
                self.skip_ws();
                let lower = if self.peek() == Some('[') {
                    self.bump();
                    let nodes = self.parse_sequence(&["]"]);
                    if self.peek() == Some(']') {
                        self.bump();
                    }
                    Some(Box::new(flatten_row(nodes)))
                } else {
                    None
                };
                let mut arrow = MathNode::Operator("⟶".into());
                if let Some(label) = lower {
                    arrow = MathNode::GroupChr {
                        chr: '\0',
                        pos_bottom: true,
                        expr: Box::new(arrow),
                        label: Some(label),
                    };
                }
                MathNode::GroupChr {
                    chr: '\0',
                    pos_bottom: false,
                    expr: Box::new(arrow),
                    label: Some(Box::new(self.parse_required_atom())),
                }
            }
            "quad" => MathNode::Space(QUAD.to_string()),
            "qquad" => MathNode::Space(QUAD.to_string().repeat(2)),
            "left" => self.parse_delimited(),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" => {
                MathNode::Operator(self.read_delim_token())
            }
            "phantom" => MathNode::Phantom(Box::new(self.parse_required_atom())),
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
            self.consume(RIGHT);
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
        if let Some(name) = function_name(name) {
            return MathNode::OperatorName(name.to_owned());
        }
        if let Some(sym) = greek_symbol(name) {
            return MathNode::Ident(sym.to_owned());
        }
        if let Some(sym) = symbol_lookup(name) {
            return MathNode::Operator(sym.to_string());
        }
        if !name.is_empty() {
            self.note_unknown_command(name);
        }
        MathNode::Text(name.to_string())
    }

    /// Record `name` once so it can be reported as an unrecognized command.
    fn note_unknown_command(&mut self, name: &str) {
        if !self.unknown_commands.iter().any(|c| c == name) {
            self.unknown_commands.push(name.to_string());
        }
    }

    fn parse_environment(&mut self, env: &str) -> MathNode {
        let rows = self.read_environment_rows(&format!("\\end{{{env}}}"));
        build_environment(env, rows)
    }

    /// Read `&`-separated cells and `\\`-separated rows up to (and including) `end_marker`.
    fn read_environment_rows(&mut self, end_marker: &str) -> Vec<Vec<MathNode>> {
        let mut rows: Vec<Vec<MathNode>> = Vec::new();
        let mut current_row: Vec<MathNode> = Vec::new();

        loop {
            let cell_nodes = self.parse_sequence(&[CELL_SEPARATOR, ROW_SEPARATOR, end_marker]);
            current_row.push(flatten_row(cell_nodes));

            self.skip_ws();
            if self.starts_with(end_marker) {
                self.consume(end_marker);
                rows.push(current_row);
                break;
            } else if self.starts_with(CELL_SEPARATOR) {
                self.consume(CELL_SEPARATOR);
            } else if self.starts_with(ROW_SEPARATOR) {
                self.consume(ROW_SEPARATOR);
                rows.push(std::mem::take(&mut current_row));
            } else {
                rows.push(current_row);
                break;
            }
        }
        rows
    }
}

/// Turn the parsed cell grid of `\begin{env}` into the matching node.
fn build_environment(env: &str, rows: Vec<Vec<MathNode>>) -> MathNode {
    match env {
        "cases" => MathNode::Cases(
            rows.into_iter()
                .filter_map(|row| {
                    let mut cells = row.into_iter();
                    let first = cells.next()?;
                    Some((first, cells.next()))
                })
                .collect(),
        ),
        "aligned" | "align" | "align*" => MathNode::Aligned(rows),
        _ => {
            let (left, right) = matrix_delimiters(env);
            MathNode::Matrix {
                left: left.into(),
                right: right.into(),
                rows,
            }
        }
    }
}

/// Opening and closing delimiters of a matrix environment (empty for plain `matrix`).
fn matrix_delimiters(env: &str) -> (&'static str, &'static str) {
    match env {
        "pmatrix" => ("(", ")"),
        "bmatrix" => ("[", "]"),
        "vmatrix" => ("|", "|"),
        _ => ("", ""),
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
        "lvert" | "rvert" | "vert" => "|",
        "prime" => "′",
        _ => return None,
    })
}

/// Upright function names such as `\log` and `\sin`.
fn function_name(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "arcsin" => "arcsin",
        "arccos" => "arccos",
        "arctan" => "arctan",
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

#[cfg(test)]
mod depth_tests {
    use super::*;

    #[test]
    fn nested_groups_and_bare_commands_fail_cleanly() {
        for input in [
            format!("{}x{}", "{".repeat(256), "}".repeat(256)),
            format!("{}x", r"\sqrt ".repeat(256)),
            format!("{}x", r"\sum ".repeat(256)),
            format!("{}x{}", r"\left(".repeat(256), r"\right)".repeat(256)),
        ] {
            assert!(parse_latex_checked(&input).is_err());
        }
    }

    #[test]
    fn ordinary_math_still_parses() {
        assert!(parse_latex_checked(r"\frac{1}{\sqrt{x^2+1}}").is_ok());
    }
}
