//! System row cells: drag handle (`draggable_rows`) and tri-state checkbox (`show_checkbox_col`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{Color, Cursor, El, TxHandler, col, el, row};

use antd_primitives::context::UiCtx;

use crate::data_grid::interact::selection::CheckTriState;
use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::{GridPalette, GridShared, GridStoreState};
use crate::inline_controls::{InlineCheckState, InlineCheckboxSpec, build_inline_checkbox};

pub(in crate::data_grid) fn build_drag_handle_cell<T: 'static>(
    _cx: &UiCtx, shared: &Rc<GridShared<T>>, display_idx: usize, row_h: f32, bg: Color, palette: &GridPalette,
) -> El {
    let mut bars = col().gap(2.0).items_center();
    for _ in 0..3 { bars = bars.child(el().w(8.0).h(1.5).radius(0.75).fill(palette.border_color).inert()); }
    row().key(format!("{}-drag-{display_idx}", shared.key)).w(26.0).h(row_h).shrink_by(0.0)
        .center().fill(bg).cursor(Cursor::Grab).child(bars).on_press(TxHandler::from_erased(|_, _| {}))
}

fn tree_descendant_ids<T: 'static>(shared: &GridShared<T>, display_idx: usize) -> Vec<String> {
    use crate::data_grid::interact::selection::GridGroupSelects;
    if shared.group_selects == GridGroupSelects::SelfOnly { return Vec::new(); }
    if shared.group_selects == GridGroupSelects::FilteredDescendants {
        let Some(DisplayRowRef::Data { depth: base_depth, .. }) = shared.display.node_at(display_idx) else { return Vec::new(); };
        let mut out = Vec::new();
        for i in (display_idx + 1)..shared.display.len() {
            match shared.display.node_at(i) {
                Some(DisplayRowRef::Data { depth, orig_idx, .. }) if depth > base_depth => {
                    if let Some(id) = shared.row_key_at(orig_idx, None) { out.push(id); }
                }
                _ => break,
            }
        }
        return out;
    }
    let (Some(tree_fn), Some(root_orig)) = (&shared.tree_parent, shared.display.data_orig_index(display_idx)) else {
        return Vec::new();
    };
    let map = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        st.tree_descendants_cache.as_ref().filter(|(h, _)| *h == shared.data_identity_hash).map(|(_, m)| Rc::clone(m))
    }).flatten().unwrap_or_else(|| {
        let mut children: HashMap<usize, Vec<usize>> = HashMap::new();
        for i in 0..shared.rows.len() {
            if let Some((p, _)) = shared.rows.with_row(i, |r| tree_fn(r, i)).flatten() && p != i {
                children.entry(p).or_default().push(i);
            }
        }
        let rc = Rc::new(children);
        let (h, save) = (shared.data_identity_hash, Rc::clone(&rc));
        shared.update_silent(|st| st.tree_descendants_cache = Some((h, save)));
        rc
    });
    let (mut out, mut stack, mut seen) = (Vec::new(), vec![root_orig], HashSet::from([root_orig]));
    while let Some(cur) = stack.pop() {
        if let Some(ch) = map.get(&cur) {
            for &c in ch {
                if seen.insert(c) {
                    if let Some(id) = shared.row_key_at(c, None) { out.push(id); }
                    stack.push(c);
                }
            }
        }
    }
    out
}

fn disabled_in_ids<T: 'static>(shared: &GridShared<T>, st: &GridStoreState, ids: &[String]) -> HashSet<String> {
    let mut d = HashSet::new();
    let Some(pred) = &shared.is_row_disabled else { return d; };
    let map = st.id_to_orig_cache.as_ref().filter(|(h, _)| *h == shared.data_identity_hash).map(|(_, m)| Rc::clone(m));
    for id in ids {
        let orig = map.as_ref().and_then(|m| m.get(id).copied()).or_else(|| shared.display_index_of_row_id(id).and_then(|di| shared.display.data_orig_index(di)));
        if let Some(orig) = orig && shared.rows.with_row(orig, |r| pred(r, orig)).unwrap_or(false) {
            d.insert(id.clone());
        }
    }
    d
}

pub(in crate::data_grid) fn build_row_checkbox_cell<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, display_idx: usize, is_selected: bool, is_disabled: bool, row_h: f32,
) -> El {
    let sh = Rc::clone(shared);
    let state = if shared.group_selects != crate::data_grid::interact::selection::GridGroupSelects::SelfOnly
        && shared.tree_parent.is_some()
        && let Some(row_id) = shared.display_row_id(display_idx)
        && let Some(tri) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            let desc = tree_descendant_ids(shared, display_idx);
            if desc.is_empty() { return None; }
            let disabled = disabled_in_ids(shared, st, &desc);
            let selectable: Vec<String> = if disabled.is_empty() { desc } else { desc.into_iter().filter(|id| !disabled.contains(id)).collect() };
            (!selectable.is_empty()).then(|| st.row_selection.tri_state_for(Some(&row_id), &selectable))
        }).flatten()
    {
        match tri {
            CheckTriState::Unchecked => InlineCheckState::Unchecked,
            CheckTriState::Indeterminate => InlineCheckState::Indeterminate,
            CheckTriState::Checked => InlineCheckState::Checked,
        }
    } else if is_selected { InlineCheckState::Checked } else { InlineCheckState::Unchecked };

    let on_press = (!is_disabled).then(|| TxHandler::from_erased(move |sa, tx| {
        if display_idx >= sh.display.len() || sh.is_display_row_disabled(display_idx) { return; }
        let Some(row_id) = sh.display_row_id(display_idx) else { return };
        let mods = tx.mods();
        let ordered_ids = if mods.shift { sh.ordered_visible_row_ids() } else { Vec::new() };
        let descendants = if !mods.shift { tree_descendant_ids(&sh, display_idx) } else { Vec::new() };
        let disabled_ids = if sh.is_row_disabled.is_none() { HashSet::new() }
            else if mods.shift { sh.disabled_row_ids() }
            else if !descendants.is_empty() {
                sh.store.get::<GridStoreState>(&sh.scope, &sh.key).map_or_else(HashSet::new, |st| disabled_in_ids(&sh, &st, &descendants))
            } else { HashSet::new() };
        let mut changed = false;
        let next_state = sh.update_clone(|st| {
            changed = if mods.shift {
                st.row_selection.click(&row_id, mods.ctrl || mods.cmd, true, &ordered_ids, &disabled_ids)
            } else {
                st.row_selection.toggle_checkbox(&row_id, &descendants, sh.group_selects, &disabled_ids)
            };
        });
        if changed && let Some(cb) = &sh.callbacks.on_selection_change {
            cb(sa, &sh.resolve_selection_snapshot(&next_state), tx);
        }
    }));
    row().key(format!("{}-cbc-{display_idx}", shared.key)).w(34.0).h(row_h).shrink_by(0.0).center()
        .child(build_inline_checkbox(cx, InlineCheckboxSpec {
            key: format!("{}-cb-{display_idx}", shared.key),
            label: format!("row {display_idx}"),
            state, disabled: is_disabled, dense: true, on_press,
        }))
}
