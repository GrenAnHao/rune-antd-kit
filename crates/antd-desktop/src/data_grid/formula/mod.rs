//! AG Grid Enterprise Formula & Calculated Columns subset: thin adapter exposing
//! [`GridFormula`] / [`GridFormulaValue`] over the unified expression engine in [`dag`].

pub mod autocomplete;
pub mod column;
pub mod dag;

use crate::data_grid::model::value::GridCellValue;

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
        self.display(None)
    }

    pub fn is_blank(&self) -> bool {
        matches!(self, Self::Blank) || matches!(self, Self::Text(s) if s.trim().is_empty())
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

    fn into_cell(self) -> GridCellValue {
        match self {
            Self::Number(n) => GridCellValue::Number(n),
            Self::Text(s) => GridCellValue::Text(s),
            Self::Bool(b) => GridCellValue::Bool(b),
            Self::Blank => GridCellValue::Blank,
        }
    }

    fn from_cell(v: GridCellValue) -> Self {
        match v {
            GridCellValue::Number(n) => Self::Number(n),
            GridCellValue::Bool(b) => Self::Bool(b),
            GridCellValue::Blank => Self::Blank,
            GridCellValue::Text(s) | GridCellValue::Date(s) | GridCellValue::Object(s) => Self::Text(s),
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
    format!("{n:.6}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Parsed formula AST ready for repeated evaluation.
#[derive(Clone, Debug)]
pub struct GridFormula {
    source: String,
    expr: dag::FExpr,
}

impl GridFormula {
    /// Parses a formula (leading `=` optional).
    pub fn parse(source: &str) -> Result<Self, String> {
        let body = source.trim().strip_prefix('=').unwrap_or(source.trim()).trim();
        if body.is_empty() {
            return Err("empty formula".into());
        }
        let expr = dag::parse_formula_expr(body, false, true).map_err(|e| e.display_message())?;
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
        let cell_resolve = |col: &str| resolve(col).map(GridFormulaValue::into_cell);
        dag::eval_formula_expr(&self.expr, &dag::EvalMode::Row(&cell_resolve))
            .map(GridFormulaValue::from_cell)
            .map_err(|e| match e {
                dag::FormulaError::Ref => first_missing_col(&self.expr, resolve)
                    .map_or_else(|| e.display_message(), |id| format!("unknown column [{id}]")),
                dag::FormulaError::Name => first_unknown_fn(&self.expr)
                    .map_or_else(|| e.display_message(), |name| format!("#NAME? unknown function {name}")),
                other => other.display_message(),
            })
    }
}

fn first_missing_col(expr: &dag::FExpr, resolve: &dyn Fn(&str) -> Option<GridFormulaValue>) -> Option<String> {
    match expr {
        dag::FExpr::ColRef(id) => resolve(id).is_none().then(|| id.clone()),
        dag::FExpr::Neg(e) => first_missing_col(e, resolve),
        dag::FExpr::Bin(_, a, b) => first_missing_col(a, resolve).or_else(|| first_missing_col(b, resolve)),
        dag::FExpr::Call(_, args) => args.iter().find_map(|a| first_missing_col(a, resolve)),
        _ => None,
    }
}

fn first_unknown_fn(expr: &dag::FExpr) -> Option<String> {
    const KNOWN: &[&str] = &[
        "IF", "IFERROR", "AND", "OR", "COALESCE", "SUM", "AVG", "AVERAGE", "MIN", "MAX",
        "COUNT", "COUNTA", "NOT", "ISBLANK", "ABS", "FLOOR", "CEIL", "CEILING", "SQRT",
        "ROUND", "POWER", "MOD", "CONCAT", "CONCATENATE", "UPPER", "LOWER", "TRIM", "LEN",
        "LEFT", "RIGHT", "MID",
    ];
    match expr {
        dag::FExpr::Neg(e) => first_unknown_fn(e),
        dag::FExpr::Bin(_, a, b) => first_unknown_fn(a).or_else(|| first_unknown_fn(b)),
        dag::FExpr::Call(name, args) => if !KNOWN.contains(&name.as_str()) {
            Some(name.clone())
        } else {
            args.iter().find_map(first_unknown_fn)
        },
        _ => None,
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
