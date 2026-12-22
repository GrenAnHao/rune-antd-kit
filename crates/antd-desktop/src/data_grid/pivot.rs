//! AG Grid Enterprise Pivot subset: transforms typed source rows into a pivot result
//! (sorted row groups, sorted pivot columns, per-column aggregations, optional grand total row)
//! and generates [`GridColumn`] / [`GridColumnGroup`] / [`GridPivotRow`] definitions ready to feed
//! into [`VirtualDataGrid`](super::VirtualDataGrid).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use super::column::{GridColumn, GridColumnGroup};
use super::row_model::GridAggFunc;
use super::GridAlign;

/// Row-grouping dimension extracted from a source row into a string label.
pub struct GridPivotField<T: 'static> {
    pub id: String,
    pub title: String,
    pub extract: Rc<dyn Fn(&T) -> String>,
    pub width: f32,
}

impl<T: 'static> GridPivotField<T> {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        extract: impl Fn(&T) -> String + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            extract: Rc::new(extract),
            width: 110.0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }
}

/// Value measure + aggregation for a pivot table.
pub struct GridPivotValue<T: 'static> {
    pub id: String,
    pub title: String,
    pub extract: Rc<dyn Fn(&T) -> Option<f64>>,
    pub agg: GridAggFunc,
    pub width: f32,
    pub decimals: Option<usize>,
}

impl<T: 'static> GridPivotValue<T> {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        extract: impl Fn(&T) -> Option<f64> + 'static,
        agg: GridAggFunc,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            extract: Rc::new(extract),
            agg,
            width: 110.0,
            decimals: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }
}

/// Pivot configuration builder (row fields, optional pivot column field, value measures).
pub struct GridPivotSpec<T: 'static> {
    pub row_fields: Vec<GridPivotField<T>>,
    pub pivot_field: Option<GridPivotField<T>>,
    pub values: Vec<GridPivotValue<T>>,
    pub filter: Option<Rc<dyn Fn(&T) -> bool>>,
    pub include_totals: bool,
}

impl<T: 'static> GridPivotSpec<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn row_field(
        mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        extract: impl Fn(&T) -> String + 'static,
    ) -> Self {
        self.row_fields.push(GridPivotField::new(id, title, extract));
        self
    }

    pub fn row_field_def(mut self, field: GridPivotField<T>) -> Self {
        self.row_fields.push(field);
        self
    }

    pub fn pivot_field(
        mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        extract: impl Fn(&T) -> String + 'static,
    ) -> Self {
        self.pivot_field = Some(GridPivotField::new(id, title, extract));
        self
    }

    pub fn pivot_field_def(mut self, field: GridPivotField<T>) -> Self {
        self.pivot_field = Some(field);
        self
    }

    pub fn value(mut self, value: GridPivotValue<T>) -> Self {
        self.values.push(value);
        self
    }

    pub fn filter(mut self, f: impl Fn(&T) -> bool + 'static) -> Self {
        self.filter = Some(Rc::new(f));
        self
    }

    pub fn totals(mut self, include: bool) -> Self {
        self.include_totals = include;
        self
    }
}

impl<T: 'static> Default for GridPivotSpec<T> {
    fn default() -> Self {
        Self {
            row_fields: Vec::new(),
            pivot_field: None,
            values: Vec::new(),
            filter: None,
            include_totals: false,
        }
    }
}

/// One materialized pivot row with string row labels and numeric aggregated values by column ID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridPivotRow {
    pub id: String,
    pub row_values: Vec<String>,
    pub values: HashMap<String, f64>,
    pub is_total_row: bool,
}

/// Ready-to-render pivot result: rows + generated leaf columns + optional pivot column groups.
pub struct GridPivotResult {
    pub rows: Vec<GridPivotRow>,
    pub columns: Vec<GridColumn<GridPivotRow>>,
    pub column_groups: Vec<GridColumnGroup>,
    pub pivot_keys: Vec<String>,
    pub value_columns: Vec<String>,
}

fn unique_pivot_column_id<T: 'static>(
    desired: &str,
    seed: usize,
    columns: &[GridColumn<T>],
) -> String {
    if !desired.is_empty() && columns.iter().all(|c| c.id != desired) {
        return desired.to_owned();
    }
    let mut n = seed;
    loop {
        let candidate = format!("{desired}_{n}");
        if columns.iter().all(|c| c.id != candidate) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

/// Builds a pivot result from `spec` over `data`.
pub fn build_pivot<T: 'static>(spec: &GridPivotSpec<T>, data: &[T]) -> GridPivotResult {
    // row_values -> pivot_key -> value_id -> series
    type CellSeries = BTreeMap<String, BTreeMap<String, Vec<f64>>>;
    let mut grouped: BTreeMap<Vec<String>, CellSeries> = BTreeMap::new();
    let mut global: BTreeMap<String, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
    let mut pivot_key_set: BTreeSet<String> = BTreeSet::new();
    let pivot_enabled = spec.pivot_field.is_some();
    let mut any_data = false;

    for item in data {
        if let Some(filter) = &spec.filter
            && !filter(item)
        {
            continue;
        }
        any_data = true;
        let row_vals: Vec<String> = spec.row_fields.iter().map(|f| (f.extract)(item)).collect();
        let pk = spec
            .pivot_field
            .as_ref()
            .map(|f| (f.extract)(item))
            .unwrap_or_default();
        if pivot_enabled {
            pivot_key_set.insert(pk.clone());
        }
        let row_entry = grouped.entry(row_vals).or_default();
        let pk_entry = row_entry.entry(pk.clone()).or_default();
        let global_pk = global.entry(pk.clone()).or_default();
        for val in &spec.values {
            if let Some(n) = (val.extract)(item)
                && n.is_finite()
            {
                pk_entry.entry(val.id.clone()).or_default().push(n);
                global_pk.entry(val.id.clone()).or_default().push(n);
            }
        }
    }

    let pivot_keys: Vec<String> = if pivot_enabled {
        pivot_key_set.into_iter().collect()
    } else {
        vec![String::new()]
    };

    let mut columns: Vec<GridColumn<GridPivotRow>> = Vec::new();
    for (ri, field) in spec.row_fields.iter().enumerate() {
        let idx = ri;
        let col_id = unique_pivot_column_id(&field.id, ri, &columns);
        columns.push(
            GridColumn::text(col_id, field.title.clone(), move |r: &GridPivotRow| {
                r.row_values.get(idx).cloned().unwrap_or_default()
            })
            .width(field.width),
        );
    }

    let mut value_columns: Vec<String> = Vec::new();
    let mut value_column_ids: Vec<Vec<String>> = Vec::with_capacity(pivot_keys.len());
    let mut column_groups: Vec<GridColumnGroup> = Vec::new();
    for (pi, pk) in pivot_keys.iter().enumerate() {
        let mut group_ids: Vec<String> = Vec::new();
        let mut ids_for_pk: Vec<String> = Vec::with_capacity(spec.values.len());
        for (vi, val) in spec.values.iter().enumerate() {
            let col_id =
                unique_pivot_column_id(&format!("pv_{vi}_{pi}"), 1, &columns);
            ids_for_pk.push(col_id.clone());
            value_columns.push(col_id.clone());
            if pivot_enabled {
                group_ids.push(col_id.clone());
            }
            let decimals = val.decimals;
            let value_text_id = col_id.clone();
            let value_num_id = col_id.clone();
            let value_sort_id = col_id.clone();
            let col = GridColumn::new(col_id, val.title.clone())
                .width(val.width)
                .numeric(true)
                .align(GridAlign::Right)
                .cell_text(move |row: &GridPivotRow, _| {
                    row.values.get(&value_text_id).map_or_else(String::new, |v| {
                        if !v.is_finite() {
                            "#NUM!".into()
                        } else if let Some(d) = decimals {
                            format!("{v:.d$}")
                        } else {
                            super::row_model::format_number(*v, 1e-6, 2)
                        }
                    })
                })
                .numeric_value(move |row: &GridPivotRow, _| row.values.get(&value_num_id).copied())
                .sorter(move |a: &GridPivotRow, b: &GridPivotRow| {
                    match (
                        a.values.get(&value_sort_id).copied(),
                        b.values.get(&value_sort_id).copied(),
                    ) {
                        (Some(x), Some(y)) => x.total_cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                });
            columns.push(col);
        }
        value_column_ids.push(ids_for_pk);
        if pivot_enabled && !group_ids.is_empty() {
            column_groups.push(
                GridColumnGroup::new(format!("pivot_group_{pi}"), pk.clone()).columns(group_ids),
            );
        }
    }

    let mut rows: Vec<GridPivotRow> = Vec::with_capacity(grouped.len() + 1);
    for (ri, (row_vals, by_pk)) in grouped.into_iter().enumerate() {
        let mut values: HashMap<String, f64> = HashMap::new();
        for (pi, pk) in pivot_keys.iter().enumerate() {
            for (vi, val) in spec.values.iter().enumerate() {
                if let Some(series) = by_pk.get(pk).and_then(|m| m.get(&val.id))
                    && let Some(agg) = val.agg.compute(series)
                {
                    values.insert(value_column_ids[pi][vi].clone(), agg);
                }
            }
        }
        rows.push(GridPivotRow {
            id: format!("pivot-{ri}"),
            row_values: row_vals,
            values,
            is_total_row: false,
        });
    }
    if spec.include_totals && any_data && !spec.row_fields.is_empty() {
        let mut values: HashMap<String, f64> = HashMap::new();
        for (pi, pk) in pivot_keys.iter().enumerate() {
            for (vi, val) in spec.values.iter().enumerate() {
                if let Some(series) = global.get(pk).and_then(|m| m.get(&val.id))
                    && let Some(agg) = val.agg.compute(series)
                {
                    values.insert(value_column_ids[pi][vi].clone(), agg);
                }
            }
        }
        rows.push(GridPivotRow {
            id: "pivot-total".into(),
            row_values: vec!["Total".into(); spec.row_fields.len()],
            values,
            is_total_row: true,
        });
    }

    GridPivotResult { rows, columns, column_groups, pivot_keys, value_columns }
}
