//! Unified formula AST, UTF-8-safe lexer/parser, and evaluator shared by calculated columns
//! ([`crate::data_grid::formula::GridFormula`]) and cell-level DAG formulas (`A1`, `$B$2`, `A1:B10`, `[colId]`).

use std::collections::{HashMap, HashSet, VecDeque};
use crate::data_grid::model::value::GridCellValue;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormulaError { Circ, DivZero, Ref, Name, Value, Num, Syntax(String) }
impl FormulaError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Circ => "#CIRC!", Self::DivZero => "#DIV/0!", Self::Ref => "#REF!",
            Self::Name => "#NAME?", Self::Value => "#VALUE!", Self::Num => "#NUM!", Self::Syntax(_) => "#ERROR!",
        }
    }
    pub(crate) fn display_message(&self) -> String {
        match self { Self::Syntax(m) => format!("#ERROR! {m}"), other => other.as_str().to_owned() }
    }
}

pub fn col_index_to_letters(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop { chars.push((b'A' + (index % 26) as u8) as char); if index < 26 { break; } index = index / 26 - 1; }
    chars.into_iter().rev().collect()
}

pub fn letters_to_col_index(letters: &str) -> Option<usize> {
    if letters.is_empty() || !letters.bytes().all(|b| b.is_ascii_alphabetic()) { return None; }
    let mut acc: usize = 0;
    for b in letters.bytes() { acc = acc.checked_mul(26)?.checked_add((b.to_ascii_uppercase() - b'A') as usize + 1)?; }
    acc.checked_sub(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct A1Coord { pub row: usize, pub col: usize }

pub fn parse_a1_ref(raw: &str) -> Option<A1Coord> {
    let (s, b) = (raw.trim(), raw.trim().as_bytes());
    let mut i = usize::from(b.first() == Some(&b'$'));
    let cs = i;
    while b.get(i).is_some_and(u8::is_ascii_alphabetic) { i += 1; }
    if i == cs { return None; }
    let col_str = &s[cs..i];
    if b.get(i) == Some(&b'$') { i += 1; }
    let rs = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) { i += 1; }
    if i != b.len() || rs == i { return None; }
    let row_1: usize = s[rs..i].parse().ok()?;
    (row_1 > 0).then_some(A1Coord { row: row_1 - 1, col: letters_to_col_index(col_str)? })
}

fn scan_a1_word(s: &str, start: usize, allow_underscore: bool) -> usize {
    let mut i = start;
    while let Some(c) = s[i..].chars().next() {
        if c == '$' || c.is_ascii_alphanumeric() || (allow_underscore && c == '_') { i += c.len_utf8(); } else { break; }
    }
    i
}

fn norm_range(a: A1Coord, b: A1Coord) -> (A1Coord, A1Coord) {
    (A1Coord { row: a.row.min(b.row), col: a.col.min(b.col) }, A1Coord { row: a.row.max(b.row), col: a.col.max(b.col) })
}

pub fn extract_referenced_ranges(formula: &str) -> Vec<(A1Coord, A1Coord)> {
    let (src, mut out, mut i) = (formula.trim().strip_prefix('=').unwrap_or(formula), Vec::new(), 0usize);
    while let Some(ch) = src[i..].chars().next() {
        if ch == '"' || ch == '\'' {
            i += ch.len_utf8();
            while let Some(c) = src[i..].chars().next() { i += c.len_utf8(); if c == ch { break; } }
            continue;
        }
        if ch == '$' || ch.is_ascii_alphabetic() {
            let start = i; i = scan_a1_word(src, i, false);
            if src[i..].starts_with('(') { continue; }
            if let Some(a) = parse_a1_ref(&src[start..i]) {
                if src[i..].starts_with(':') {
                    let j = scan_a1_word(src, i + 1, false);
                    if let Some(b) = parse_a1_ref(&src[i + 1..j]) { out.push(norm_range(a, b)); i = j; continue; }
                }
                out.push((a, a));
            }
            continue;
        }
        i += ch.len_utf8();
    }
    out
}

#[derive(Clone, Debug)]
enum FTok { Num(f64), Str(String), Bool(bool), Ident(String), ColRef(String), A1(A1Coord), Range(A1Coord, A1Coord), LParen, RParen, Comma, Op(String) }

fn lex_formula(input: &str, allow_a1: bool) -> Result<Vec<FTok>, FormulaError> {
    let (s, mut out, mut i) = (input.trim().strip_prefix('=').unwrap_or(input).trim(), Vec::new(), 0usize);
    while let Some(ch) = s[i..].chars().next() {
        let rest = &s[i..];
        if ch.is_whitespace() { i += ch.len_utf8(); continue; }
        match ch {
            '(' => { out.push(FTok::LParen); i += 1; }
            ')' => { out.push(FTok::RParen); i += 1; }
            ',' => { out.push(FTok::Comma); i += 1; }
            '"' | '\'' => {
                i += ch.len_utf8();
                let (mut buf, mut closed) = (String::new(), false);
                while let Some(c) = s[i..].chars().next() {
                    i += c.len_utf8();
                    if c == ch {
                        if s[i..].starts_with(ch) { buf.push(ch); i += ch.len_utf8(); continue; }
                        closed = true; break;
                    }
                    if c == '\\' && let Some(next) = s[i..].chars().next() { i += next.len_utf8(); buf.push(next); }
                    else { buf.push(c); }
                }
                if !closed { return Err(FormulaError::Syntax("unterminated string".into())); }
                out.push(FTok::Str(buf));
            }
            '[' => {
                i += 1;
                let Some(rel) = s[i..].find(']') else { return Err(FormulaError::Syntax("unclosed '['".into())); };
                let name = s[i..i + rel].trim();
                if name.is_empty() { return Err(FormulaError::Syntax("empty column reference".into())); }
                out.push(FTok::ColRef(name.to_owned())); i += rel + 1;
            }
            '0'..='9' | '.' if ch != '.' || rest[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                let (start, mut seen_dot) = (i, false);
                while let Some(c) = s[i..].chars().next() {
                    if c.is_ascii_digit() { i += 1; }
                    else if c == '.' && !seen_dot { seen_dot = true; i += 1; }
                    else if c == 'e' || c == 'E' {
                        i += 1;
                        if let Some(sign) = s[i..].chars().next() && (sign == '+' || sign == '-') { i += 1; }
                        while s[i..].starts_with(|d: char| d.is_ascii_digit()) { i += 1; }
                        break;
                    } else { break; }
                }
                out.push(FTok::Num(s[start..i].parse::<f64>().map_err(|_| FormulaError::Syntax("invalid number".into()))?));
            }
            '$' | '_' | 'a'..='z' | 'A'..='Z' => {
                let start = i; i = scan_a1_word(s, i, true);
                let word = &s[start..i];
                if allow_a1 && !s[i..].starts_with('(') && let Some(a) = parse_a1_ref(word) {
                    if s[i..].starts_with(':') {
                        let j = scan_a1_word(s, i + 1, false);
                        let Some(b) = parse_a1_ref(&s[i + 1..j]) else { return Err(FormulaError::Ref); };
                        let (lo, hi) = norm_range(a, b); out.push(FTok::Range(lo, hi)); i = j; continue;
                    }
                    out.push(FTok::A1(a));
                } else if word.eq_ignore_ascii_case("TRUE") { out.push(FTok::Bool(true)); }
                else if word.eq_ignore_ascii_case("FALSE") { out.push(FTok::Bool(false)); }
                else { out.push(FTok::Ident(word.to_owned())); }
            }
            _ => {
                if let Some(two) = rest.get(..2) && matches!(two, ">=" | "<=" | "<>" | "!=" | "==") {
                    out.push(FTok::Op(two.to_owned())); i += 2;
                } else if matches!(ch, '+' | '-' | '*' | '/' | '%' | '^' | '&' | '=' | '<' | '>') {
                    out.push(FTok::Op(ch.to_string())); i += ch.len_utf8();
                } else { return Err(FormulaError::Syntax(format!("unexpected '{ch}'"))); }
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub(crate) enum FExpr {
    Val(GridCellValue), A1(A1Coord), Range(A1Coord, A1Coord), ColRef(String),
    Neg(Box<FExpr>), Bin(String, Box<FExpr>, Box<FExpr>), Call(String, Vec<FExpr>),
}

struct FParser { toks: Vec<FTok>, pos: usize, bare_ident_is_col: bool }
impl FParser {
    fn peek(&self) -> Option<&FTok> { self.toks.get(self.pos) }
    fn next(&mut self) -> Option<FTok> { let t = self.toks.get(self.pos).cloned(); if t.is_some() { self.pos += 1; } t }
    fn eat_op(&mut self, ops: &[&str]) -> Option<String> {
        if let Some(FTok::Op(op)) = self.peek() && ops.contains(&op.as_str()) { let r = op.clone(); self.pos += 1; Some(r) } else { None }
    }
    fn parse(&mut self) -> Result<FExpr, FormulaError> {
        if self.toks.is_empty() { return Ok(FExpr::Val(GridCellValue::Blank)); }
        let e = self.parse_bin(0)?;
        if self.peek().is_some() { return Err(FormulaError::Syntax("trailing tokens".into())); }
        Ok(e)
    }
    fn parse_bin(&mut self, level: usize) -> Result<FExpr, FormulaError> {
        const PRECS: &[&[&str]] = &[&["=", "==", "!=", "<>", "<", "<=", ">", ">="], &["&"], &["+", "-"], &["*", "/", "%"]];
        if level >= PRECS.len() {
            let lhs = self.parse_unary()?;
            return match self.eat_op(&["^"]) { Some(op) => Ok(FExpr::Bin(op, Box::new(lhs), Box::new(self.parse_bin(level)?))), None => Ok(lhs) };
        }
        let mut lhs = self.parse_bin(level + 1)?;
        while let Some(op) = self.eat_op(PRECS[level]) { lhs = FExpr::Bin(op, Box::new(lhs), Box::new(self.parse_bin(level + 1)?)); }
        Ok(lhs)
    }
    fn parse_unary(&mut self) -> Result<FExpr, FormulaError> {
        if self.eat_op(&["-"]).is_some() { return Ok(FExpr::Neg(Box::new(self.parse_unary()?))); }
        if self.eat_op(&["+"]).is_some() { return self.parse_unary(); }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Result<FExpr, FormulaError> {
        match self.next() {
            Some(FTok::Num(n)) => Ok(FExpr::Val(GridCellValue::Number(n))),
            Some(FTok::Str(s)) => Ok(FExpr::Val(GridCellValue::Text(s))),
            Some(FTok::Bool(b)) => Ok(FExpr::Val(GridCellValue::Bool(b))),
            Some(FTok::A1(c)) => Ok(FExpr::A1(c)), Some(FTok::Range(a, b)) => Ok(FExpr::Range(a, b)),
            Some(FTok::ColRef(id)) => Ok(FExpr::ColRef(id)),
            Some(FTok::Ident(name)) if matches!(self.peek(), Some(FTok::LParen)) => {
                self.next(); let mut args = Vec::new();
                if !matches!(self.peek(), Some(FTok::RParen)) {
                    loop {
                        args.push(self.parse_bin(0)?);
                        if matches!(self.peek(), Some(FTok::Comma)) { self.next(); } else { break; }
                    }
                }
                if !matches!(self.next(), Some(FTok::RParen)) { return Err(FormulaError::Syntax("unclosed '('".into())); }
                Ok(FExpr::Call(name.to_ascii_uppercase(), args))
            }
            Some(FTok::Ident(name)) if self.bare_ident_is_col => Ok(if name.eq_ignore_ascii_case("NULL") { FExpr::Val(GridCellValue::Blank) } else { FExpr::ColRef(name) }),
            Some(FTok::Ident(_)) => Err(FormulaError::Name),
            Some(FTok::LParen) => {
                let inner = self.parse_bin(0)?;
                if !matches!(self.next(), Some(FTok::RParen)) { return Err(FormulaError::Syntax("unclosed '('".into())); }
                Ok(inner)
            }
            _ => Err(FormulaError::Syntax("unexpected token".into())),
        }
    }
}

pub(crate) fn parse_formula_expr(input: &str, allow_a1: bool, bare_ident_is_col: bool) -> Result<FExpr, FormulaError> {
    FParser { toks: lex_formula(input, allow_a1)?, pos: 0, bare_ident_is_col }.parse()
}

const MAX_FORMULA_RANGE_CELLS: usize = 100_000;

fn collect_deps(expr: &FExpr, cur_row: usize, col_to_idx: &HashMap<String, usize>, row_count: usize, col_count: usize, out: &mut HashSet<A1Coord>) -> Result<(), FormulaError> {
    match expr {
        FExpr::A1(c) => { out.insert(*c); }
        FExpr::Range(a, b) => {
            if b.row >= row_count || b.col >= col_count || (b.row - a.row + 1).saturating_mul(b.col - a.col + 1) > MAX_FORMULA_RANGE_CELLS { return Err(FormulaError::Ref); }
            for r in a.row..=b.row { for c in a.col..=b.col { out.insert(A1Coord { row: r, col: c }); } }
        }
        FExpr::ColRef(id) => { if let Some(&col) = col_to_idx.get(id) { out.insert(A1Coord { row: cur_row, col }); } }
        FExpr::Neg(e) => collect_deps(e, cur_row, col_to_idx, row_count, col_count, out)?,
        FExpr::Bin(_, a, b) => { collect_deps(a, cur_row, col_to_idx, row_count, col_count, out)?; collect_deps(b, cur_row, col_to_idx, row_count, col_count, out)?; }
        FExpr::Call(_, args) => { for a in args { collect_deps(a, cur_row, col_to_idx, row_count, col_count, out)?; } }
        FExpr::Val(_) => {}
    }
    Ok(())
}

fn num_of(v: &GridCellValue) -> Result<f64, FormulaError> {
    match v {
        GridCellValue::Blank => Ok(0.0), GridCellValue::Number(n) if n.is_finite() => Ok(*n), GridCellValue::Number(_) => Err(FormulaError::Num),
        GridCellValue::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        GridCellValue::Text(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or(FormulaError::Value), _ => Err(FormulaError::Value),
    }
}
fn truthy(v: &GridCellValue) -> Result<bool, FormulaError> {
    match v {
        GridCellValue::Bool(b) => Ok(*b), GridCellValue::Number(n) => if n.is_finite() { Ok(*n != 0.0) } else { Err(FormulaError::Num) },
        GridCellValue::Blank => Ok(false), GridCellValue::Text(s) | GridCellValue::Date(s) | GridCellValue::Object(s) => Ok(!s.trim().is_empty()),
    }
}
fn values_equal(a: &GridCellValue, b: &GridCellValue) -> bool {
    if a.is_blank() && b.is_blank() { return true; }
    match (a, b) {
        (GridCellValue::Bool(x), GridCellValue::Bool(y)) => x == y,
        (GridCellValue::Text(x), GridCellValue::Text(y)) => x.eq_ignore_ascii_case(y) || x.to_lowercase() == y.to_lowercase(),
        (GridCellValue::Number(x), GridCellValue::Number(y)) => x.is_finite() && y.is_finite() && (x - y).abs() < 1e-9,
        _ => match (a.as_number().filter(|n| n.is_finite()), b.as_number().filter(|n| n.is_finite())) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-9, _ => a.as_text().eq_ignore_ascii_case(&b.as_text()),
        },
    }
}
fn finite_num(n: f64) -> Result<GridCellValue, FormulaError> { if n.is_finite() { Ok(GridCellValue::Number(n)) } else { Err(FormulaError::Num) } }

pub(crate) enum EvalMode<'a> {
    Row(&'a dyn Fn(&str) -> Option<GridCellValue>),
    Grid { cur_row: usize, col_to_idx: &'a HashMap<String, usize>, row_count: usize, col_count: usize, resolve: &'a dyn Fn(A1Coord) -> Result<GridCellValue, FormulaError> },
}

pub(crate) fn eval_formula_expr(expr: &FExpr, mode: &EvalMode<'_>) -> Result<GridCellValue, FormulaError> {
    match expr {
        FExpr::Val(v) => Ok(v.clone()),
        FExpr::A1(c) => match mode {
            EvalMode::Grid { row_count, col_count, resolve, .. } => if c.row >= *row_count || c.col >= *col_count { Err(FormulaError::Ref) } else { resolve(*c) },
            EvalMode::Row(_) => Err(FormulaError::Ref),
        },
        FExpr::ColRef(id) => match mode {
            EvalMode::Row(r) => r(id).ok_or(FormulaError::Ref),
            EvalMode::Grid { cur_row, col_to_idx, resolve, .. } => resolve(A1Coord { row: *cur_row, col: *col_to_idx.get(id).ok_or(FormulaError::Ref)? }),
        },
        FExpr::Range(_, _) => Err(FormulaError::Value),
        FExpr::Neg(e) => finite_num(-num_of(&eval_formula_expr(e, mode)?)?),
        FExpr::Bin(op, a, b) => {
            let (va, vb) = (eval_formula_expr(a, mode)?, eval_formula_expr(b, mode)?);
            match op.as_str() {
                "&" => Ok(GridCellValue::Text(format!("{}{}", va.as_text(), vb.as_text()))),
                "=" | "==" => Ok(GridCellValue::Bool(values_equal(&va, &vb))),
                "!=" | "<>" => Ok(GridCellValue::Bool(!values_equal(&va, &vb))),
                "<" | "<=" | ">" | ">=" => {
                    let ord = match (va.as_number(), vb.as_number()) { (Some(x), Some(y)) => x.total_cmp(&y), _ => va.as_text().cmp(&vb.as_text()) };
                    Ok(GridCellValue::Bool(match op.as_str() { "<" => ord.is_lt(), "<=" => ord.is_le(), ">" => ord.is_gt(), _ => ord.is_ge() }))
                }
                "+" | "-" | "*" | "/" | "%" | "^" => {
                    let (x, y) = (num_of(&va)?, num_of(&vb)?);
                    match op.as_str() {
                        "+" => finite_num(x + y), "-" => finite_num(x - y), "*" => finite_num(x * y),
                        "/" if y == 0.0 => Err(FormulaError::DivZero), "/" => finite_num(x / y),
                        "%" if y == 0.0 => Err(FormulaError::DivZero), "%" => finite_num(x % y), _ => finite_num(x.powf(y)),
                    }
                }
                _ => Err(FormulaError::Name),
            }
        }
        FExpr::Call(name, args) => eval_call(name, args, mode),
    }
}

fn flatten_args(args: &[FExpr], mode: &EvalMode<'_>) -> Result<Vec<GridCellValue>, FormulaError> {
    let mut vals = Vec::new();
    for arg in args {
        match (arg, mode) {
            (FExpr::Range(a, b), EvalMode::Grid { row_count, col_count, resolve, .. }) => {
                if b.row >= *row_count || b.col >= *col_count || (b.row - a.row + 1).saturating_mul(b.col - a.col + 1) > MAX_FORMULA_RANGE_CELLS { return Err(FormulaError::Ref); }
                for r in a.row..=b.row { for c in a.col..=b.col { vals.push(resolve(A1Coord { row: r, col: c })?); } }
            }
            (other, _) => vals.push(eval_formula_expr(other, mode)?),
        }
    }
    Ok(vals)
}

fn eval_call(name: &str, args: &[FExpr], mode: &EvalMode<'_>) -> Result<GridCellValue, FormulaError> {
    match name {
        "IF" => {
            if !(2..=3).contains(&args.len()) { return Err(FormulaError::Value); }
            if truthy(&eval_formula_expr(&args[0], mode)?)? { eval_formula_expr(&args[1], mode) }
            else { args.get(2).map_or(Ok(GridCellValue::Bool(false)), |e| eval_formula_expr(e, mode)) }
        }
        "IFERROR" => {
            if args.len() != 2 { return Err(FormulaError::Value); }
            eval_formula_expr(&args[0], mode).or_else(|_| eval_formula_expr(&args[1], mode))
        }
        "AND" | "OR" => {
            if args.is_empty() { return Err(FormulaError::Value); }
            let mut acc = name == "AND";
            for a in args {
                let v = truthy(&eval_formula_expr(a, mode)?)?;
                acc = if name == "AND" { acc && v } else { acc || v };
                if (name == "AND" && !acc) || (name == "OR" && acc) { break; }
            }
            Ok(GridCellValue::Bool(acc))
        }
        "COALESCE" => {
            for a in args { let v = eval_formula_expr(a, mode)?; if !v.is_blank() { return Ok(v); } }
            Ok(GridCellValue::Blank)
        }
        _ => {
            let vals = flatten_args(args, mode)?;
            let one_num = || num_of(vals.first().ok_or(FormulaError::Value)?);
            let one_txt = || vals.first().map(GridCellValue::as_text).unwrap_or_default();
            match name {
                "SUM" | "AVG" | "AVERAGE" | "MIN" | "MAX" | "COUNT" => {
                    let nums: Vec<f64> = vals.iter().filter_map(|v| match v {
                        GridCellValue::Number(n) if n.is_finite() => Some(*n),
                        GridCellValue::Text(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()), _ => None,
                    }).collect();
                    match name {
                        "COUNT" => Ok(GridCellValue::Number(nums.len() as f64)),
                        "SUM" => finite_num(nums.iter().sum()),
                        "AVG" | "AVERAGE" => if nums.is_empty() { Err(FormulaError::DivZero) } else { finite_num(nums.iter().sum::<f64>() / nums.len() as f64) },
                        "MIN" => Ok(nums.iter().copied().reduce(f64::min).map_or(GridCellValue::Blank, GridCellValue::Number)),
                        _ => Ok(nums.iter().copied().reduce(f64::max).map_or(GridCellValue::Blank, GridCellValue::Number)),
                    }
                }
                "COUNTA" => Ok(GridCellValue::Number(vals.iter().filter(|v| !v.is_blank()).count() as f64)),
                "NOT" => Ok(GridCellValue::Bool(!vals.first().is_some_and(|v| truthy(v).unwrap_or(false)))),
                "ISBLANK" => Ok(GridCellValue::Bool(vals.first().is_some_and(GridCellValue::is_blank))),
                "ABS" => finite_num(one_num()?.abs()), "FLOOR" => finite_num(one_num()?.floor()), "CEIL" | "CEILING" => finite_num(one_num()?.ceil()),
                "SQRT" => { let n = one_num()?; if n < 0.0 { Err(FormulaError::Num) } else { finite_num(n.sqrt()) } }
                "ROUND" => { let (n, d) = (one_num()?, vals.get(1).map_or(Ok(0), |v| num_of(v).map(|x| x.round().clamp(-10.0, 10.0) as i32))?); let f = 10_f64.powi(d); finite_num((n * f).round() / f) }
                "POWER" if vals.len() == 2 => finite_num(num_of(&vals[0])?.powf(num_of(&vals[1])?)),
                "MOD" if vals.len() == 2 => { let y = num_of(&vals[1])?; if y == 0.0 { Err(FormulaError::DivZero) } else { finite_num(num_of(&vals[0])? % y) } }
                "POWER" | "MOD" => Err(FormulaError::Value),
                "CONCAT" | "CONCATENATE" => Ok(GridCellValue::Text(vals.iter().map(GridCellValue::as_text).collect())),
                "UPPER" => Ok(GridCellValue::Text(one_txt().to_uppercase())),
                "LOWER" => Ok(GridCellValue::Text(one_txt().to_lowercase())),
                "TRIM" => Ok(GridCellValue::Text(one_txt().trim().to_owned())),
                "LEN" => Ok(GridCellValue::Number(one_txt().chars().count() as f64)),
                "LEFT" => Ok(GridCellValue::Text(one_txt().chars().take(vals.get(1).and_then(|v| num_of(v).ok()).unwrap_or(1.0).max(0.0) as usize).collect())),
                "RIGHT" => { let (n, ch): (usize, Vec<char>) = (vals.get(1).and_then(|v| num_of(v).ok()).unwrap_or(1.0).max(0.0) as usize, one_txt().chars().collect()); Ok(GridCellValue::Text(ch[ch.len().saturating_sub(n)..].iter().collect())) }
                "MID" => { let s = vals.get(1).and_then(|v| num_of(v).ok()).unwrap_or(1.0).max(1.0) as usize; let l = vals.get(2).and_then(|v| num_of(v).ok()).unwrap_or(0.0).max(0.0) as usize; Ok(GridCellValue::Text(one_txt().chars().skip(s - 1).take(l).collect())) }
                _ => Err(FormulaError::Name),
            }
        }
    }
}

pub fn evaluate_formula_dag(
    formulas: &HashMap<A1Coord, String>, col_to_idx: &HashMap<String, usize>,
    row_count: usize, col_count: usize, base_value: impl Fn(A1Coord) -> GridCellValue,
) -> HashMap<A1Coord, Result<GridCellValue, FormulaError>> {
    type ParsedFormulaMap = HashMap<A1Coord, Result<FExpr, FormulaError>>;
    type DependentsMap = HashMap<A1Coord, Vec<A1Coord>>;
    let (mut parsed, mut dependents, mut in_degree): (ParsedFormulaMap, DependentsMap, HashMap<A1Coord, usize>) = (HashMap::new(), HashMap::new(), HashMap::new());
    for (&coord, raw) in formulas {
        let (mut p, mut dset) = (parse_formula_expr(raw, true, false), HashSet::new());
        if let Ok(ref expr) = p && let Err(e) = collect_deps(expr, coord.row, col_to_idx, row_count, col_count, &mut dset) { p = Err(e); }
        let mut deg = 0usize;
        for &d in &dset { if formulas.contains_key(&d) { deg += 1; dependents.entry(d).or_default().push(coord); } }
        in_degree.insert(coord, deg); parsed.insert(coord, p);
    }
    let (mut queue, mut order): (VecDeque<_>, Vec<_>) = (in_degree.iter().filter(|&(_, &d)| d == 0).map(|(&c, _)| c).collect(), Vec::with_capacity(formulas.len()));
    while let Some(node) = queue.pop_front() {
        order.push(node);
        if let Some(children) = dependents.get(&node) {
            for &ch in children { if let Some(deg) = in_degree.get_mut(&ch) { *deg = deg.saturating_sub(1); if *deg == 0 { queue.push_back(ch); } } }
        }
    }
    let mut results: HashMap<A1Coord, Result<GridCellValue, FormulaError>> = HashMap::with_capacity(formulas.len());
    for coord in order {
        let val = match parsed.get(&coord) {
            Some(Ok(expr)) => {
                let resolver = |c: A1Coord| match results.get(&c) { Some(res) => res.clone(), None if formulas.contains_key(&c) => Err(FormulaError::Circ), None => Ok(base_value(c)) };
                eval_formula_expr(expr, &EvalMode::Grid { cur_row: coord.row, col_to_idx, row_count, col_count, resolve: &resolver })
            }
            Some(Err(err)) => Err(err.clone()), None => Err(FormulaError::Syntax("missing formula".into())),
        };
        results.insert(coord, val);
    }
    for &coord in formulas.keys() { results.entry(coord).or_insert(Err(FormulaError::Circ)); }
    results
}

#[inline] pub fn is_formula_text(raw: &str) -> bool { raw.trim_start().starts_with('=') && raw.trim().len() > 1 }
pub fn format_formula_result(res: &Result<GridCellValue, FormulaError>) -> String { match res { Ok(v) => v.as_text(), Err(e) => e.as_str().to_owned() } }
