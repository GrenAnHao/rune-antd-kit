//! Frame-level keyboard handling for `VirtualDataGrid`: clipboard shortcuts, 2D cell navigation,
//! tree/group Left-Right navigation, edit wake-up (`F2`/`Enter`/direct typing), and selection keys.

use std::rc::Rc;

use rune::{Direction, Key, KeyHandler};

use rune_headless::table::{TableRowNesting, TreeGridKeyAction, decide_treegrid_key};

use antd_primitives::primitives::{SelectionKeyOutcome, SelectionMode};

use super::editing::{
    cancel_edit_now, is_editable_cell, scroll_row_into_view, start_edit_cell, update_cell_selection,
};
use super::range_selection;
use super::row_model::DisplayRowRef;
use super::{
    GridShared, GridStoreState, is_select_all_shortcut, selected_indices_after_sync,
    };
fn is_primary_shortcut(ev: &rune::KeyEvent, ch: char) -> bool {
    super::excel_keys::is_primary_char(ev, ch)
}
pub(super) fn is_primary_shortcut_pub(ev: &rune::KeyEvent, ch: char) -> bool {
    is_primary_shortcut(ev, ch)
}

fn toggle_tree_or_group_key<T: 'static>(
    shared: &Rc<GridShared<T>>,
    ev: &rune::KeyEvent,
    st: &mut GridStoreState,
) -> Option<usize> {
    let total = shared.display.len();
    if total == 0 {
        return None;
    }
    let cursor_row = st
        .selection
        .cursor()
        .or_else(|| st.active_cell.map(|(r, _)| r))
        .unwrap_or(0)
        .min(total - 1);
    let nesting_at = |i: usize| -> TableRowNesting {
        match shared.display.node_at(i) {
            Some(DisplayRowRef::Data { depth, has_children, expanded, .. }) if has_children => {
                TableRowNesting::branch(depth, expanded)
            }
            Some(DisplayRowRef::Data { depth, .. }) => TableRowNesting::leaf(depth),
            Some(DisplayRowRef::Group(g)) => {
                TableRowNesting::branch(g.depth, g.expanded)
            }
            _ => TableRowNesting::leaf(0),
        }
    };
    if shared.tree_parent.is_some() {
        match decide_treegrid_key(ev, Direction::Ltr, false, cursor_row, total, nesting_at) {
            TreeGridKeyAction::Toggle { row, open } => {
                if let Some(node) = shared.display.node_at(row) {
                    let key = match node {
                        DisplayRowRef::Data { orig_idx, .. } => shared
                            .row_key_at(orig_idx, None)
                            .unwrap_or_default(),
                        DisplayRowRef::Group(g) => g.group_key.clone(),
                        DisplayRowRef::Detail { .. }
                        | DisplayRowRef::GroupFooter(_)
                        | DisplayRowRef::GrandTotal(_) => String::new(),
                    };
                    if !key.is_empty() {
                        if open {
                            st.collapsed_tree.remove(&key);
                            st.expanded_tree.insert(key);
                        } else {
                            st.expanded_tree.remove(&key);
                            st.collapsed_tree.insert(key);
                        }
                        st.cached_projection = None;
                    }
                }
                Some(cursor_row)
            }
            TreeGridKeyAction::Move { target } => {
                st.selection.select_only(target);
                let col = st.active_cell.map_or(0, |(_, c)| c);
                st.active_cell = Some((target, col));
                if shared.cell_selection {
                    st.set_single_cell_range((target, col), (target, col));
                }
                Some(target)
            }
            TreeGridKeyAction::Consume => Some(cursor_row),
            TreeGridKeyAction::Ignored => None,
        }
    } else {
        let Some(DisplayRowRef::Group(g)) = shared.display.node_at(cursor_row) else {
            let Some(group) = shared.infinite_group_lookup.as_ref().and_then(|lookup| lookup(cursor_row)) else {
                return None;
            };
            if !matches!(ev.key, Key::Left | Key::Right) {
                return None;
            }
            let path = &group.path;
            let open = st.server_group_keys.starts_with(path);
            let want_open = ev.key == Key::Right;
            if want_open != open {
                if open {
                    st.server_group_keys.truncate(path.len().saturating_sub(1));
                } else {
                    st.server_group_keys = path.clone();
                }
                st.cached_projection = None;
            }
            return Some(cursor_row);
        };
        if matches!(ev.key, Key::Left | Key::Right) {
            let want_open = ev.key == Key::Right;
            if want_open != g.expanded {
                toggle_group_row(st, &g.group_key, !want_open);
                st.cached_projection = None;
            }
            return Some(cursor_row);
        }
        None
    }
}

fn toggle_group_row(st: &mut GridStoreState, group_key: &str, collapse: bool) {
    if collapse {
        st.expanded_groups.insert(group_key.to_owned());
    } else {
        st.expanded_groups.remove(group_key);
    }
}

/// Builds the frame-level keyboard handler (`Mod+C/X/V/A`, `Delete`, arrows, tree keys, edit wake-up).
pub(crate) fn build_grid_key_handler<T: 'static>(
    shared: Rc<GridShared<T>>,
    copy_enabled: bool,
) -> KeyHandler {
    KeyHandler::from_erased(move |mut sa, ev, tx| {
        // Read only the flags we need instead of cloning the entire GridStoreState per keystroke.
        let (edit_active, row_edit_active, find_open) = shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
                (s.editing.is_some(), s.row_editing.is_some(), s.find_bar_open)
            })
            .unwrap_or((false, false, false));
        if edit_active {
            if ev.key == Key::Escape {
                cancel_edit_now(&shared, tx);
                return true;
            }
            return false;
        }
        if row_edit_active {
            if ev.key == Key::Escape {
                super::row_edit::cancel_row_edit(&shared, tx);
                return true;
            }
            return false;
        }
        super::excel_keys::clear_double_click_arm(&shared);
        if find_open
            && ev.key == Key::Escape
            && !ev.mods.cmd
            && !ev.mods.ctrl
            && !ev.mods.shift
            && !ev.mods.alt
        {
            super::find::close_find_shared(&shared, true, tx);
            return true;
        }
        if is_primary_shortcut(ev, 'f') && !ev.mods.shift && !ev.mods.alt {
            shared.update(|st| {
                st.find_bar_open = true;
            });
            tx.focus(format!("{}-find-input", shared.key), false);
            tx.instant();
            return true;
        }
        if copy_enabled && ev.mods.shift && super::keyboard::is_primary_shortcut_pub(ev, 'c') {
            let _ = range_selection::perform_copy_with_headers(
                &shared,
                true,
                shared.copy_group_headers,
                sa.reborrow(),
                tx,
            );
            return true;
        }
        if shared.notes_enabled
            && matches!(ev.key, Key::Function(2))
            && ev.mods.shift
            && !ev.mods.cmd
            && !ev.mods.ctrl
            && !ev.mods.alt
            && super::notes::open_note_for_active(&shared, tx)
        {
            return true;
        }
        if copy_enabled && super::clipboard::is_copy_shortcut(ev) {
            super::clipboard::perform_copy(&shared, sa.reborrow(), tx);
            return true;
        }
        if shared.undo_redo_enabled && !ev.mods.alt {
            if is_primary_shortcut(ev, 'z') && !ev.mods.shift {
                return super::undo_redo::apply_undo_shared(&shared, sa, tx);
            }
            if is_primary_shortcut(ev, 'y') || (is_primary_shortcut(ev, 'z') && ev.mods.shift) {
                return super::undo_redo::apply_redo_shared(&shared, sa, tx);
            }
        }
        if is_primary_shortcut(ev, 'x') && !ev.mods.shift && !ev.mods.alt {
            range_selection::perform_cut(&shared, sa.reborrow(), tx);
            tx.instant();
            return true;
        }
        if is_primary_shortcut(ev, 'v') && !ev.mods.shift && !ev.mods.alt {
            range_selection::perform_paste(&shared, sa.reborrow(), tx);
            tx.instant();
            return true;
        }
        if shared.cell_selection && !ev.mods.alt && !ev.mods.shift {
            if is_primary_shortcut(ev, 'd') {
                let _ = super::excel_keys::perform_fill_down(&shared, sa.reborrow(), tx);
                return true;
            }
            if is_primary_shortcut(ev, 'r') {
                let _ = super::excel_keys::perform_fill_right(&shared, sa.reborrow(), tx);
                return true;
            }
            if is_primary_shortcut(ev, ';') {
                let _ = super::excel_keys::perform_insert_today(&shared, sa.reborrow(), tx);
                return true;
            }
            if (ev.mods.ctrl || ev.mods.cmd) && super::excel_keys::is_space_key(ev) {
                return super::excel_keys::select_entire_column(&shared, tx);
            }
        }
        if shared.cell_selection
            && ev.mods.shift
            && !ev.mods.ctrl
            && !ev.mods.cmd
            && !ev.mods.alt
            && super::excel_keys::is_space_key(ev)
        {
            return super::excel_keys::select_entire_row(&shared, tx);
        }
        if shared.cell_selection
            && ev.key == Key::Escape
            && !ev.mods.cmd
            && !ev.mods.ctrl
            && !ev.mods.shift
            && !ev.mods.alt
        {
            let mut collapsed = false;
            shared.update(|st| {
                let is_multi = st.cell_ranges.len() > 1
                    || st.cell_ranges.iter().any(|&r| !super::ranges::rect_is_single(r));
                if is_multi {
                    if let Some((r, c)) = st.active_cell {
                        st.set_single_cell_range((r, c), (r, c));
                    } else {
                        st.clear_cell_ranges();
                    }
                    collapsed = true;
                }
            });
            if collapsed {
                tx.instant();
                return true;
            }
        }
        if shared.cell_selection
            && matches!(ev.key, Key::Delete | Key::Backspace)
            && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt
        {
            range_selection::perform_clear(&shared, sa.reborrow(), tx);
            tx.instant();
            return true;
        }
        let total = shared.display.len();
        if total == 0 {
            return false;
        }
        if is_select_all_shortcut(ev) && shared.selectable {
            let mut sel = Vec::new();
            shared.update(|st| {
            let indices: Vec<usize> = (0..total).filter(|&i| !shared.is_display_row_disabled(i)).collect();
            if shared.selection_mode == SelectionMode::Multiple {
                st.selection.set_selected(indices.iter().copied());
            } else if let Some(&first) = indices.first() {
                st.selection.set_selected([first]);
            }
            if shared.cell_selection && !shared.columns.is_empty() {
                st.set_single_cell_range((0, 0), (total - 1, shared.columns.len() - 1));
                if st.active_cell.is_none() {
                    st.active_cell = Some((0, 0));
                }
            } else {
                st.clear_cell_ranges();
            }
            sel = selected_indices_after_sync(&shared, st.selection.selected());
        });
            tx.instant();
            if let Some(cb) = &shared.callbacks.on_selection_change {
                cb(sa, &sel, tx);
            }
            return true;
        }

        // Tree / group Left-Right navigation.
        let cursor_row = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
            s.selection.cursor().or(s.active_cell.map(|(r, _)| r)).unwrap_or(0)
        }).unwrap_or(0);
        let on_group_row = shared.tree_parent.is_some()
            || matches!(shared.display.node_at(cursor_row), Some(DisplayRowRef::Group(_)))
            || shared.infinite_group_lookup.as_ref().is_some_and(|lookup| lookup(cursor_row).is_some());
        if matches!(ev.key, Key::Left | Key::Right)
            && !ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt
            && on_group_row
        {
            let mut moved_row = None;
            shared.update(|st| {
            moved_row = toggle_tree_or_group_key(&shared, ev, st);
        });
            if let Some(row) = moved_row {
                scroll_row_into_view(&shared, row, tx);
                tx.instant();
                return true;
            }
        }

        // 2D cell navigation in cell_selection mode (arrows, Home/End, PageUp/Down, Ctrl jumps, Tab).
        if shared.cell_selection && !ev.mods.alt && !shared.columns.is_empty() {
            let rows = shared.display.len();
            let cols = shared.columns.len();
            let primary = ev.mods.ctrl || ev.mods.cmd;
            if matches!(ev.key, Key::Tab) && !primary {
                let mut moved = None;
                shared.update(|st| {
                    let (r, c) = st.active_cell.unwrap_or((0, 0));
                    if st.cell_ranges.len() == 1
                        && !super::ranges::rect_is_single(st.cell_ranges[0])
                    {
                        let bounds = super::normalized_cell_range(st.cell_ranges[0].0, st.cell_ranges[0].1);
                        let (nr, nc) = super::excel_keys::next_cell_in_range(bounds, (r, c), ev.mods.shift);
                        st.active_cell = Some((nr, nc));
                        moved = Some((nr, nc));
                    } else {
                        let next = if ev.mods.shift {
                            if c > 0 {
                                Some((r, c - 1))
                            } else if r > 0 {
                                Some((r - 1, cols - 1))
                            } else {
                                None
                            }
                        } else if c + 1 < cols {
                            Some((r, c + 1))
                        } else if r + 1 < rows {
                            Some((r + 1, 0))
                        } else {
                            None
                        };
                        if let Some((nr, nc)) = next {
                            update_cell_selection(st, nr, nc, false, true);
                            moved = Some((nr, nc));
                        }
                    }
                });
                if let Some((nr, nc)) = moved {
                    super::excel_keys::scroll_cell_into_view(&shared, nr, nc, tx);
                    tx.instant();
                    return true;
                }
                return false;
            }
            if matches!(
                ev.key,
                Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown
            ) {
                let page_rows = shared
                    .store
                    .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| s.viewport_h)
                    .filter(|&vh| vh > shared.row_height)
                    .map_or(10usize, |vh| ((vh / shared.row_height.max(1.0)).floor() as usize).max(1));
                let mut moved = None;
                shared.update(|st| {
                    let (r, c) = st.active_cell.unwrap_or((0, 0));
                    let (nr, nc) = match ev.key {
                        Key::Left | Key::Right | Key::Up | Key::Down if primary => {
                            super::excel_keys::jump_data_boundary(&shared, r, c, ev.key.clone())
                        }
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
                    update_cell_selection(st, nr, nc, ev.mods.shift, true);
                    moved = Some((nr, nc));
                });
                if let Some((nr, nc)) = moved {
                    super::excel_keys::scroll_cell_into_view(&shared, nr, nc, tx);
                }
                tx.instant();
                return true;
            }
        }

        // Editing wake-up: F2 / Enter starts edit on active cell; printable char replaces.
        if shared.cell_selection {
            let state_snap = shared.store.get::<GridStoreState>(&shared.scope, &shared.key);
            let active = state_snap
                .as_ref()
                .and_then(|s| s.active_cell)
                .or_else(|| {
                    state_snap.as_ref().and_then(|s| {
                        s.selection.cursor().map(|r| (r, 0))
                    })
                });
            if let Some((r, c)) = active {
                let is_f2 = matches!(ev.key, Key::Function(2));
                let is_enter = ev.key == Key::Enter && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt;
                if is_f2 || is_enter {
                    let col_idx = if shared.columns.get(c).is_some_and(|col| col.def.is_editable()) {
                        Some(c)
                    } else {
                        (0..shared.columns.len()).find(|&ci| is_editable_cell(&shared, r, ci))
                    };
                    if let Some(ci) = col_idx {
                        start_edit_cell(&shared, r, ci, None, sa.reborrow(), tx);
                        return true;
                    }
                }
                if let Key::Text(ref t) = ev.key
                    && t.chars().count() == 1
                    && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt
                    && is_editable_cell(&shared, r, c)
                {
                    start_edit_cell(&shared, r, c, Some(t), sa.reborrow(), tx);
                    return true;
                }
            }
        }

        // Row-selection navigation fallback (`SelectionModel`).
        if !shared.selectable {
            return false;
        }
        let (mut outcome, mut focused_row, mut next_sel) = (SelectionKeyOutcome::Ignored, None, None);
        shared.update(|st| {
        outcome = st.selection.handle_key(ev, total, 10, 0.0, true, |_| "", |i| shared.is_display_row_disabled(i));
        if let SelectionKeyOutcome::SelectionChanged(idx) | SelectionKeyOutcome::Toggled(idx) = outcome {
            if shared.cell_selection {
                let c = st.active_cell.map_or(0, |(_, c)| c);
                update_cell_selection(st, idx, c, ev.mods.shift, true);
            }
            next_sel = Some(selected_indices_after_sync(&shared, st.selection.selected()));
        }
        focused_row = st.selection.cursor();
    });
        if outcome == SelectionKeyOutcome::Ignored {
            return false;
        }
        if let Some(row_idx) = focused_row {
            scroll_row_into_view(&shared, row_idx, tx);
        }
        if let (Some(sel), Some(cb)) = (next_sel, &shared.callbacks.on_selection_change) {
            cb(sa, &sel, tx);
        }
        true
    })
}