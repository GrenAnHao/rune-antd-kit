//! Stable `row_id`-keyed row selection model (`GridRowSelection`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use antd_primitives::primitives::SelectionMode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridSelectAllScope {
    #[default]
    All,
    Filtered,
    CurrentPage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridGroupSelects {
    #[default]
    SelfOnly,
    Descendants,
    FilteredDescendants,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSelectionSnapshot {
    pub selected_ids: Vec<String>,
    pub selected_indices: Vec<usize>,
    pub active_cell: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckTriState {
    Unchecked,
    Indeterminate,
    Checked,
}

#[derive(Clone, Debug)]
pub struct GridRowSelection {
    mode: SelectionMode,
    selected_ids: Rc<BTreeSet<String>>,
    anchor_id: Option<String>,
    cursor_id: Option<String>,
    rev: u64,
}

impl Default for GridRowSelection {
    fn default() -> Self { Self::new(SelectionMode::Multiple) }
}

fn tri_state(total: usize, hit: usize) -> CheckTriState {
    if total == 0 || hit == 0 { CheckTriState::Unchecked }
    else if hit == total { CheckTriState::Checked }
    else { CheckTriState::Indeterminate }
}

impl GridRowSelection {
    pub fn new(mode: SelectionMode) -> Self {
        Self { mode, selected_ids: Rc::new(BTreeSet::new()), anchor_id: None, cursor_id: None, rev: 1 }
    }
    #[inline] pub(crate) fn rev(&self) -> u64 { self.rev }
    #[inline] fn bump_rev(&mut self) { self.rev = self.rev.wrapping_add(1).max(1); }
    #[inline] pub fn mode(&self) -> SelectionMode { self.mode }
    #[inline] pub fn is_selected(&self, row_id: &str) -> bool { self.selected_ids.contains(row_id) }
    #[inline] pub fn selected_ids(&self) -> &BTreeSet<String> { &self.selected_ids }
    #[inline] pub(crate) fn selected_ids_rc(&self) -> Rc<BTreeSet<String>> { Rc::clone(&self.selected_ids) }
    #[inline] pub fn len(&self) -> usize { self.selected_ids.len() }
    #[inline] pub fn is_empty(&self) -> bool { self.selected_ids.is_empty() }
    #[inline] pub fn anchor_id(&self) -> Option<&str> { self.anchor_id.as_deref() }
    pub fn set_anchor(&mut self, row_id: Option<String>) { self.anchor_id = row_id; }
    #[inline] pub fn cursor_id(&self) -> Option<&str> { self.cursor_id.as_deref() }
    pub fn set_cursor(&mut self, row_id: Option<String>) { self.cursor_id = row_id; }

    pub fn set_mode(&mut self, mode: SelectionMode) {
        self.mode = mode;
        if mode == SelectionMode::Single && self.selected_ids.len() > 1 {
            let first = self.selected_ids.iter().next().cloned();
            let set = Rc::make_mut(&mut self.selected_ids);
            set.clear();
            if let Some(id) = first { set.insert(id); }
            self.bump_rev();
        }
    }

    pub fn clear(&mut self) {
        if !self.selected_ids.is_empty() {
            Rc::make_mut(&mut self.selected_ids).clear();
            self.bump_rev();
        }
        self.anchor_id = None;
    }

    pub fn select_only(&mut self, row_id: impl Into<String>) {
        let id = row_id.into();
        let unchanged = self.selected_ids.len() == 1 && self.selected_ids.contains(&id);
        self.anchor_id = Some(id.clone());
        self.cursor_id = Some(id.clone());
        if !unchanged {
            let set = Rc::make_mut(&mut self.selected_ids);
            set.clear();
            set.insert(id);
            self.bump_rev();
        }
    }

    pub fn set_selected_ids(&mut self, ids: impl IntoIterator<Item = String>) {
        let set = Rc::make_mut(&mut self.selected_ids);
        set.clear();
        for id in ids {
            set.insert(id);
            if self.mode == SelectionMode::Single { break; }
        }
        self.bump_rev();
    }

    pub fn sync_controlled_ids(&mut self, ids: &[String]) -> bool {
        let matches = match self.mode {
            SelectionMode::Single => ids.first().map_or(self.selected_ids.is_empty(), |f| self.selected_ids.len() == 1 && self.selected_ids.contains(f)),
            SelectionMode::Multiple => self.selected_ids.len() == ids.len() && ids.iter().all(|id| self.selected_ids.contains(id)),
        };
        if !matches { self.set_selected_ids(ids.iter().cloned()); true } else { false }
    }

    fn toggle_single(&mut self, row_id: &str, can_uncheck: bool) -> bool {
        if can_uncheck && self.selected_ids.contains(row_id) {
            Rc::make_mut(&mut self.selected_ids).clear();
            self.bump_rev();
            return true;
        }
        let changed = !(self.selected_ids.len() == 1 && self.selected_ids.contains(row_id));
        self.select_only(row_id.to_owned());
        changed
    }

    pub fn click(
        &mut self, row_id: &str, additive: bool, range: bool,
        ordered_visible_ids: &[String], disabled_ids: &HashSet<String>,
    ) -> bool {
        if disabled_ids.contains(row_id) { return false; }
        self.cursor_id = Some(row_id.to_owned());
        if self.mode == SelectionMode::Single {
            return self.toggle_single(row_id, additive);
        }
        if range
            && let Some(anchor) = self.anchor_id.as_deref()
            && let (Some(a), Some(b)) = (ordered_visible_ids.iter().position(|x| x == anchor), ordered_visible_ids.iter().position(|x| x == row_id))
        {
            let slice = &ordered_visible_ids[a.min(b)..=a.max(b)];
            let changed = if !additive {
                let (mut cnt, mut same) = (0usize, true);
                for id in slice.iter().filter(|id| !disabled_ids.contains(*id)) {
                    cnt += 1;
                    if !self.selected_ids.contains(id) { same = false; }
                }
                let diff = !same || cnt != self.selected_ids.len();
                if diff {
                    let set = Rc::make_mut(&mut self.selected_ids);
                    set.clear();
                    for id in slice.iter().filter(|id| !disabled_ids.contains(*id)) { set.insert(id.clone()); }
                }
                diff
            } else {
                let mut diff = false;
                let set = Rc::make_mut(&mut self.selected_ids);
                for id in slice.iter().filter(|id| !disabled_ids.contains(*id)) { diff |= set.insert(id.clone()); }
                diff
            };
            if changed { self.bump_rev(); }
            return changed;
        }
        if additive {
            let set = Rc::make_mut(&mut self.selected_ids);
            if !set.remove(row_id) { set.insert(row_id.to_owned()); }
            self.anchor_id = Some(row_id.to_owned());
            self.bump_rev();
            return true;
        }
        let changed = !(self.selected_ids.len() == 1 && self.selected_ids.contains(row_id));
        self.select_only(row_id.to_owned());
        changed
    }

    pub fn toggle_checkbox(
        &mut self, row_id: &str, descendants: &[String], group_selects: GridGroupSelects,
        disabled_ids: &HashSet<String>,
    ) -> bool {
        if disabled_ids.contains(row_id) { return false; }
        self.cursor_id = Some(row_id.to_owned());
        if self.mode == SelectionMode::Single {
            return self.toggle_single(row_id, true);
        }
        if group_selects == GridGroupSelects::SelfOnly || descendants.is_empty() {
            let set = Rc::make_mut(&mut self.selected_ids);
            if !set.remove(row_id) { set.insert(row_id.to_owned()); }
            self.anchor_id = Some(row_id.to_owned());
            self.bump_rev();
            return true;
        }
        let selectable: Vec<&String> = descendants.iter().filter(|id| !disabled_ids.contains(*id)).collect();
        let all_selected = self.selected_ids.contains(row_id) && selectable.iter().all(|id| self.selected_ids.contains(*id));
        let mut changed = false;
        let set = Rc::make_mut(&mut self.selected_ids);
        if all_selected {
            changed |= set.remove(row_id);
            for id in selectable { changed |= set.remove(id); }
        } else {
            changed |= set.insert(row_id.to_owned());
            for id in selectable { changed |= set.insert(id.clone()); }
        }
        self.anchor_id = Some(row_id.to_owned());
        if changed { self.bump_rev(); }
        changed
    }

    pub fn tri_state_for(&self, self_id: Option<&str>, descendants: &[String]) -> CheckTriState {
        let mut total = usize::from(self_id.is_some());
        let mut hit = usize::from(self_id.is_some_and(|id| self.selected_ids.contains(id)));
        total += descendants.len();
        hit += descendants.iter().filter(|id| self.selected_ids.contains(*id)).count();
        tri_state(total, hit)
    }

    pub fn header_tri_state(&self, candidate_ids: &[String]) -> CheckTriState {
        tri_state(candidate_ids.len(), candidate_ids.iter().filter(|id| self.selected_ids.contains(*id)).count())
    }

    pub fn toggle_select_all(&mut self, candidate_ids: &[String]) {
        if self.mode == SelectionMode::Single || candidate_ids.is_empty() { return; }
        let all_checked = candidate_ids.iter().all(|id| self.selected_ids.contains(id));
        let set = Rc::make_mut(&mut self.selected_ids);
        let mut changed = false;
        for id in candidate_ids {
            changed |= if all_checked { set.remove(id) } else { set.insert(id.clone()) };
        }
        if changed { self.bump_rev(); }
    }

    pub fn snapshot(&self, id_to_orig: &HashMap<String, usize>, active_cell: Option<(usize, usize)>) -> GridSelectionSnapshot {
        let selected_ids: Vec<String> = self.selected_ids.iter().cloned().collect();
        let mut selected_indices: Vec<usize> = selected_ids.iter().filter_map(|id| id_to_orig.get(id).copied()).collect();
        selected_indices.sort_unstable();
        GridSelectionSnapshot { selected_ids, selected_indices, active_cell }
    }
}
