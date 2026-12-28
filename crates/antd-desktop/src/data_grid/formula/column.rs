//! Formula column composition: turns [`GridFormulaColumn`] definitions into synthetic
//! [`GridColumn`]s with evaluated text/numeric/render/sort closures.

use std::cmp::Ordering;
use std::rc::Rc;

use rune::{Align, El, text};

use antd_primitives::context::UiCtx;

use crate::data_grid::model::column::GridColumn;
use crate::data_grid::{GridAlign, GridFormula, GridFormulaValue, VirtualDataGrid};

/// Builder definition for a computed column appended to a [`VirtualDataGrid`].
#[derive(Clone, Debug)]
pub struct GridFormulaColumn {
    pub id: String,
    pub title: String,
    pub expression: String,
    pub width: f32,
    pub decimals: Option<usize>,
    pub numeric: bool,
    pub sortable: bool,
    pub filterable: bool,
    pub align: Option<GridAlign>,
}

impl GridFormulaColumn {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        expression: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            expression: expression.into(),
            width: 120.0,
            decimals: None,
            numeric: true,
            sortable: false,
            filterable: false,
            align: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    bool_setters!(numeric, sortable, filterable);
    option_setters!(decimals: usize, align: GridAlign);
}

fn eval_formula_row<T: 'static>(
    formula: &GridFormula,
    base: &Rc<Vec<GridColumn<T>>>,
    row: &T,
    orig_idx: usize,
) -> Result<GridFormulaValue, String> {
    formula.evaluate(&|col_id| {
        let def = base
            .iter()
            .find(|c| c.id == col_id)
            .or_else(|| base.iter().find(|c| c.id.eq_ignore_ascii_case(col_id)))?;
        let (txt, numeric) = def.extract_value(row, orig_idx);
        if let Some(n) = numeric {
            return Some(GridFormulaValue::Number(n));
        }
        if txt.is_empty() {
            Some(GridFormulaValue::Blank)
        } else {
            Some(GridFormulaValue::Text(txt))
        }
    })
}

fn compare_formula_values(a: &Result<GridFormulaValue, String>, b: &Result<GridFormulaValue, String>) -> Ordering {
    match (a, b) {
        (Ok(GridFormulaValue::Number(x)), Ok(GridFormulaValue::Number(y))) => x.total_cmp(y),
        (Ok(x), Ok(y)) => x.as_text().cmp(&y.as_text()),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => Ordering::Equal,
    }
}

impl<T: 'static> VirtualDataGrid<T> {
    /// Appends [`GridFormulaColumn`] definitions as computed [`GridColumn`]s.
    pub(crate) fn apply_formula_columns(&mut self) {
        if self.formula_columns.is_empty() {
            return;
        }
        let formulas = std::mem::take(&mut self.formula_columns);
        let base = std::mem::take(&mut self.columns);
        let mut cols_rc: Rc<Vec<GridColumn<T>>> = Rc::new(base);
        for fc in formulas {
            if fc.id.trim().is_empty() || cols_rc.iter().any(|c| c.id == fc.id) {
                continue;
            }
            let parsed = GridFormula::parse(&fc.expression);
            type FormulaEvalFn<T> = Rc<dyn Fn(&T, usize) -> Result<GridFormulaValue, String>>;
            let evaluator: FormulaEvalFn<T> =
                match parsed.clone() {
                    Ok(formula) => {
                        let base_ref = Rc::clone(&cols_rc);
                        Rc::new(move |row, orig_idx| {
                            eval_formula_row(&formula, &base_ref, row, orig_idx)
                        })
                    }
                    Err(_) => Rc::new(|_, _| Err("#ERROR! invalid formula".into())),
                };
            let ev_text = Rc::clone(&evaluator);
            let ev_num = Rc::clone(&evaluator);
            let ev_render = Rc::clone(&evaluator);
            let decimals = fc.decimals;
            let numeric = fc.numeric;
            let align = fc
                .align
                .unwrap_or(if fc.numeric { GridAlign::Right } else { GridAlign::Left });
            let mut column = GridColumn::new(fc.id.clone(), fc.title.clone())
                .width(fc.width)
                .numeric(numeric)
                .align(align)
                .filterable(fc.filterable)
                .sortable(fc.sortable)
                .cell_text(move |row, orig_idx| match ev_text(row, orig_idx) {
                    Ok(v) => v.display(decimals),
                    Err(_) => "#ERROR!".into(),
                })
                .numeric_value(move |row, orig_idx| {
                    if !numeric {
                        return None;
                    }
                    match ev_num(row, orig_idx).ok()? {
                        GridFormulaValue::Number(n) => Some(n),
                        GridFormulaValue::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
                        _ => None,
                    }
                })
                .render({
                    let ev = Rc::clone(&ev_render);
                    move |row, orig_idx, cell_cx: &UiCtx| -> El {
                        let theme = cell_cx.theme();
                        let evaluated = ev(row, orig_idx);
                        let (shown, is_err) = match &evaluated {
                            Ok(v) => (v.display(decimals), false),
                            Err(_) => ("#ERROR!".to_owned(), true),
                        };
                        let font = if numeric {
                            theme.font_tabular(theme.font_size)
                        } else {
                            theme.font_base()
                        };
                        let color = if is_err { theme.error.base } else { theme.color_text };
                        let t_align = match align {
                            GridAlign::Left => Align::Start,
                            GridAlign::Center => Align::Center,
                            GridAlign::Right => Align::End,
                        };
                        text(shown)
                            .font(font)
                            .color(color)
                            .align(t_align)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0)
                    }
                });
            if fc.sortable {
                let ev_sort = Rc::clone(&evaluator);
                column = column.sorter(move |a, b| {
                    compare_formula_values(&ev_sort(a, 0), &ev_sort(b, 0))
                });
            }
            let mut next = (*cols_rc).clone();
            next.push(column);
            cols_rc = Rc::new(next);
        }
        self.columns = Rc::try_unwrap(cols_rc).unwrap_or_else(|rc| (*rc).clone());
    }
}
