//! Interpreter for HOIC `.hoic` booster scripts.
//!
//! Supports the subset of the HOIC booster language used by the shipped
//! boosters: string arrays (`Dim x() as String`, `x.Append expr`),
//! assignments (`URL = ...`, `UsePost = true`, `PostBuffer = "..."`),
//! `Headers.Append ...`, concatenation with `+`, indexing with `x(expr)`,
//! `x.UBound`, `RndNumber(min, max)` and `CStr(x)`.
//! Unknown statements are skipped; a malformed booster must never crash a
//! flood thread.

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
}

impl Value {
    fn as_string(&self) -> String {
        match self {
            Value::Str(s) => s.clone(),
            Value::Int(i) => i.to_string(),
            Value::Bool(b) => {
                if *b {
                    "true".into()
                } else {
                    "false".into()
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
enum Expr {
    Lit(Value),
    Var(String),
    Index(String, Box<Expr>),
    Call(String, Vec<Expr>),
    Add(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Dim(String),
    Append(String, Expr),
    Assign(String, Expr),
}

#[derive(Clone, Debug, Default)]
pub struct Booster {
    pub name: String,
    stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct BoosterResult {
    pub url: String,
    pub use_post: bool,
    pub post_buffer: String,
    pub headers: Vec<String>,
}

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Parser { s: s.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_expr(&mut self) -> Option<Expr> {
        let mut left = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.peek() == Some(b'+') {
                self.pos += 1;
                let right = self.parse_term()?;
                left = Expr::Add(Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<Expr> {
        self.skip_ws();
        let c = self.peek()?;
        if c == b'"' {
            self.pos += 1;
            let mut out = String::new();
            while let Some(ch) = self.peek() {
                self.pos += 1;
                if ch == b'"' {
                    if self.peek() == Some(b'"') {
                        out.push('"');
                        self.pos += 1;
                    } else {
                        break;
                    }
                } else {
                    out.push(ch as char);
                }
            }
            return Some(Expr::Lit(Value::Str(out)));
        }
        if c == b'(' {
            self.pos += 1;
            let e = self.parse_expr()?;
            self.skip_ws();
            if self.peek() == Some(b')') {
                self.pos += 1;
            }
            return Some(e);
        }
        if c.is_ascii_digit() || (c == b'-' && self.s.get(self.pos + 1).map(|x| x.is_ascii_digit()).unwrap_or(false)) {
            let start = self.pos;
            if c == b'-' {
                self.pos += 1;
            }
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let text = std::str::from_utf8(&self.s[start..self.pos]).ok()?;
            let n: i64 = text.parse().ok()?;
            return Some(Expr::Lit(Value::Int(n)));
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'.' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let ident = std::str::from_utf8(&self.s[start..self.pos]).ok()?.to_string();
            self.skip_ws();
            if self.peek() == Some(b'(') {
                self.pos += 1;
                let mut args = Vec::new();
                loop {
                    self.skip_ws();
                    if self.peek() == Some(b')') {
                        self.pos += 1;
                        break;
                    }
                    let arg = self.parse_expr()?;
                    args.push(arg);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b')') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                if ident.eq_ignore_ascii_case("RndNumber")
                    || ident.eq_ignore_ascii_case("CStr")
                    || ident.eq_ignore_ascii_case("Int")
                    || ident.eq_ignore_ascii_case("Len")
                {
                    return Some(Expr::Call(ident, args));
                }
                if let Some(first) = args.into_iter().next() {
                    return Some(Expr::Index(ident, Box::new(first)));
                }
                return Some(Expr::Var(ident));
            }
            if ident.eq_ignore_ascii_case("true") {
                return Some(Expr::Lit(Value::Bool(true)));
            }
            if ident.eq_ignore_ascii_case("false") {
                return Some(Expr::Lit(Value::Bool(false)));
            }
            return Some(Expr::Var(ident));
        }
        None
    }
}

/// Strips a trailing `//` comment that is outside string literals.
fn strip_comment(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_str = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'"' {
            in_str = !in_str;
            out.push('"');
            i += 1;
            continue;
        }
        if !in_str && c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            break;
        }
        if !in_str && c == b'\'' {
            break;
        }
        out.push(c as char);
        i += 1;
    }
    out
}

fn parse_append_target(s: &str) -> Option<(String, String)> {
    // Matches `X.Append expr` or `X.Append(expr)`.
    let lower = s.to_ascii_lowercase();
    let idx = lower.find(".append")?;
    let target = s[..idx].trim().trim_matches('.').to_string();
    let mut rest = s[idx + 7..].trim();
    if let Some(stripped) = rest.strip_prefix('(') {
        if let Some(end) = stripped.rfind(')') {
            rest = &stripped[..end];
        } else {
            rest = stripped;
        }
    }
    if target.is_empty() {
        return None;
    }
    Some((target, rest.trim().to_string()))
}

fn parse_line(raw: &str) -> Option<Stmt> {
    let line = strip_comment(raw).trim().to_string();
    if line.is_empty() {
        return None;
    }
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("dim ") {
        // `Dim name() as String`
        let after = line[4..].trim();
        let name = after
            .split(|c: char| c == '(' || c.is_whitespace())
            .next()
            .unwrap_or("")
            .trim();
        if name.is_empty() {
            return None;
        }
        return Some(Stmt::Dim(name.to_string()));
    }
    if lower.contains(".append") {
        let (target, expr_src) = parse_append_target(&line)?;
        let mut p = Parser::new(&expr_src);
        let e = p.parse_expr()?;
        return Some(Stmt::Append(target, e));
    }
    // Assignment: name = expr (single '=' not part of '==')
    let eq = line.find('=')?;
    let name = line[..eq].trim().to_string();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        return None;
    }
    let rhs = line[eq + 1..].trim();
    let mut p = Parser::new(rhs);
    let e = p.parse_expr()?;
    Some(Stmt::Assign(name, e))
}

impl Booster {
    pub fn parse(name: &str, source: &str) -> Booster {
        let mut stmts = Vec::new();
        for line in source.lines() {
            if let Some(st) = parse_line(line) {
                stmts.push(st);
            }
        }
        Booster { name: name.to_string(), stmts }
    }

    /// Runs the booster for one request against `url` at `power` (0..2).
    pub fn evaluate(&self, url: &str, power: i32, total_bytes: u64) -> BoosterResult {
        let mut arrays: HashMap<String, Vec<String>> = HashMap::new();
        let mut scalars: HashMap<String, String> = HashMap::new();
        scalars.insert("URL".into(), url.to_string());
        scalars.insert("powerFactor".into(), power.to_string());
        scalars.insert("totalbytessent".into(), total_bytes.to_string());
        scalars.insert("lbIndex".into(), "0".into());
        scalars.insert("UsePost".into(), "false".into());
        scalars.insert("PostBuffer".into(), String::new());

        for stmt in &self.stmts {
            match stmt {
                Stmt::Dim(name) => {
                    arrays.entry(normalize(name)).or_default();
                }
                Stmt::Append(name, expr) => {
                    let v = eval(expr, &arrays, &scalars);
                    arrays.entry(normalize(name)).or_default().push(v.as_string());
                }
                Stmt::Assign(name, expr) => {
                    let v = eval(expr, &arrays, &scalars);
                    let key = canonical_scalar(name);
                    scalars.insert(key, v.as_string());
                }
            }
        }

        let use_post = scalars
            .get("UsePost")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let post_buffer = scalars.get("PostBuffer").cloned().unwrap_or_default();
        let final_url = scalars
            .get("URL")
            .cloned()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| url.to_string());
        let mut headers = Vec::new();
        if let Some(list) = arrays.get("headers") {
            for h in list {
                let h = h.trim();
                if !h.is_empty() {
                    headers.push(h.to_string());
                }
            }
        }
        BoosterResult {
            url: final_url,
            use_post,
            post_buffer,
            headers,
        }
    }
}

fn normalize(name: &str) -> String {
    let n = name.trim();
    if n.eq_ignore_ascii_case("Headers") {
        "headers".into()
    } else {
        n.to_ascii_lowercase()
    }
}

fn canonical_scalar(name: &str) -> String {
    let n = name.trim();
    let lower = n.to_ascii_lowercase();
    match lower.as_str() {
        "url" => "URL".into(),
        "usepost" => "UsePost".into(),
        "postbuffer" => "PostBuffer".into(),
        "powerfactor" => "powerFactor".into(),
        "totalbytessent" => "totalbytessent".into(),
        "lbindex" => "lbIndex".into(),
        _ => n.to_string(),
    }
}

fn eval(expr: &Expr, arrays: &HashMap<String, Vec<String>>, scalars: &HashMap<String, String>) -> Value {
    match expr {
        Expr::Lit(v) => v.clone(),
        Expr::Var(name) => {
            let lower = name.to_ascii_lowercase();
            if let Some(base) = lower.strip_suffix(".ubound") {
                let len = arrays.get(&normalize(base)).map(|a| a.len()).unwrap_or(0);
                return Value::Int(len as i64 - 1);
            }
            if let Some(base) = lower.strip_suffix(".length") {
                let len = arrays.get(&normalize(base)).map(|a| a.len()).unwrap_or(0);
                return Value::Int(len as i64);
            }
            if let Some(v) = scalars.get(&canonical_scalar(name)) {
                return Value::Str(v.clone());
            }
            if let Some(a) = arrays.get(&normalize(name)) {
                return Value::Str(a.first().cloned().unwrap_or_default());
            }
            Value::Str(name.clone())
        }
        Expr::Index(name, idx) => {
            let i = to_int(&eval(idx, arrays, scalars)).max(0) as usize;
            let list = arrays.get(&normalize(name));
            let v = list
                .and_then(|a| {
                    if a.is_empty() {
                        None
                    } else {
                        a.get(i % a.len()).cloned()
                    }
                })
                .unwrap_or_default();
            Value::Str(v)
        }
        Expr::Call(name, args) => {
            let lname = name.to_ascii_lowercase();
            match lname.as_str() {
                "rndnumber" => {
                    if args.len() >= 2 {
                        let lo = to_int(&eval(&args[0], arrays, scalars));
                        let hi = to_int(&eval(&args[1], arrays, scalars));
                        if hi < lo {
                            return Value::Int(lo);
                        }
                        let span = (hi - lo + 1) as u64;
                        let r = crate::functions::random_u64() % span;
                        Value::Int(lo + r as i64)
                    } else {
                        Value::Int(0)
                    }
                }
                "cstr" => {
                    let v = args
                        .first()
                        .map(|a| eval(a, arrays, scalars))
                        .unwrap_or(Value::Str(String::new()));
                    Value::Str(v.as_string())
                }
                "int" => {
                    let v = args
                        .first()
                        .map(|a| eval(a, arrays, scalars))
                        .unwrap_or(Value::Int(0));
                    Value::Int(to_int(&v))
                }
                "len" => {
                    let v = args
                        .first()
                        .map(|a| eval(a, arrays, scalars))
                        .unwrap_or(Value::Str(String::new()));
                    Value::Int(v.as_string().len() as i64)
                }
                _ => Value::Str(String::new()),
            }
        }
        Expr::Add(a, b) => {
            let av = eval(a, arrays, scalars);
            let bv = eval(b, arrays, scalars);
            match (&av, &bv) {
                (Value::Int(x), Value::Int(y)) => Value::Int(x + y),
                _ => Value::Str(format!("{}{}", av.as_string(), bv.as_string())),
            }
        }
    }
}

fn to_int(v: &Value) -> i64 {
    match v {
        Value::Int(i) => *i,
        Value::Str(s) => s.trim().parse::<i64>().unwrap_or(0),
        Value::Bool(b) => {
            if *b {
                1
            } else {
                0
            }
        }
    }
}
