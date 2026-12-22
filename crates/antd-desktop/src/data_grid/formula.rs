//! AG Grid Enterprise Formula & Calculated Columns subset: a safe Excel-like expression
//! parser/evaluator (no `eval`) with `[columnId]` same-row references, arithmetic, comparisons,
//! string concatenation, and common functions, plus synthetic computed columns that participate
//! in copy/export/filter/sort/status aggregation.

use std::cmp::Ordering;

use super::expr_lexer::{ExprToken, tokenize};

/// Formula evaluation result / cell value.
#[derive(Clone, Debug, PartialEq)]
pub enum GridFormulaValue {
    Number(f64),
    Text(String),
    Bool(bool),
    Blank,
}

impl GridFormulaValue {
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Self::Text(s) => s.trim().parse::<f64>().ok(),
            Self::Blank => Some(0.0),
        }
    }

    pub fn as_text(&self) -> String {
        match self {
            Self::Number(n) => display_number(*n, None),
            Self::Text(s) => s.clone(),
            Self::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_owned(),
            Self::Blank => String::new(),
        }
    }

    pub fn is_blank(&self) -> bool {
        match self {
            Self::Blank => true,
            Self::Text(s) => s.trim().is_empty(),
            _ => false,
        }
    }

    /// Formats a value for display, optionally rounding numbers to `decimals` places.
    pub fn display(&self, decimals: Option<usize>) -> String {
        match self {
            Self::Number(n) => display_number(*n, decimals),
            Self::Text(s) => s.clone(),
            Self::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_owned(),
            Self::Blank => String::new(),
        }
    }
}

fn display_number(n: f64, decimals: Option<usize>) -> String {
    if !n.is_finite() {
        return "#NUM!".into();
    }
    if let Some(d) = decimals {
        return format!("{n:.d$}");
    }
    if (n - n.round()).abs() < 1e-9 && n.abs() < 1e15 {
        return format!("{}", n.round() as i64);
    }
    let s = format!("{n:.6}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnaryOp {
    Neg,
    Pos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Col(String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

struct Parser {
    toks: Vec<ExprToken>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&ExprToken> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<ExprToken> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn eat_op(&mut self, ops: &[&str]) -> Option<String> {
        if let Some(ExprToken::Op(op)) = self.peek()
            && ops.contains(&op.as_str())
        {
            let op = op.clone();
            self.pos += 1;
            return Some(op);
        }
        None
    }

    fn parse(&mut self) -> Result<Expr, String> {
        if self.toks.is_empty() {
            return Err("empty formula".into());
        }
        let expr = self.parse_comparison()?;
        if let Some(tok) = self.peek() {
            return Err(format!("unexpected token {tok:?}"));
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_concat()?;
        while let Some(op) = self.eat_op(&["=", "==", "!=", "<>", "<", "<=", ">", ">="]) {
            let rhs = self.parse_concat()?;
            let bin = match op.as_str() {
                "=" | "==" => BinOp::Eq,
                "!=" | "<>" => BinOp::Ne,
                "<" => BinOp::Lt,
                "<=" => BinOp::Le,
                ">" => BinOp::Gt,
                _ => BinOp::Ge,
            };
            lhs = Expr::Binary(bin, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_concat(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_additive()?;
        while self.eat_op(&["&"]).is_some() {
            let rhs = self.parse_additive()?;
            lhs = Expr::Binary(BinOp::Concat, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_multiplicative()?;
        while let Some(op) = self.eat_op(&["+", "-"]) {
            let rhs = self.parse_multiplicative()?;
            let bin = if op == "+" { BinOp::Add } else { BinOp::Sub };
            lhs = Expr::Binary(bin, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_power()?;
        while let Some(op) = self.eat_op(&["*", "/", "%"]) {
            let rhs = self.parse_power()?;
            let bin = match op.as_str() {
                "*" => BinOp::Mul,
                "/" => BinOp::Div,
                _ => BinOp::Mod,
            };
            lhs = Expr::Binary(bin, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_power(&mut self) -> Result<Expr, String> {
        let lhs = self.parse_unary()?;
        if self.eat_op(&["^"]).is_some() {
            let rhs = self.parse_power()?;
            return Ok(Expr::Binary(BinOp::Pow, Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat_op(&["-"]).is_some() {
            return Ok(Expr::Unary(UnaryOp::Neg, Box::new(self.parse_unary()?)));
        }
        if self.eat_op(&["+"]).is_some() {
            return Ok(Expr::Unary(UnaryOp::Pos, Box::new(self.parse_unary()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(ExprToken::Num(v)) => Ok(Expr::Num(v)),
            Some(ExprToken::Str(s)) => Ok(Expr::Str(s)),
            Some(ExprToken::Column(c)) => Ok(Expr::Col(c)),
            Some(ExprToken::LParen) => {
                let inner = self.parse_comparison()?;
                match self.next() {
                    Some(ExprToken::RParen) => Ok(inner),
                    _ => Err("expected ')'".into()),
                }
            }
            Some(ExprToken::Ident(name)) => {
                if matches!(self.peek(), Some(ExprToken::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(ExprToken::RParen)) {
                        loop {
                            args.push(self.parse_comparison()?);
                            match self.peek() {
                                Some(ExprToken::Comma) => {
                                    self.pos += 1;
                                }
                                _ => break,
                            }
                        }
                    }
                    match self.next() {
                        Some(ExprToken::RParen) => {}
                        _ => return Err(format!("expected ')' after {name} arguments")),
                    }
                    return Ok(Expr::Call(name, args));
                }
                if name.eq_ignore_ascii_case("TRUE") {
                    Ok(Expr::Bool(true))
                } else if name.eq_ignore_ascii_case("FALSE") {
                    Ok(Expr::Bool(false))
                } else if name.eq_ignore_ascii_case("NULL") {
                    Ok(Expr::Str(String::new()))
                } else {
                    // Bare identifiers are accepted as same-row column references.
                    Ok(Expr::Col(name))
                }
            }
            Some(tok) => Err(format!("expected value, found {tok:?}")),
            None => Err("unexpected end of formula".into()),
        }
    }
}

/// Parsed formula AST ready for repeated evaluation.
#[derive(Clone, Debug)]
pub struct GridFormula {
    source: String,
    expr: Expr,
}

impl GridFormula {
    /// Parses a formula (leading `=` optional).
    pub fn parse(source: &str) -> Result<Self, String> {
        let body = source.trim().strip_prefix('=').unwrap_or(source.trim()).trim();
        if body.is_empty() {
            return Err("empty formula".into());
        }
        let toks = tokenize(body, false)?;
        let expr = Parser { toks, pos: 0 }.parse()?;
        Ok(Self { source: body.to_owned(), expr })
    }

    /// Original formula body (without leading `=`).
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Evaluates the formula; `resolve` maps a column id to its same-row value.
    pub fn evaluate(
        &self,
        resolve: &dyn Fn(&str) -> Option<GridFormulaValue>,
    ) -> Result<GridFormulaValue, String> {
        eval_expr(&self.expr, resolve)
    }
}

/// Validates formula syntax (`Ok(())` when valid).
pub fn validate_formula(expression: &str) -> Result<(), String> {
    GridFormula::parse(expression).map(|_| ())
}

/// One-shot formula evaluation helper.
pub fn evaluate_formula(
    expression: &str,
    resolve: &dyn Fn(&str) -> Option<GridFormulaValue>,
) -> Result<GridFormulaValue, String> {
    GridFormula::parse(expression)?.evaluate(resolve)
}

fn eval_expr(
    expr: &Expr,
    resolve: &dyn Fn(&str) -> Option<GridFormulaValue>,
) -> Result<GridFormulaValue, String> {
    match expr {
        Expr::Num(v) => Ok(GridFormulaValue::Number(*v)),
        Expr::Str(s) => Ok(GridFormulaValue::Text(s.clone())),
        Expr::Bool(b) => Ok(GridFormulaValue::Bool(*b)),
        Expr::Col(name) => {
            resolve(name).ok_or_else(|| format!("unknown column [{name}]"))
        }
        Expr::Unary(UnaryOp::Neg, inner) => {
            let v = eval_expr(inner, resolve)?;
            Ok(GridFormulaValue::Number(-to_number(&v)?))
        }
        Expr::Unary(UnaryOp::Pos, inner) => {
            let v = eval_expr(inner, resolve)?;
            Ok(GridFormulaValue::Number(to_number(&v)?))
        }
        Expr::Binary(op, lhs, rhs) => {
            let l = eval_expr(lhs, resolve)?;
            let r = eval_expr(rhs, resolve)?;
            eval_binary(*op, &l, &r)
        }
        Expr::Call(name, args) => eval_call(name, args, resolve),
    }
}

fn to_number(v: &GridFormulaValue) -> Result<f64, String> {
    v.as_number().ok_or_else(|| format!("#VALUE! expected number, got {}", v.as_text()))
}

fn truthy(v: &GridFormulaValue) -> bool {
    match v {
        GridFormulaValue::Bool(b) => *b,
        GridFormulaValue::Number(n) => *n != 0.0 && !n.is_nan(),
        GridFormulaValue::Text(s) => !s.trim().is_empty(),
        GridFormulaValue::Blank => false,
    }
}

fn values_equal(l: &GridFormulaValue, r: &GridFormulaValue) -> bool {
    if l.is_blank() && r.is_blank() {
        return true;
    }
    match (l, r) {
        (GridFormulaValue::Number(a), GridFormulaValue::Number(b)) => (a - b).abs() < 1e-9,
        (GridFormulaValue::Text(a), GridFormulaValue::Text(b)) => a.eq_ignore_ascii_case(b),
        (GridFormulaValue::Bool(a), GridFormulaValue::Bool(b)) => a == b,
        _ => {
            if let (Some(a), Some(b)) = (l.as_number(), r.as_number()) {
                (a - b).abs() < 1e-9
            } else {
                l.as_text().eq_ignore_ascii_case(&r.as_text())
            }
        }
    }
}

fn eval_binary(
    op: BinOp,
    l: &GridFormulaValue,
    r: &GridFormulaValue,
) -> Result<GridFormulaValue, String> {
    match op {
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow => {
            let (a, b) = (to_number(l)?, to_number(r)?);
            let v = match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if b == 0.0 {
                        return Err("#DIV/0!".into());
                    }
                    a / b
                }
                BinOp::Mod => {
                    if b == 0.0 {
                        return Err("#DIV/0!".into());
                    }
                    a % b
                }
                _ => a.powf(b),
            };
            if v.is_finite() {
                Ok(GridFormulaValue::Number(v))
            } else {
                Err("#NUM!".into())
            }
        }
        BinOp::Concat => Ok(GridFormulaValue::Text(format!("{}{}", l.as_text(), r.as_text()))),
        BinOp::Eq => Ok(GridFormulaValue::Bool(values_equal(l, r))),
        BinOp::Ne => Ok(GridFormulaValue::Bool(!values_equal(l, r))),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ord = match (l, r) {
                (GridFormulaValue::Number(a), GridFormulaValue::Number(b)) => a.total_cmp(b),
                (GridFormulaValue::Text(a), GridFormulaValue::Text(b)) => a.cmp(b),
                _ => {
                    if let (Some(a), Some(b)) = (l.as_number(), r.as_number()) {
                        a.total_cmp(&b)
                    } else {
                        l.as_text().cmp(&r.as_text())
                    }
                }
            };
            Ok(GridFormulaValue::Bool(match op {
                BinOp::Lt => ord == Ordering::Less,
                BinOp::Le => ord != Ordering::Greater,
                BinOp::Gt => ord == Ordering::Greater,
                _ => ord != Ordering::Less,
            }))
        }
    }
}

fn eval_call(
    name: &str,
    args: &[Expr],
    resolve: &dyn Fn(&str) -> Option<GridFormulaValue>,
) -> Result<GridFormulaValue, String> {
    let fname = name.to_ascii_uppercase();
    match fname.as_str() {
        "IF" => {
            if !(2..=3).contains(&args.len()) {
                return Err("IF expects 2 or 3 arguments".into());
            }
            let cond = eval_expr(&args[0], resolve)?;
            if truthy(&cond) {
                return eval_expr(&args[1], resolve);
            }
            return if args.len() == 3 {
                eval_expr(&args[2], resolve)
            } else {
                Ok(GridFormulaValue::Bool(false))
            };
        }
        "IFERROR" => {
            if args.len() != 2 {
                return Err("IFERROR expects 2 arguments".into());
            }
            return match eval_expr(&args[0], resolve) {
                Ok(v) => Ok(v),
                Err(_) => eval_expr(&args[1], resolve),
            };
        }
        "AND" | "OR" => {
            if args.is_empty() {
                return Err(format!("{fname} expects at least 1 argument"));
            }
            let mut acc = fname == "AND";
            for arg in args {
                let v = truthy(&eval_expr(arg, resolve)?);
                if fname == "AND" {
                    acc = acc && v;
                    if !acc {
                        break;
                    }
                } else {
                    acc = acc || v;
                    if acc {
                        break;
                    }
                }
            }
            return Ok(GridFormulaValue::Bool(acc));
        }
        _ => {}
    }
    let vals: Vec<GridFormulaValue> = args
        .iter()
        .map(|a| eval_expr(a, resolve))
        .collect::<Result<_, _>>()?;
    match fname.as_str() {
        "SUM" | "AVERAGE" | "AVG" | "MIN" | "MAX" | "COUNT" => {
            let mut nums = Vec::new();
            for v in &vals {
                if let GridFormulaValue::Number(n) = v {
                    nums.push(*n);
                } else if let Some(n) = v.as_number() {
                    if !v.is_blank() {
                        nums.push(n);
                    }
                }
            }
            match fname.as_str() {
                "SUM" => Ok(GridFormulaValue::Number(nums.iter().sum())),
                "COUNT" => Ok(GridFormulaValue::Number(nums.len() as f64)),
                "MIN" => Ok(nums
                    .iter()
                    .copied()
                    .reduce(f64::min)
                    .map_or(GridFormulaValue::Blank, GridFormulaValue::Number)),
                "MAX" => Ok(nums
                    .iter()
                    .copied()
                    .reduce(f64::max)
                    .map_or(GridFormulaValue::Blank, GridFormulaValue::Number)),
                _ => {
                    if nums.is_empty() {
                        Err("#DIV/0!".into())
                    } else {
                        Ok(GridFormulaValue::Number(
                            nums.iter().sum::<f64>() / nums.len() as f64,
                        ))
                    }
                }
            }
        }
        "COUNTA" => Ok(GridFormulaValue::Number(
            vals.iter().filter(|v| !v.is_blank()).count() as f64,
        )),
        "NOT" => Ok(GridFormulaValue::Bool(!vals.first().is_some_and(truthy))),
        "ISBLANK" => Ok(GridFormulaValue::Bool(vals.first().is_some_and(GridFormulaValue::is_blank))),
        "ABS" => Ok(GridFormulaValue::Number(one_num(&vals, "ABS")?.abs())),
        "FLOOR" => Ok(GridFormulaValue::Number(one_num(&vals, "FLOOR")?.floor())),
        "CEIL" | "CEILING" => Ok(GridFormulaValue::Number(one_num(&vals, "CEIL")?.ceil())),
        "SQRT" => {
            let v = one_num(&vals, "SQRT")?;
            if v < 0.0 {
                Err("#NUM!".into())
            } else {
                Ok(GridFormulaValue::Number(v.sqrt()))
            }
        }
        "ROUND" => {
            let x = one_num(&vals, "ROUND")?;
            let d = vals.get(1).and_then(GridFormulaValue::as_number).unwrap_or(0.0) as i32;
            let factor = 10f64.powi(d);
            Ok(GridFormulaValue::Number((x * factor).round() / factor))
        }
        "POWER" => {
            if vals.len() != 2 {
                return Err("POWER expects 2 arguments".into());
            }
            let v = to_number(&vals[0])?.powf(to_number(&vals[1])?);
            if v.is_finite() {
                Ok(GridFormulaValue::Number(v))
            } else {
                Err("#NUM!".into())
            }
        }
        "MOD" => {
            if vals.len() != 2 {
                return Err("MOD expects 2 arguments".into());
            }
            let b = to_number(&vals[1])?;
            if b == 0.0 {
                Err("#DIV/0!".into())
            } else {
                Ok(GridFormulaValue::Number(to_number(&vals[0])? % b))
            }
        }
        "CONCAT" | "CONCATENATE" => {
            Ok(GridFormulaValue::Text(vals.iter().map(GridFormulaValue::as_text).collect()))
        }
        "UPPER" => Ok(GridFormulaValue::Text(
            vals.first().map(GridFormulaValue::as_text).unwrap_or_default().to_uppercase(),
        )),
        "LOWER" => Ok(GridFormulaValue::Text(
            vals.first().map(GridFormulaValue::as_text).unwrap_or_default().to_lowercase(),
        )),
        "TRIM" => Ok(GridFormulaValue::Text(
            vals.first().map(GridFormulaValue::as_text).unwrap_or_default().trim().to_owned(),
        )),
        "LEN" => Ok(GridFormulaValue::Number(
            vals.first().map(GridFormulaValue::as_text).unwrap_or_default().chars().count() as f64,
        )),
        "LEFT" => {
            let s = vals.first().map(GridFormulaValue::as_text).unwrap_or_default();
            let n = vals.get(1).and_then(GridFormulaValue::as_number).unwrap_or(1.0).max(0.0) as usize;
            Ok(GridFormulaValue::Text(s.chars().take(n).collect()))
        }
        "RIGHT" => {
            let s = vals.first().map(GridFormulaValue::as_text).unwrap_or_default();
            let n = vals.get(1).and_then(GridFormulaValue::as_number).unwrap_or(1.0).max(0.0) as usize;
            let chars: Vec<char> = s.chars().collect();
            let start = chars.len().saturating_sub(n);
            Ok(GridFormulaValue::Text(chars[start..].iter().collect()))
        }
        "MID" => {
            let s = vals.first().map(GridFormulaValue::as_text).unwrap_or_default();
            let start = vals.get(1).and_then(GridFormulaValue::as_number).unwrap_or(1.0).max(1.0) as usize;
            let len = vals.get(2).and_then(GridFormulaValue::as_number).unwrap_or(0.0).max(0.0) as usize;
            Ok(GridFormulaValue::Text(
                s.chars().skip(start.saturating_sub(1)).take(len).collect(),
            ))
        }
        _ => Err(format!("#NAME? unknown function {name}")),
    }
}

fn one_num(vals: &[GridFormulaValue], name: &str) -> Result<f64, String> {
    let Some(v) = vals.first() else {
        return Err(format!("{name} expects 1 argument"));
    };
    to_number(v)
}
