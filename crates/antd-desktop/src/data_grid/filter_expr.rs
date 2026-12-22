//! AG Grid Enterprise Multi Filter and Advanced Filter subset:
//! - [`GridMultiFilter`]: AND/OR groups of typed per-column conditions (contains/prefix/equals,
//!   numeric comparisons/ranges and set values).
//! - Advanced filter expression parser/evaluator supporting `[column]` references, `= != > >= < <=`,
//!   `CONTAINS`, `STARTS WITH`, `ENDS WITH`, `IN (...)`, `IS [NOT] BLANK`, `AND`, `OR`, `NOT`,
//!   parentheses, numbers, strings and booleans.

use super::expr_lexer::{ExprToken, tokenize};
use super::row_model::GridFilterCondition;
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use rune::Tx;
use super::{GridStoreState, update_grid_state};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridFilterLogic {
    #[default]
    And,
    Or,
}

/// One column's multi-condition filter group (`MultiFilter` parity).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridMultiFilter {
    pub logic: GridFilterLogic,
    pub conditions: Vec<GridFilterCondition>,
}

impl GridMultiFilter {
    pub fn new(logic: GridFilterLogic) -> Self {
        Self {
            logic,
            conditions: Vec::new(),
        }
    }

    pub fn and(conditions: impl IntoIterator<Item = GridFilterCondition>) -> Self {
        Self {
            logic: GridFilterLogic::And,
            conditions: conditions.into_iter().collect(),
        }
    }

    pub fn or(conditions: impl IntoIterator<Item = GridFilterCondition>) -> Self {
        Self {
            logic: GridFilterLogic::Or,
            conditions: conditions.into_iter().collect(),
        }
    }

    pub fn condition(mut self, condition: GridFilterCondition) -> Self {
        self.conditions.push(condition);
        self
    }

    pub fn matches(&self, text: &str, numeric: Option<f64>) -> bool {
        if self.conditions.is_empty() {
            return true;
        }
        match self.logic {
            GridFilterLogic::And => self.conditions.iter().all(|c| c.matches(text, numeric)),
            GridFilterLogic::Or => self.conditions.iter().any(|c| c.matches(text, numeric)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Text(String),
    Number(f64),
}

impl Value {
    fn as_text(&self) -> Option<String> {
        match self {
            Self::Text(s) => Some(s.clone()),
            Self::Number(v) => Some(format!("{v}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompareOp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextOp {
    Contains,
    StartsWith,
    EndsWith,
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Bool(bool),
    Not(Box<Expr>),
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Compare {
        column: String,
        op: CompareOp,
        value: Value,
    },
    Text {
        column: String,
        op: TextOp,
        value: String,
    },
    In {
        column: String,
        values: Vec<Value>,
    },
    Blank {
        column: String,
        negated: bool,
    },
}

struct Parser {
    tokens: Vec<ExprToken>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&ExprToken> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<ExprToken> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn is_keyword(&self, word: &str) -> bool {
        matches!(self.peek(), Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case(word))
    }

    fn eat_keyword(&mut self, word: &str) -> bool {
        if self.is_keyword(word) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut parts = vec![self.parse_and()?];
        while self.eat_keyword("OR") {
            parts.push(self.parse_and()?);
        }
        if parts.len() == 1 {
            Ok(parts.pop().unwrap())
        } else {
            Ok(Expr::Or(parts))
        }
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut parts = vec![self.parse_not()?];
        while self.eat_keyword("AND") {
            parts.push(self.parse_not()?);
        }
        if parts.len() == 1 {
            Ok(parts.pop().unwrap())
        } else {
            Ok(Expr::And(parts))
        }
    }

    fn parse_not(&mut self) -> Result<Expr, String> {
        if self.eat_keyword("NOT") {
            return Ok(Expr::Not(Box::new(self.parse_not()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(ExprToken::LParen) => {
                let inner = self.parse_or()?;
                match self.next() {
                    Some(ExprToken::RParen) => Ok(inner),
                    _ => Err("expected ')'".into()),
                }
            }
            Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case("TRUE") => Ok(Expr::Bool(true)),
            Some(ExprToken::Ident(id)) if id.eq_ignore_ascii_case("FALSE") => Ok(Expr::Bool(false)),
            Some(ExprToken::Column(col)) => self.parse_predicate(col),
            Some(ExprToken::Ident(col)) => {
                if col.eq_ignore_ascii_case("AND")
                    || col.eq_ignore_ascii_case("OR")
                    || col.eq_ignore_ascii_case("NOT")
                {
                    return Err(format!("unexpected keyword '{col}'"));
                }
                self.parse_predicate(col)
            }
            Some(tok) => Err(format!("expected column or '(', found {tok:?}")),
            None => Err("unexpected end of expression".into()),
        }
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        match self.next() {
            Some(ExprToken::Str(s)) => Ok(Value::Text(s)),
            Some(ExprToken::Num(v)) => Ok(Value::Number(v)),
            Some(ExprToken::Op(op)) if op == "-" => match self.next() {
                Some(ExprToken::Num(v)) => Ok(Value::Number(-v)),
                Some(tok) => Err(format!("expected number after '-', found {tok:?}")),
                None => Err("expected number after '-'".into()),
            },
            Some(ExprToken::Ident(s)) => Ok(Value::Text(s)),
            Some(ExprToken::Column(s)) => Ok(Value::Text(s)),
            Some(tok) => Err(format!("expected value, found {tok:?}")),
            None => Err("expected value".into()),
        }
    }

    fn parse_predicate(&mut self, column: String) -> Result<Expr, String> {
        if self.eat_keyword("IS") {
            let negated = self.eat_keyword("NOT");
            if !self.eat_keyword("BLANK") {
                return Err("expected BLANK after IS".into());
            }
            return Ok(Expr::Blank { column, negated });
        }
        if self.eat_keyword("IN") {
            match self.next() {
                Some(ExprToken::LParen) => {}
                _ => return Err("expected '(' after IN".into()),
            }
            let mut values = Vec::new();
            loop {
                if matches!(self.peek(), Some(ExprToken::RParen)) {
                    self.pos += 1;
                    break;
                }
                values.push(self.parse_value()?);
                if matches!(self.peek(), Some(ExprToken::Comma)) {
                    self.pos += 1;
                    continue;
                }
                match self.next() {
                    Some(ExprToken::RParen) => break,
                    _ => return Err("expected ',' or ')' in IN list".into()),
                }
            }
            if values.is_empty() {
                return Err("IN list cannot be empty".into());
            }
            return Ok(Expr::In { column, values });
        }
        let text_op = if self.eat_keyword("CONTAINS") {
            Some(TextOp::Contains)
        } else if self.eat_keyword("STARTS") {
            if !self.eat_keyword("WITH") {
                return Err("expected WITH after STARTS".into());
            }
            Some(TextOp::StartsWith)
        } else if self.eat_keyword("ENDS") {
            if !self.eat_keyword("WITH") {
                return Err("expected WITH after ENDS".into());
            }
            Some(TextOp::EndsWith)
        } else {
            None
        };
        if let Some(op) = text_op {
            let value = self.parse_value()?.as_text().ok_or_else(|| "expected text value".to_owned())?;
            return Ok(Expr::Text { column, op, value });
        }
        match self.next() {
            Some(ExprToken::Op(op)) => {
                let cmp = match op.as_str() {
                    "=" => CompareOp::Eq,
                    "!=" | "<>" => CompareOp::Ne,
                    ">" => CompareOp::Gt,
                    ">=" => CompareOp::Ge,
                    "<" => CompareOp::Lt,
                    "<=" => CompareOp::Le,
                    _ => return Err(format!("unsupported operator '{op}'")),
                };
                let value = self.parse_value()?;
                Ok(Expr::Compare { column, op: cmp, value })
            }
            Some(tok) => Err(format!("expected comparison operator, found {tok:?}")),
            None => Err("expected comparison operator".into()),
        }
    }
}

fn parse_tokens(tokens: Vec<ExprToken>) -> Result<Expr, String> {
    if tokens.is_empty() {
        return Err("empty expression".into());
    }
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.parse_or()?;
    if parser.pos < parser.tokens.len() {
        return Err(format!("unexpected trailing token {:?}", parser.tokens[parser.pos]));
    }
    Ok(expr)
}

#[derive(Clone, Debug)]
enum CellVal {
    Missing,
    Present { text: String, numeric: Option<f64> },
}

impl CellVal {
    fn text(&self) -> &str {
        match self {
            Self::Missing => "",
            Self::Present { text, .. } => text,
        }
    }
    fn numeric(&self) -> Option<f64> {
        match self {
            Self::Missing => None,
            Self::Present { text, numeric } => numeric.or_else(|| text.trim().parse::<f64>().ok()),
        }
    }
}

fn eq_ci(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(b)
    } else {
        a.to_lowercase() == b.to_lowercase()
    }
}

fn ends_with_ci(hay: &str, suffix: &str) -> bool {
    if hay.is_ascii() && suffix.is_ascii() {
        let (h, s) = (hay.as_bytes(), suffix.as_bytes());
        h.len() >= s.len() && h[h.len() - s.len()..].iter().zip(s).all(|(a, b)| a.eq_ignore_ascii_case(b))
    } else {
        hay.to_lowercase().ends_with(&suffix.to_lowercase())
    }
}

fn cmp_ci(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        a.bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
    } else {
        a.to_lowercase().cmp(&b.to_lowercase())
    }
}

fn value_eq(cell: &CellVal, value: &Value) -> bool {
    match value {
        Value::Number(n) => cell.numeric().is_some_and(|v| (v - *n).abs() < 1e-9),
        Value::Text(t) => {
            // Numeric comparison when both sides parse as numbers, else case-insensitive text.
            if let (Some(cn), Ok(rn)) = (cell.numeric(), t.trim().parse::<f64>()) {
                (cn - rn).abs() < 1e-9
            } else {
                eq_ci(cell.text(), t)
            }
        }
    }
}

fn ordered_compare(cell: &CellVal, op: CompareOp, value: &Value) -> bool {
    if let Some(rhs) = match value {
        Value::Number(v) => Some(*v),
        Value::Text(t) => t.trim().parse::<f64>().ok(),
    } {
        let Some(lhs) = cell.numeric() else { return false };
        match op {
            CompareOp::Gt => lhs > rhs,
            CompareOp::Ge => lhs >= rhs,
            CompareOp::Lt => lhs < rhs,
            CompareOp::Le => lhs <= rhs,
            CompareOp::Eq => (lhs - rhs).abs() < 1e-9,
            CompareOp::Ne => (lhs - rhs).abs() >= 1e-9,
        }
    } else if let Value::Text(rhs) = value {
        let ord = cmp_ci(cell.text(), rhs);
        match op {
            CompareOp::Eq => ord == std::cmp::Ordering::Equal,
            CompareOp::Ne => ord != std::cmp::Ordering::Equal,
            CompareOp::Gt => ord == std::cmp::Ordering::Greater,
            CompareOp::Ge => ord != std::cmp::Ordering::Less,
            CompareOp::Lt => ord == std::cmp::Ordering::Less,
            CompareOp::Le => ord != std::cmp::Ordering::Greater,
        }
    } else {
        false
    }
}

impl Expr {
    fn eval(&self, get: &mut dyn FnMut(&str) -> CellVal) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Not(e) => !e.eval(get),
            Self::And(parts) => parts.iter().all(|p| p.eval(get)),
            Self::Or(parts) => parts.iter().any(|p| p.eval(get)),
            Self::Compare { column, op, value } => {
                let cell = get(column);
                match op {
                    CompareOp::Eq => value_eq(&cell, value),
                    CompareOp::Ne => !value_eq(&cell, value),
                    _ => ordered_compare(&cell, *op, value),
                }
            }
            Self::Text { column, op, value } => {
                let cell = get(column);
                let hay = cell.text();
                match op {
                    TextOp::Contains => super::row_model::contains_ascii_ci(hay, value),
                    TextOp::StartsWith => super::row_model::starts_with_ascii_ci(hay, value),
                    TextOp::EndsWith => ends_with_ci(hay, value),
                }
            }
            Self::In { column, values } => {
                let cell = get(column);
                values.iter().any(|v| value_eq(&cell, v))
            }
            Self::Blank { column, negated } => {
                let cell = get(column);
                let blank = match cell {
                    CellVal::Missing => true,
                    CellVal::Present { text, .. } => text.trim().is_empty(),
                };
                blank != *negated
            }
        }
    }
}

/// Parsed advanced filter expression ready for per-row evaluation.
#[derive(Clone, Debug)]
pub(crate) struct AdvancedFilterExpr {
    expr: Expr,
}

impl AdvancedFilterExpr {
    pub(crate) fn parse(raw: &str) -> Result<Option<Self>, String> {
        if raw.trim().is_empty() {
            return Ok(None);
        }
        let tokens = tokenize(raw, true)?;
        Ok(Some(Self {
            expr: parse_tokens(tokens)?,
        }))
    }

    pub(crate) fn matches(&self, get: &mut dyn FnMut(&str) -> Option<(String, Option<f64>)>) -> bool {
        let mut resolve = |col: &str| match get(col) {
            Some((text, numeric)) => CellVal::Present { text, numeric },
            None => CellVal::Missing,
        };
        self.expr.eval(&mut resolve)
    }
}

/// Validates an advanced filter expression (`Ok(())` when empty or syntactically valid).
pub fn validate_advanced_filter(expression: &str) -> Result<(), String> {
    AdvancedFilterExpr::parse(expression).map(|_| ())
}

/// Evaluates an advanced filter expression against a synthetic cell resolver (useful for tests).
pub fn advanced_filter_matches(
    expression: &str,
    mut get: impl FnMut(&str) -> Option<(String, Option<f64>)>,
) -> bool {
    match AdvancedFilterExpr::parse(expression) {
        Ok(Some(expr)) => expr.matches(&mut get),
        Ok(None) => true,
        Err(_) => false,
    }
}

/// Sets the grid advanced filter expression programmatically (`setGridOption('advancedFilterModel')`
/// equivalent); pass an empty string to clear.
pub fn set_advanced_filter(
    cx: &UiCtx,
    grid_key: &str,
    expression: impl Into<String>,
    tx: &mut Tx,
) {
    let value = expression.into();
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            if st.advanced_filter != value {
                st.advanced_filter = value;
                st.cached_projection = None;
            }
        },
    );
    tx.instant();
}

/// Returns the active advanced filter expression for `grid_key`.
pub fn get_advanced_filter(cx: &UiCtx, grid_key: &str) -> String {
    cx.store()
        .get::<GridStoreState>(cx.scope(), grid_key)
        .map(|st| st.advanced_filter)
        .unwrap_or_default()
}
