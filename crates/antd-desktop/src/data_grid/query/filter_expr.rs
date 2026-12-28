//! Multi Filter and Advanced Filter expression parser/evaluator.

use std::cmp::Ordering;
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use rune::Tx;
use crate::data_grid::model::row_model::{GridFilterCondition, contains_ascii_ci, starts_with_ascii_ci};
use crate::data_grid::model::value::{GridBlankFilterPolicy, GridCellValue};
use crate::data_grid::query::expr_lexer::{ExprToken, tokenize};
use crate::data_grid::query::filter_builder::{FilterBuilderNode, FilterBuilderOp};
use crate::data_grid::{GridStoreState, update_grid_state};

type FilterColumnLookup<'a> = dyn FnMut(&str) -> Option<(String, Option<f64>)> + 'a;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridFilterLogic { #[default] And, Or }

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GridMultiFilter { pub logic: GridFilterLogic, pub conditions: Vec<GridFilterCondition> }
impl GridMultiFilter {
    pub fn new(logic: GridFilterLogic) -> Self { Self { logic, conditions: Vec::new() } }
    pub fn and(conditions: impl IntoIterator<Item = GridFilterCondition>) -> Self { Self { logic: GridFilterLogic::And, conditions: conditions.into_iter().collect() } }
    pub fn or(conditions: impl IntoIterator<Item = GridFilterCondition>) -> Self { Self { logic: GridFilterLogic::Or, conditions: conditions.into_iter().collect() } }
    pub fn condition(mut self, condition: GridFilterCondition) -> Self { self.conditions.push(condition); self }
    pub fn matches(&self, text: &str, numeric: Option<f64>) -> bool { self.eval(|c| c.matches(text, numeric)) }
    pub fn matches_with_policy(&self, raw: &GridCellValue, text: &str, numeric: Option<f64>, blank_policy: GridBlankFilterPolicy) -> bool {
        self.eval(|c| c.matches_with_policy(raw, text, numeric, blank_policy))
    }
    fn eval(&self, pred: impl Fn(&GridFilterCondition) -> bool) -> bool {
        self.conditions.is_empty() || match self.logic { GridFilterLogic::And => self.conditions.iter().all(pred), GridFilterLogic::Or => self.conditions.iter().any(pred) }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Value { Text(String), Number(f64) }
impl Value {
    fn as_text(&self) -> String { match self { Self::Text(s) => s.clone(), Self::Number(v) => format!("{v}") } }
    fn as_number(&self) -> Option<f64> { match self { Self::Number(v) => Some(*v), Self::Text(t) => t.trim().parse::<f64>().ok() } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum CompareOp { Eq, Ne, Gt, Ge, Lt, Le }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum TextOp { Contains, StartsWith, EndsWith }
#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Bool(bool), Not(Box<Expr>), And(Vec<Expr>), Or(Vec<Expr>),
    Compare { column: String, op: CompareOp, value: Value },
    Text { column: String, op: TextOp, value: String },
    In { column: String, values: Vec<Value> },
    Blank { column: String, negated: bool },
}

struct Parser { tokens: Vec<ExprToken>, pos: usize }
impl Parser {
    fn peek(&self) -> Option<&ExprToken> { self.tokens.get(self.pos) }
    fn next(&mut self) -> Option<ExprToken> { let t = self.tokens.get(self.pos).cloned(); if t.is_some() { self.pos += 1; } t }
    fn eat_kw(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case(word)) { self.pos += 1; true } else { false }
    }
    fn parse_chain(&mut self, kw: &str, step: fn(&mut Self) -> Result<Expr, String>, wrap: fn(Vec<Expr>) -> Expr) -> Result<Expr, String> {
        let mut parts = vec![step(self)?];
        while self.eat_kw(kw) { parts.push(step(self)?); }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { wrap(parts) })
    }
    fn parse_or(&mut self) -> Result<Expr, String> { self.parse_chain("OR", Self::parse_and, Expr::Or) }
    fn parse_and(&mut self) -> Result<Expr, String> { self.parse_chain("AND", Self::parse_not, Expr::And) }
    fn parse_not(&mut self) -> Result<Expr, String> {
        if self.eat_kw("NOT") { Ok(Expr::Not(Box::new(self.parse_not()?))) } else { self.parse_primary() }
    }
    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(ExprToken::LParen) => { let inner = self.parse_or()?; if matches!(self.next(), Some(ExprToken::RParen)) { Ok(inner) } else { Err("expected ')'".into()) } }
            Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case("TRUE") => Ok(Expr::Bool(true)),
            Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case("FALSE") => Ok(Expr::Bool(false)),
            Some(ExprToken::Column(col)) => self.parse_predicate(col),
            Some(ExprToken::Ident(col)) if !["AND", "OR", "NOT"].iter().any(|k| col.eq_ignore_ascii_case(k)) => self.parse_predicate(col),
            Some(ExprToken::Ident(col)) => Err(format!("unexpected keyword '{col}'")),
            Some(tok) => Err(format!("expected column or '(', found {tok:?}")),
            None => Err("unexpected end of expression".into()),
        }
    }
    fn parse_value(&mut self) -> Result<Value, String> {
        match self.next() {
            Some(ExprToken::Str(s) | ExprToken::Ident(s) | ExprToken::Column(s)) => Ok(Value::Text(s)),
            Some(ExprToken::Num(v)) => Ok(Value::Number(v)),
            Some(ExprToken::Op(op)) if op == "-" => match self.next() {
                Some(ExprToken::Num(v)) => Ok(Value::Number(-v)),
                Some(tok) => Err(format!("expected number after '-', found {tok:?}")),
                None => Err("expected number after '-'".into()),
            },
            Some(tok) => Err(format!("expected value, found {tok:?}")),
            None => Err("expected value".into()),
        }
    }
    fn parse_text_op(&mut self) -> Result<Option<TextOp>, String> {
        if self.eat_kw("CONTAINS") { return Ok(Some(TextOp::Contains)); }
        for (lead, op) in [("STARTS", TextOp::StartsWith), ("ENDS", TextOp::EndsWith)] {
            if self.eat_kw(lead) { return if self.eat_kw("WITH") { Ok(Some(op)) } else { Err(format!("expected WITH after {lead}")) }; }
        }
        Ok(None)
    }
    fn parse_predicate(&mut self, column: String) -> Result<Expr, String> {
        if self.eat_kw("IS") {
            let negated = self.eat_kw("NOT");
            return if self.eat_kw("BLANK") { Ok(Expr::Blank { column, negated }) } else { Err("expected BLANK after IS".into()) };
        }
        if self.eat_kw("IN") {
            if !matches!(self.next(), Some(ExprToken::LParen)) { return Err("expected '(' after IN".into()); }
            let mut values = Vec::new();
            while !matches!(self.peek(), Some(ExprToken::RParen)) {
                values.push(self.parse_value()?);
                if matches!(self.peek(), Some(ExprToken::Comma)) { self.pos += 1; }
                else if !matches!(self.peek(), Some(ExprToken::RParen)) { return Err("expected ',' or ')' in IN list".into()); }
            }
            self.pos += 1;
            return if values.is_empty() { Err("IN list cannot be empty".into()) } else { Ok(Expr::In { column, values }) };
        }
        let negated = self.eat_kw("NOT");
        if let Some(op) = self.parse_text_op()? {
            let expr = Expr::Text { column, op, value: self.parse_value()?.as_text() };
            return Ok(if negated { Expr::Not(Box::new(expr)) } else { expr });
        }
        if negated { return Err("expected CONTAINS, STARTS WITH, or ENDS WITH after NOT".into()); }
        match self.next() {
            Some(ExprToken::Op(op)) => {
                let cmp = match op.as_str() {
                    "=" => CompareOp::Eq, "!=" | "<>" => CompareOp::Ne, ">" => CompareOp::Gt,
                    ">=" => CompareOp::Ge, "<" => CompareOp::Lt, "<=" => CompareOp::Le,
                    _ => return Err(format!("unsupported operator '{op}'")),
                };
                Ok(Expr::Compare { column, op: cmp, value: self.parse_value()? })
            }
            Some(tok) => Err(format!("expected comparison operator, found {tok:?}")),
            None => Err("expected comparison operator".into()),
        }
    }
}

enum CellVal { Missing, Present { text: String, numeric: Option<f64> } }
impl CellVal {
    fn text(&self) -> &str { match self { Self::Missing => "", Self::Present { text, .. } => text } }
    fn numeric(&self) -> Option<f64> { match self { Self::Missing => None, Self::Present { text, numeric } => numeric.or_else(|| text.trim().parse::<f64>().ok()) } }
}

fn eq_ci(a: &str, b: &str) -> bool { if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(b) } else { a.to_lowercase() == b.to_lowercase() } }
fn ends_with_ci(hay: &str, suffix: &str) -> bool {
    if hay.is_ascii() && suffix.is_ascii() { hay.len() >= suffix.len() && hay.as_bytes()[hay.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes()) }
    else { hay.to_lowercase().ends_with(&suffix.to_lowercase()) }
}
fn cmp_ci(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() { a.bytes().map(|c| c.to_ascii_lowercase()).cmp(b.bytes().map(|c| c.to_ascii_lowercase())) }
    else { a.to_lowercase().cmp(&b.to_lowercase()) }
}
fn value_eq(cell: &CellVal, value: &Value) -> bool {
    if let (Some(cn), Some(rn)) = (cell.numeric(), value.as_number()) { (cn - rn).abs() < 1e-9 }
    else if matches!(value, Value::Number(_)) { false } else { eq_ci(cell.text(), &value.as_text()) }
}
fn ordered_compare(cell: &CellVal, op: CompareOp, value: &Value) -> bool {
    let ord = if let Some(rhs) = value.as_number() {
        let Some(lhs) = cell.numeric() else { return false };
        if (lhs - rhs).abs() < 1e-9 { Ordering::Equal } else { lhs.partial_cmp(&rhs).unwrap_or(Ordering::Equal) }
    } else if let Value::Text(rhs) = value { cmp_ci(cell.text(), rhs) } else { return false };
    match op { CompareOp::Eq => ord == Ordering::Equal, CompareOp::Ne => ord != Ordering::Equal, CompareOp::Gt => ord == Ordering::Greater, CompareOp::Ge => ord != Ordering::Less, CompareOp::Lt => ord == Ordering::Less, CompareOp::Le => ord != Ordering::Greater }
}

impl Expr {
    fn eval(&self, get: &mut dyn FnMut(&str) -> CellVal) -> bool {
        match self {
            Self::Bool(b) => *b, Self::Not(e) => !e.eval(get),
            Self::And(parts) => parts.iter().all(|p| p.eval(get)),
            Self::Or(parts) => parts.iter().any(|p| p.eval(get)),
            Self::Compare { column, op, value } => { let c = get(column); match op { CompareOp::Eq => value_eq(&c, value), CompareOp::Ne => !value_eq(&c, value), _ => ordered_compare(&c, *op, value) } }
            Self::Text { column, op, value } => { let h = get(column); match op { TextOp::Contains => contains_ascii_ci(h.text(), value), TextOp::StartsWith => starts_with_ascii_ci(h.text(), value), TextOp::EndsWith => ends_with_ci(h.text(), value) } }
            Self::In { column, values } => { let c = get(column); values.iter().any(|v| value_eq(&c, v)) }
            Self::Blank { column, negated } => (matches!(get(column), CellVal::Missing) || get(column).text().trim().is_empty()) != *negated,
        }
    }
}

#[derive(Clone, Debug)] pub(crate) struct AdvancedFilterExpr { expr: Expr }
impl AdvancedFilterExpr {
    pub(crate) fn parse(raw: &str) -> Result<Option<Self>, String> {
        if raw.trim().is_empty() { return Ok(None); }
        let tokens = tokenize(raw, true)?;
        if tokens.is_empty() { return Err("empty expression".into()); }
        let mut p = Parser { tokens, pos: 0 };
        let expr = p.parse_or()?;
        if p.pos < p.tokens.len() { return Err(format!("unexpected trailing token {:?}", p.tokens[p.pos])); }
        Ok(Some(Self { expr }))
    }
    pub(crate) fn matches(&self, get: &mut FilterColumnLookup<'_>) -> bool {
        self.expr.eval(&mut |col| match get(col) { Some((text, numeric)) => CellVal::Present { text, numeric }, None => CellVal::Missing })
    }
}

fn expr_to_builder(expr: Expr) -> FilterBuilderNode {
    match expr {
        Expr::Not(inner) => match expr_to_builder(*inner) {
            FilterBuilderNode::Group { logic, negated, children } => FilterBuilderNode::Group { logic, negated: !negated, children },
            other => FilterBuilderNode::Group { logic: GridFilterLogic::And, negated: true, children: vec![other] },
        },
        Expr::And(p) => FilterBuilderNode::Group { logic: GridFilterLogic::And, negated: false, children: p.into_iter().map(expr_to_builder).collect() },
        Expr::Or(p) => FilterBuilderNode::Group { logic: GridFilterLogic::Or, negated: false, children: p.into_iter().map(expr_to_builder).collect() },
        Expr::Compare { column, op, value } => FilterBuilderNode::Rule {
            column, value: value.as_text(),
            op: match op { CompareOp::Eq => FilterBuilderOp::Eq, CompareOp::Ne => FilterBuilderOp::Ne, CompareOp::Gt => FilterBuilderOp::Gt, CompareOp::Ge => FilterBuilderOp::Ge, CompareOp::Lt => FilterBuilderOp::Lt, CompareOp::Le => FilterBuilderOp::Le },
        },
        Expr::Text { column, op, value } => FilterBuilderNode::Rule {
            column, value,
            op: match op { TextOp::Contains => FilterBuilderOp::Contains, TextOp::StartsWith => FilterBuilderOp::StartsWith, TextOp::EndsWith => FilterBuilderOp::EndsWith },
        },
        Expr::Blank { column, negated } => FilterBuilderNode::Rule { column, op: if negated { FilterBuilderOp::IsNotBlank } else { FilterBuilderOp::IsBlank }, value: String::new() },
        Expr::In { column, values } => FilterBuilderNode::Group { logic: GridFilterLogic::Or, negated: false, children: values.into_iter().map(|v| FilterBuilderNode::Rule { column: column.clone(), op: FilterBuilderOp::Eq, value: v.as_text() }).collect() },
        Expr::Bool(_) => FilterBuilderNode::empty_group(),
    }
}

pub(crate) fn parse_builder_tree(raw: &str) -> Result<Option<FilterBuilderNode>, String> {
    let Some(parsed) = AdvancedFilterExpr::parse(raw)? else { return Ok(None) };
    Ok(Some(match expr_to_builder(parsed.expr) { g @ FilterBuilderNode::Group { .. } => g, r => FilterBuilderNode::Group { logic: GridFilterLogic::And, negated: false, children: vec![r] } }))
}
pub fn validate_advanced_filter(expression: &str) -> Result<(), String> { AdvancedFilterExpr::parse(expression).map(|_| ()) }
pub fn advanced_filter_matches(expression: &str, mut get: impl FnMut(&str) -> Option<(String, Option<f64>)>) -> bool {
    match AdvancedFilterExpr::parse(expression) { Ok(Some(expr)) => expr.matches(&mut get), Ok(None) => true, Err(_) => false }
}
pub fn set_advanced_filter(cx: &UiCtx, grid_key: &str, expression: impl Into<String>, tx: &mut Tx) {
    let value = expression.into();
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { if st.advanced_filter != value { st.advanced_filter = value; st.cached_projection = None; } });
    tx.instant();
}
pub fn get_advanced_filter(cx: &UiCtx, grid_key: &str) -> String {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).map(|st| st.advanced_filter).unwrap_or_default()
}
