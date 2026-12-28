//! Frame-level keyboard handling: clipboard, undo/redo, 2D cell nav, tree/group Left-Right,
//! edit wake-up (`F2`/`Enter`/direct & IME typing), and row-selection navigation.

use std::rc::Rc;

use rune::{Direction, Key, KeyEvent, KeyHandler};
use rune_headless::table::{TableRowNesting, TreeGridKeyAction, decide_treegrid_key};

use antd_primitives::primitives::SelectionMode;

use crate::data_grid::interact::clipboard::{is_copy_shortcut, perform_copy};
use crate::data_grid::interact::editing::{is_editable_cell, scroll_row_into_view, start_edit_cell, update_cell_selection};
use crate::data_grid::interact::sheet_keys::{
    clear_double_click_arm, is_primary_char, is_space_key, jump_data_boundary, next_cell_in_range,
    perform_fill_down, perform_fill_right, perform_insert_today, scroll_cell_into_view,
    select_entire_column, select_entire_row,
};
use crate::data_grid::interact::notes::{cancel_note_editor, open_note_for_active};
use crate::data_grid::interact::ranges::rect_is_single;
use crate::data_grid::interact::undo_redo::{apply_redo_shared, apply_undo_shared};
use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::query::find::close_find_shared;
use crate::data_grid::range_selection;
use crate::data_grid::types::{GridNavDecision, GridNavigateCellParams};
use crate::data_grid::{GridShared, GridStoreState, is_select_all_shortcut, normalized_cell_range};

fn toggle_tree_or_group_key<T: 'static>(
    shared: &Rc<GridShared<T>>, ev: &KeyEvent, st: &mut GridStoreState,
) -> Option<usize> {
    let total = shared.display.len();
    if total == 0 { return None; }
    let cursor_row = st.row_selection.cursor_id()
        .and_then(|id| shared.display_index_of_row_id(id))
        .or_else(|| st.active_cell.map(|(r, _)| r))
        .unwrap_or(0).min(total - 1);
    let nesting_at = |i: usize| match shared.display.node_at(i) {
        Some(DisplayRowRef::Data { depth, has_children, expanded, .. }) if has_children => TableRowNesting::branch(depth, expanded),
        Some(DisplayRowRef::Data { depth, .. }) => TableRowNesting::leaf(depth),
        Some(DisplayRowRef::Group(g)) => TableRowNesting::branch(g.depth, g.expanded),
        _ => TableRowNesting::leaf(0),
    };
    if shared.tree_parent.is_some() {
        return match decide_treegrid_key(ev, Direction::Ltr, false, cursor_row, total, nesting_at) {
            TreeGridKeyAction::Toggle { row, open } => {
                let key = match shared.display.node_at(row) {
                    Some(DisplayRowRef::Data { orig_idx, .. }) => shared.row_key_at(orig_idx, None).unwrap_or_default(),
                    Some(DisplayRowRef::Group(g)) => g.group_key.clone(),
                    _ => String::new(),
                };
                if !key.is_empty() {
                    if open { st.collapsed_tree.remove(&key); st.expanded_tree.insert(key); }
                    else { st.expanded_tree.remove(&key); st.collapsed_tree.insert(key); }
                    st.cached_projection = None;
                }
                Some(cursor_row)
            }
            TreeGridKeyAction::Move { target } => {
                if let Some(id) = shared.display_row_id(target) { st.row_selection.select_only(id); }
                let col = st.active_cell.map_or(0, |(_, c)| c);
                st.active_cell = Some((target, col));
                if shared.cell_selection { st.set_single_cell_range((target, col), (target, col)); }
                Some(target)
            }
            TreeGridKeyAction::Consume => Some(cursor_row),
            TreeGridKeyAction::Ignored => None,
        };
    }
    if !matches!(ev.key, Key::Left | Key::Right) { return None; }
    let want_open = ev.key == Key::Right;
    if let Some(DisplayRowRef::Group(g)) = shared.display.node_at(cursor_row) {
        if want_open != g.expanded {
            if want_open { st.expanded_groups.remove(&g.group_key); } else { st.expanded_groups.insert(g.group_key.clone()); }
            st.cached_projection = None;
        }
        return Some(cursor_row);
    }
    let group = shared.infinite_group_lookup.as_ref().and_then(|lookup| lookup(cursor_row))?;
    let open = st.server_group_keys.starts_with(&group.path);
    if want_open != open {
        if open { st.server_group_keys.truncate(group.path.len().saturating_sub(1)); } else { st.server_group_keys = group.path.clone(); }
        st.cached_projection = None;
    }
    Some(cursor_row)
}

pub(crate) fn build_grid_key_handler<T: 'static>(shared: Rc<GridShared<T>>, copy_enabled: bool) -> KeyHandler {
    KeyHandler::from_erased(move |mut sa, ev, tx| {
        let (edit_active, row_edit_active, note_open, find_open, active_cell_opt) = shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
                (s.editing.is_some(), s.row_editing.is_some(), s.note_open.is_some(), s.find_bar_open, s.active_cell)
            })
            .unwrap_or((false, false, false, false, None));
        if let Some(suppress) = &shared.suppress_keyboard_event {
            let active_with_id = active_cell_opt.and_then(|(r, c)| shared.columns.get(c).map(|col| (r, col.def.id.as_str())));
            if suppress(ev, active_with_id, edit_active || row_edit_active) {
                return false;
            }
        }
        let plain_esc = ev.key == Key::Escape && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.shift && !ev.mods.alt;
        if edit_active {
            if ev.key == Key::Escape { crate::data_grid::interact::editing::cancel_edit_with_sa(&shared, sa, tx); return true; }
            return false;
        }
        if row_edit_active {
            if ev.key == Key::Escape { crate::data_grid::interact::row_edit::cancel_row_edit_with_sa(&shared, sa, tx); return true; }
            return false;
        }
        if note_open {
            if ev.key == Key::Escape { cancel_note_editor(&shared, tx); return true; }
            return false;
        }
        clear_double_click_arm(&shared);
        if find_open && plain_esc {
            close_find_shared(&shared, true, tx);
            return true;
        }
        let no_sa = !ev.mods.shift && !ev.mods.alt;
        if is_primary_char(ev, 'f') && no_sa {
            shared.update(|st| st.find_bar_open = true);
            tx.focus(format!("{}-find-input", shared.key), false);
            tx.instant();
            return true;
        }
        if copy_enabled && ev.mods.shift && is_primary_char(ev, 'c') {
            let _ = range_selection::perform_copy_with_headers(&shared, true, shared.copy_group_headers, sa.reborrow(), tx);
            return true;
        }
        if shared.notes_enabled && matches!(ev.key, Key::Function(2)) && ev.mods.shift && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt
            && open_note_for_active(&shared, tx)
        {
            return true;
        }
        if copy_enabled && is_copy_shortcut(ev) {
            perform_copy(&shared, sa.reborrow(), tx);
            return true;
        }
        if shared.undo_redo_enabled && !ev.mods.alt {
            if is_primary_char(ev, 'z') && !ev.mods.shift { return apply_undo_shared(&shared, sa, tx); }
            if is_primary_char(ev, 'y') || (is_primary_char(ev, 'z') && ev.mods.shift) { return apply_redo_shared(&shared, sa, tx); }
        }
        if is_primary_char(ev, 'x') && no_sa { range_selection::perform_cut(&shared, sa.reborrow(), tx); tx.instant(); return true; }
        if is_primary_char(ev, 'v') && no_sa { range_selection::perform_paste(&shared, sa.reborrow(), tx); tx.instant(); return true; }
        if shared.cell_selection && no_sa {
            if is_primary_char(ev, 'd') { let _ = perform_fill_down(&shared, sa.reborrow(), tx); return true; }
            if is_primary_char(ev, 'r') { let _ = perform_fill_right(&shared, sa.reborrow(), tx); return true; }
            if is_primary_char(ev, ';') { let _ = perform_insert_today(&shared, sa.reborrow(), tx); return true; }
            if (ev.mods.ctrl || ev.mods.cmd) && is_space_key(ev) { return select_entire_column(&shared, tx); }
        }
        if shared.cell_selection && ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && is_space_key(ev) {
            return select_entire_row(&shared, tx);
        }
        if shared.cell_selection && plain_esc {
            let mut collapsed = false;
            shared.update(|st| {
                if st.cell_ranges.len() > 1 || st.cell_ranges.iter().any(|&r| !rect_is_single(r)) {
                    if let Some((r, c)) = st.active_cell { st.set_single_cell_range((r, c), (r, c)); } else { st.clear_cell_ranges(); }
                    collapsed = true;
                }
            });
            if collapsed { tx.instant(); return true; }
        }
        if shared.cell_selection && matches!(ev.key, Key::Delete | Key::Backspace) && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt {
            range_selection::perform_clear(&shared, sa.reborrow(), tx);
            tx.instant();
            return true;
        }
        let total = shared.display.len();
        if total == 0 { return false; }
        if is_select_all_shortcut(ev) && shared.selectable {
            let candidates = shared.selectable_candidate_ids(shared.select_all_scope);
            let next_state = shared.update_clone(|st| {
                if shared.selection_mode == SelectionMode::Multiple { st.row_selection.set_selected_ids(candidates); }
                else if let Some(first) = candidates.into_iter().next() { st.row_selection.set_selected_ids([first]); }
                if shared.cell_selection && !shared.columns.is_empty() {
                    st.set_single_cell_range((0, 0), (total - 1, shared.columns.len() - 1));
                    st.active_cell.get_or_insert((0, 0));
                } else {
                    st.clear_cell_ranges();
                }
            });
            tx.instant();
            if let Some(cb) = &shared.callbacks.on_selection_change {
                cb(sa, &shared.resolve_selection_snapshot(&next_state), tx);
            }
            return true;
        }

        let (cursor_row, active_col) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
            let r = s.row_selection.cursor_id().and_then(|id| shared.display_index_of_row_id(id)).or(s.active_cell.map(|(r, _)| r)).unwrap_or(0);
            let c = s.active_cell.map_or(0, |(_, c)| c);
            (r, c)
        }).unwrap_or((0, 0));
        let on_tree_col = !shared.cell_selection || active_col == 0;
        let tree_row_allows_key = match shared.display.node_at(cursor_row) {
            Some(DisplayRowRef::Data { has_children, expanded, .. }) if shared.tree_parent.is_some() => {
                if !shared.cell_selection {
                    true
                } else if ev.key == Key::Right {
                    has_children && !expanded
                } else {
                    true
                }
            }
            Some(DisplayRowRef::Group(g)) => {
                !shared.cell_selection || (ev.key == Key::Right && !g.expanded) || (ev.key == Key::Left && g.expanded)
            }
            _ => shared.infinite_group_lookup.as_ref().is_some_and(|l| l(cursor_row).is_some()),
        };
        let on_group_row = on_tree_col && tree_row_allows_key;
        if matches!(ev.key, Key::Left | Key::Right) && !ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && on_group_row {
            let mut moved = None;
            shared.update(|st| moved = toggle_tree_or_group_key(&shared, ev, st));
            if let Some(row) = moved { scroll_row_into_view(&shared, row, tx); tx.instant(); return true; }
        }

        if shared.cell_selection && !ev.mods.alt && !shared.columns.is_empty() {
            let (rows, cols, primary) = (total, shared.columns.len(), ev.mods.ctrl || ev.mods.cmd);
            if ev.key == Key::Tab && !primary {
                let mut moved = None;
                let mut suppressed = false;
                let mut ranges_out = None;
                shared.update(|st| {
                    let (r, c) = st.active_cell.unwrap_or((0, 0));
                    let computed = if st.cell_ranges.len() == 1 && !rect_is_single(st.cell_ranges[0]) {
                        Some(next_cell_in_range(normalized_cell_range(st.cell_ranges[0].0, st.cell_ranges[0].1), (r, c), ev.mods.shift))
                    } else if ev.mods.shift {
                        if c > 0 { Some((r, c - 1)) } else if r > 0 { Some((r - 1, cols - 1)) } else { None }
                    } else if c + 1 < cols { Some((r, c + 1)) } else if r + 1 < rows { Some((r + 1, 0)) } else { None };
                    let target = if let Some(tab_hook) = &shared.tab_to_next_cell {
                        match tab_hook(&GridNavigateCellParams { key: ev.key.clone(), previous_cell: (r, c), next_cell: computed, backwards: ev.mods.shift, editing: false }) {
                            GridNavDecision::Suppress => { suppressed = true; None }
                            GridNavDecision::Redirect(rr, cc) => Some((rr.min(rows - 1), cc.min(cols - 1))),
                            GridNavDecision::Default => computed,
                        }
                    } else { computed };
                    if suppressed { return; }
                    if let Some((nr, nc)) = target {
                        if st.cell_ranges.len() == 1 && !rect_is_single(st.cell_ranges[0]) && shared.tab_to_next_cell.is_none() {
                            st.active_cell = Some((nr, nc));
                        } else {
                            update_cell_selection(st, nr, nc, false, true);
                        }
                        moved = Some((nr, nc));
                        if shared.callbacks.on_cell_selection_changed.is_some() { ranges_out = Some(st.normalized_cell_ranges()); }
                    }
                });
                if suppressed { return true; }
                if let Some((nr, nc)) = moved {
                    scroll_cell_into_view(&shared, nr, nc, tx);
                    if let Some(ranges) = ranges_out && let Some(cb) = &shared.callbacks.on_cell_selection_changed { cb(sa, &ranges, tx); }
                    tx.instant(); return true;
                }
                return false;
            }
            if matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown) {
                let page_rows = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| s.viewport_h)
                    .filter(|&vh| vh > shared.row_height)
                    .map_or(10usize, |vh| ((vh / shared.row_height.max(1.0)).floor() as usize).max(1));
                let mut moved = None;
                let mut suppressed = false;
                let mut ranges_out = None;
                shared.update(|st| {
                    let (r, c) = st.active_cell.unwrap_or((0, 0));
                    let (mut nr, mut nc) = match ev.key {
                        Key::Left | Key::Right | Key::Up | Key::Down if primary => jump_data_boundary(&shared, r, c, ev.key.clone()),
                        Key::Home if primary => (0, 0),
                        Key::End if primary => (rows - 1, cols - 1),
                        Key::PageUp => (r.saturating_sub(page_rows), c),
                        Key::PageDown => ((r + page_rows).min(rows - 1), c),
                        Key::Left => (r, c.saturating_sub(1)),
                        Key::Right => (r, (c + 1).min(cols - 1)),
                        Key::Up => (r.saturating_sub(1), c),
                        Key::Down => ((r + 1).min(rows - 1), c),
                        Key::Home => (r, 0),
                        Key::End => (r, cols - 1),
                        _ => (r, c),
                    };
                    if let Some(nav_hook) = &shared.navigate_to_next_cell {
                        match nav_hook(&GridNavigateCellParams { key: ev.key.clone(), previous_cell: (r, c), next_cell: Some((nr, nc)), backwards: ev.mods.shift, editing: false }) {
                            GridNavDecision::Suppress => { suppressed = true; return; }
                            GridNavDecision::Redirect(rr, cc) => { nr = rr.min(rows - 1); nc = cc.min(cols - 1); }
                            GridNavDecision::Default => {}
                        }
                    }
                    update_cell_selection(st, nr, nc, ev.mods.shift, true);
                    moved = Some((nr, nc));
                    if shared.callbacks.on_cell_selection_changed.is_some() { ranges_out = Some(st.normalized_cell_ranges()); }
                });
                if suppressed { return true; }
                if let Some((nr, nc)) = moved { scroll_cell_into_view(&shared, nr, nc, tx); }
                if let Some(ranges) = ranges_out && let Some(cb) = &shared.callbacks.on_cell_selection_changed { cb(sa, &ranges, tx); }
                tx.instant();
                return true;
            }
        }

        if shared.cell_selection {
            let active = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
                s.active_cell.or_else(|| s.row_selection.cursor_id().and_then(|id| shared.display_index_of_row_id(id)).map(|r| (r, 0)))
            }).flatten();
            if let Some((r, c)) = active {
                if matches!(ev.key, Key::Function(2)) || (ev.key == Key::Enter && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt) {
                    let col_idx = if shared.columns.get(c).is_some_and(|col| col.def.is_editable()) { Some(c) }
                        else { (0..shared.columns.len()).find(|&ci| is_editable_cell(&shared, r, ci)) };
                    if let Some(ci) = col_idx { start_edit_cell(&shared, r, ci, None, sa.reborrow(), tx); return true; }
                }
                if let Key::Text(ref t) = ev.key && !t.is_empty() && !t.chars().any(char::is_control)
                    && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt && is_editable_cell(&shared, r, c)
                {
                    start_edit_cell(&shared, r, c, Some(t), sa.reborrow(), tx);
                    return true;
                }
            }
        }

        if !shared.selectable { return false; }
        let ordered_ids = shared.ordered_visible_row_ids();
        if ordered_ids.is_empty() { return false; }
        let disabled_ids = shared.disabled_row_ids();
        let next_enabled = |cur: Option<usize>, delta: isize| -> Option<usize> {
            let mut idx = cur.map_or(if delta >= 0 { -1 } else { ordered_ids.len() as isize }, |c| c as isize);
            loop {
                idx += delta.signum();
                if idx < 0 || idx >= ordered_ids.len() as isize { return None; }
                if !disabled_ids.contains(&ordered_ids[idx as usize]) { return Some(idx as usize); }
            }
        };
        let (mut handled, mut sel_changed, mut focused_row) = (false, false, None);
        let next_state = shared.update_clone(|st| {
            let cur_pos = st.row_selection.cursor_id().and_then(|id| ordered_ids.iter().position(|x| x == id));
            let target_pos = match ev.key {
                Key::Down => next_enabled(cur_pos, 1),
                Key::Up => next_enabled(cur_pos, -1),
                Key::Home => ordered_ids.iter().position(|id| !disabled_ids.contains(id)),
                Key::End => ordered_ids.iter().rposition(|id| !disabled_ids.contains(id)),
                Key::PageDown => (0..=cur_pos.unwrap_or(0).saturating_add(10).min(ordered_ids.len() - 1)).rev().find(|&i| !disabled_ids.contains(&ordered_ids[i])),
                Key::PageUp => (cur_pos.unwrap_or(0).saturating_sub(10)..ordered_ids.len()).find(|&i| !disabled_ids.contains(&ordered_ids[i])),
                _ => None,
            };
            if let Some(pos) = target_pos {
                let target_id = ordered_ids[pos].clone();
                sel_changed = st.row_selection.click(&target_id, ev.mods.ctrl || ev.mods.cmd, ev.mods.shift, &ordered_ids, &disabled_ids);
                if let Some(di) = shared.display_index_of_row_id(&target_id) {
                    focused_row = Some(di);
                    if shared.cell_selection { update_cell_selection(st, di, st.active_cell.map_or(0, |(_, c)| c), ev.mods.shift, true); }
                }
                handled = true;
            } else if matches!(&ev.key, Key::Text(t) if t == " ") && !ev.mods.shift && let Some(pos) = cur_pos {
                let target_id = ordered_ids[pos].clone();
                sel_changed = st.row_selection.toggle_checkbox(&target_id, &[], shared.group_selects, &disabled_ids);
                focused_row = shared.display_index_of_row_id(&target_id);
                handled = true;
            }
        });
        if !handled { return false; }
        if let Some(row_idx) = focused_row { scroll_row_into_view(&shared, row_idx, tx); }
        if sel_changed && let Some(cb) = &shared.callbacks.on_selection_change {
            cb(sa, &shared.resolve_selection_snapshot(&next_state), tx);
        }
        true
    })
}
