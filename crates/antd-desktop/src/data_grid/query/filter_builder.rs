//! Visual nested `AND / OR / NOT` advanced filter query builder bidirectionally synchronized
//! with the `advanced_filter` text expression string via [`filter_expr::parse_builder_tree`].

use std::rc::Rc;

use rune::{El, TextEdit, TxHandler, col, row, text};

use antd_primitives::context::UiCtx;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::data_grid::query::filter_expr::{GridFilterLogic, parse_builder_tree};
use crate::data_grid::query::floating_filter::build_state_text_input;
use crate::data_grid::{GridShared, GridStoreState};
use crate::locale::DataGridLocale;

/// Comparison operators exposed in the Visual Advanced Filter Builder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilterBuilderOp {
    #[default]
    Contains,
    StartsWith,
    EndsWith,
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    IsBlank,
    IsNotBlank,
}

impl FilterBuilderOp {
    pub const ALL: &'static [Self] = &[
        Self::Contains, Self::StartsWith, Self::EndsWith, Self::Eq, Self::Ne,
        Self::Gt, Self::Ge, Self::Lt, Self::Le, Self::IsBlank, Self::IsNotBlank,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Contains => "CONTAINS",
            Self::StartsWith => "STARTS WITH",
            Self::EndsWith => "ENDS WITH",
            Self::Eq => "=",
            Self::Ne => "!=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::IsBlank => "IS BLANK",
            Self::IsNotBlank => "IS NOT BLANK",
        }
    }

    pub fn next(self) -> Self {
        let pos = Self::ALL.iter().position(|&o| o == self).unwrap_or(0);
        Self::ALL[(pos + 1) % Self::ALL.len()]
    }

    pub fn needs_value(self) -> bool {
        !matches!(self, Self::IsBlank | Self::IsNotBlank)
    }
}

/// One node in the visual nested query tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterBuilderNode {
    Rule { column: String, op: FilterBuilderOp, value: String },
    Group { logic: GridFilterLogic, negated: bool, children: Vec<FilterBuilderNode> },
}

impl FilterBuilderNode {
    pub fn empty_group() -> Self {
        Self::Group { logic: GridFilterLogic::And, negated: false, children: Vec::new() }
    }

    /// Serializes this visual query tree back into an `AdvancedFilterExpr` string.
    pub fn to_expression(&self) -> String {
        match self {
            Self::Rule { column, op, value } => {
                if column.trim().is_empty() { return String::new(); }
                let col_tok = format!("[{}]", column.trim());
                if !op.needs_value() { return format!("{col_tok} {}", op.label()); }
                let v = value.trim();
                if v.is_empty() { return String::new(); }
                let val_tok = if v.parse::<f64>().is_ok() {
                    v.to_owned()
                } else {
                    format!("\"{}\"", v.replace('"', "\\\""))
                };
                format!("{col_tok} {} {val_tok}", op.label())
            }
            Self::Group { logic, negated, children } => {
                let parts: Vec<String> = children.iter().map(Self::to_expression).filter(|s| !s.is_empty()).collect();
                if parts.is_empty() { return String::new(); }
                let joiner = match logic { GridFilterLogic::And => " AND ", GridFilterLogic::Or => " OR " };
                let body = if parts.len() == 1 { parts[0].clone() } else { format!("({})", parts.join(joiner)) };
                if *negated { format!("NOT {body}") } else { body }
            }
        }
    }

    /// Parses an `AdvancedFilterExpr` string into a visual builder tree via the shared AST parser.
    pub fn from_expression(expr: &str) -> Self {
        parse_builder_tree(expr).ok().flatten().unwrap_or_else(Self::empty_group)
    }
}

fn apply_group_expr<T: 'static>(
    shared: &GridShared<T>,
    logic: GridFilterLogic,
    negated: bool,
    children: Vec<FilterBuilderNode>,
    tx: &mut rune::Tx,
) {
    let expr = FilterBuilderNode::Group { logic, negated, children }.to_expression();
    shared.update(|st| {
        st.advanced_filter = expr.clone();
        st.cached_projection = None;
    });
    tx.instant();
}

/// Renders the compact interactive visual query builder inside the Filters tool panel.
pub(crate) fn build_visual_filter_builder<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let col_ids: Vec<String> = shared.all_columns.iter().map(|c| c.id.clone()).collect();
    let (logic, negated, children) = match FilterBuilderNode::from_expression(&state.advanced_filter) {
        FilterBuilderNode::Group { logic, negated, children } => (logic, negated, children),
        other => (GridFilterLogic::And, false, vec![other]),
    };

    let mini_btn = |key: String, label: String, disabled: bool, on_press: TxHandler| {
        DesktopActionButton::new(label)
            .key(key)
            .size(ComponentSize::Small)
            .disabled(disabled)
            .on_press_handler(on_press)
            .build(cx)
    };

    let (sh_l, ch_l) = (Rc::clone(shared), children.clone());
    let next_logic = match logic { GridFilterLogic::And => GridFilterLogic::Or, GridFilterLogic::Or => GridFilterLogic::And };
    let logic_btn = mini_btn(
        format!("{}-fb-logic", shared.key),
        match logic { GridFilterLogic::And => "AND", GridFilterLogic::Or => "OR" }.into(),
        false,
        TxHandler::from_erased(move |_, tx| apply_group_expr(&sh_l, next_logic, negated, ch_l.clone(), tx)),
    );

    let (sh_n, ch_n) = (Rc::clone(shared), children.clone());
    let not_btn = mini_btn(
        format!("{}-fb-not", shared.key),
        if negated { "NOT ✓" } else { "NOT" }.into(),
        false,
        TxHandler::from_erased(move |_, tx| apply_group_expr(&sh_n, logic, !negated, ch_n.clone(), tx)),
    );

    let default_col = col_ids.first().cloned().unwrap_or_default();
    let (sh_a, def_c) = (Rc::clone(shared), default_col.clone());
    let add_btn = mini_btn(
        format!("{}-fb-add", shared.key),
        dl.filter_builder_add_rule.clone(),
        default_col.is_empty(),
        TxHandler::from_erased(move |_, tx| {
            let cur_expr = sh_a.store.get::<GridStoreState>(&sh_a.scope, &sh_a.key).map(|s| s.advanced_filter).unwrap_or_default();
            let mut cur = FilterBuilderNode::from_expression(&cur_expr);
            if let FilterBuilderNode::Group { children, .. } = &mut cur {
                children.push(FilterBuilderNode::Rule {
                    column: def_c.clone(),
                    op: FilterBuilderOp::IsNotBlank,
                    value: String::new(),
                });
            }
            let expr = cur.to_expression();
            sh_a.update(|st| { st.advanced_filter = expr.clone(); st.cached_projection = None; });
            tx.instant();
        }),
    );

    let mut box_el = col().key(format!("{}-fb-root", shared.key)).w_full().gap(4.0).child(
        row().w_full().gap(4.0).center_y()
            .child(text(dl.filter_builder_title.clone()).font(theme.font_sm()).color(theme.color_text_secondary).grow(1.0).min_w(0.0))
            .child(logic_btn)
            .child(not_btn)
            .child(add_btn),
    );

    for (idx, child) in children.iter().enumerate() {
        let FilterBuilderNode::Rule { column, op, value } = child else { continue };
        let (sh_c, cols_c, ch_c) = (Rc::clone(shared), col_ids.clone(), children.clone());
        let col_btn = mini_btn(format!("{}-fb-col-{idx}", shared.key), column.clone(), false, TxHandler::from_erased(move |_, tx| {
            let mut next = ch_c.clone();
            if let Some(FilterBuilderNode::Rule { column, .. }) = next.get_mut(idx) && !cols_c.is_empty() {
                let p = cols_c.iter().position(|c| c == column).unwrap_or(0);
                *column = cols_c[(p + 1) % cols_c.len()].clone();
            }
            apply_group_expr(&sh_c, logic, negated, next, tx);
        }));

        let (sh_o, ch_o) = (Rc::clone(shared), children.clone());
        let op_btn = mini_btn(format!("{}-fb-op-{idx}", shared.key), op.label().into(), false, TxHandler::from_erased(move |_, tx| {
            let mut next = ch_o.clone();
            if let Some(FilterBuilderNode::Rule { op, .. }) = next.get_mut(idx) { *op = op.next(); }
            apply_group_expr(&sh_o, logic, negated, next, tx);
        }));

        let (sh_r, ch_r) = (Rc::clone(shared), children.clone());
        let rm_btn = mini_btn(format!("{}-fb-rm-{idx}", shared.key), "×".into(), false, TxHandler::from_erased(move |_, tx| {
            let mut next = ch_r.clone();
            if idx < next.len() { next.remove(idx); }
            apply_group_expr(&sh_r, logic, negated, next, tx);
        }));

        let mut rule_row = row().key(format!("{}-fb-rule-{idx}", shared.key)).w_full().gap(3.0).center_y().child(col_btn).child(op_btn);
        if op.needs_value() {
            let draft = TextEdit::new(value);
            let (ch_v, ch_cl) = (children.clone(), children.clone());
            let val_input = build_state_text_input(
                cx, shared, &draft,
                format!("{}-fb-val-chrome-{idx}", shared.key),
                format!("{}-fb-val-{idx}", shared.key),
                format!("{}-fb-val-clear-{idx}", shared.key),
                dl.floating_filter_placeholder.clone(), dl.clear_filters.clone(), 22.0, false,
                move |st, ev| {
                    let cur = match ch_v.get(idx) { Some(FilterBuilderNode::Rule { value, .. }) => value.as_str(), _ => "" };
                    let mut ed = TextEdit::new(cur);
                    ed.set_return_inserts_newline(false);
                    let _ = ed.key(ev, None);
                    let mut next = ch_v.clone();
                    if let Some(FilterBuilderNode::Rule { value, .. }) = next.get_mut(idx) { *value = ed.text.clone(); }
                    let expr = FilterBuilderNode::Group { logic, negated, children: next }.to_expression();
                    if expr != st.advanced_filter { st.advanced_filter = expr; st.cached_projection = None; true } else { false }
                },
                move |st| {
                    let mut next = ch_cl.clone();
                    if idx < next.len() { next.remove(idx); }
                    st.advanced_filter = FilterBuilderNode::Group { logic, negated, children: next }.to_expression();
                    st.cached_projection = None;
                },
            );
            rule_row = rule_row.child(row().grow(1.0).min_w(0.0).child(val_input));
        }
        box_el = box_el.child(rule_row.child(rm_btn));
    }
    box_el
}
