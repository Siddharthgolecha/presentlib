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
    },
    Delim {
        left: String,
        right: String,
        inner: Box<MathNode>,
    },
    Cases(Vec<(MathNode, Option<MathNode>)>),
    Matrix {
        left: String,
        right: String,
        rows: Vec<Vec<MathNode>>,
    },
}

/// Parse a LaTeX math string into a `MathNode` AST.
pub fn parse_latex(input: &str) -> MathNode {
    let mut p = Parser::new(input);
    let nodes = p.parse_sequence(&[]);
    flatten_row(nodes)
}

fn flatten_row(mut nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 1 {
        nodes.pop().unwrap()
    } else {
        MathNode::Row(nodes)
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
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
                // Consume unexpected char safely to guarantee forward progress
                self.bump();
            }
        }
        out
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

        // Attach sub/sup directly onto Nary operators (\sum, \prod, \int)
        if let MathNode::Nary { op, .. } = base {
            return Some(MathNode::Nary {
                op,
                sub: sub.map(Box::new),
                sup: sup.map(Box::new),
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
            '+' | '=' | '<' | '>' | ',' | ':' | ';' | '!' | '/' | '(' | ')' | '[' | ']' | '|' => {
                self.bump();
                Some(MathNode::Operator(ch.to_string()))
            }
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
            if self.peek().is_some_and(|c| !c.is_ascii_alphabetic()) {
                return self.bump().unwrap().to_string();
            }
            let cmd = self.read_command_name();
            return symbol_lookup(&cmd).unwrap_or(&cmd).to_string();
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

    fn parse_command(&mut self) -> MathNode {
        self.bump(); // '\'
        if let Some(c) = self.peek()
            && !c.is_ascii_alphabetic()
        {
            self.bump();
            return match c {
                '{' | '}' | '|' => MathNode::Operator(c.to_string()),
                ',' | ';' | ':' | ' ' => MathNode::Text(" ".to_string()),
                _ => MathNode::Operator(c.to_string()),
            };
        }

        let cmd = self.read_command_name();
        match cmd.as_str() {
            "frac" | "dfrac" | "tfrac" => {
                let num = self.parse_atom().unwrap_or_else(|| MathNode::Text(String::new()));
                let den = self.parse_atom().unwrap_or_else(|| MathNode::Text(String::new()));
                MathNode::Frac(Box::new(num), Box::new(den))
            }
            "sqrt" => {
                // Skip optional [n] root index if present
                self.skip_ws();
                if self.peek() == Some('[') {
                    while let Some(c) = self.bump() {
                        if c == ']' {
                            break;
                        }
                    }
                }
                let inner = self.parse_atom().unwrap_or_else(|| MathNode::Text(String::new()));
                MathNode::Sqrt(Box::new(inner))
            }
            "text" | "textrm" | "mathrm" | "operatorname" => {
                MathNode::Text(self.read_braced_raw())
            }
            "mathbf" | "boldsymbol" | "bm" => {
                let inner = self.parse_atom().unwrap_or_else(|| MathNode::Text(String::new()));
                MathNode::Bold(Box::new(inner))
            }
            "quad" => MathNode::Text("  ".to_string()),
            "qquad" => MathNode::Text("    ".to_string()),
            "sum" => MathNode::Nary {
                op: "∑".to_string(),
                sub: None,
                sup: None,
            },
            "prod" => MathNode::Nary {
                op: "∏".to_string(),
                sub: None,
                sup: None,
            },
            "int" => MathNode::Nary {
                op: "∫".to_string(),
                sub: None,
                sup: None,
            },
            "left" => {
                let left = self.read_delim_token();
                let inner = self.parse_sequence(&["\\right"]);
                let right = if self.starts_with("\\right") {
                    for _ in 0..6 {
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
            "begin" => {
                let env = self.read_braced_raw();
                self.parse_environment(&env)
            }
            other => {
                if let Some(sym) = symbol_lookup(other) {
                    MathNode::Operator(sym.to_string())
                } else {
                    MathNode::Text(other.to_string())
                }
            }
        }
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
                        let cond = if !r.is_empty() { Some(r.remove(0)) } else { None };
                        (first, cond)
                    })
                    .collect();
                MathNode::Cases(pairs)
            }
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

fn symbol_lookup(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Greek lowercase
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
        // Greek uppercase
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
        // Relations & operators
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
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "neg" | "lnot" => "¬",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "cup" => "∪",
        "cap" => "∩",
        "forall" => "∀",
        "exists" => "∃",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "iff" | "Leftrightarrow" => "⇔",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "dots" | "ldots" => "…",
        "cdots" => "⋯",
        "langle" => "⟨",
        "rangle" => "⟩",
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

