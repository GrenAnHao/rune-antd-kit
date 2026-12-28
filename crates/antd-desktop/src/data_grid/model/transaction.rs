//! Incremental row transactions and push-based `ViewportRowModel` contracts.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use crate::data_grid::GridStoreState;
use crate::data_grid::state::{update_grid_state, update_grid_state_in_place};

pub struct GridTransaction<T: 'static> {
    pub add: Vec<T>,
    pub add_index: Option<usize>,
    pub update: Vec<T>,
    pub remove_ids: Vec<String>,
}
impl<T: 'static> Default for GridTransaction<T> {
    fn default() -> Self { Self { add: Vec::new(), add_index: None, update: Vec::new(), remove_ids: Vec::new() } }
}
impl<T: 'static> GridTransaction<T> {
    pub fn new() -> Self { Self::default() }
    // Builder method appending rows to the transaction; not std::ops::Add.
    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, rows: impl IntoIterator<Item = T>) -> Self { self.add.extend(rows); self }
    pub fn add_at(mut self, index: usize, rows: impl IntoIterator<Item = T>) -> Self { self.add_index = Some(index); self.add.extend(rows); self }
    pub fn update(mut self, rows: impl IntoIterator<Item = T>) -> Self { self.update.extend(rows); self }
    pub fn remove_ids(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self { self.remove_ids.extend(ids.into_iter().map(Into::into)); self }
    pub fn is_empty(&self) -> bool { self.add.is_empty() && self.update.is_empty() && self.remove_ids.is_empty() }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridTransactionResult { pub added_ids: Vec<String>, pub updated_ids: Vec<String>, pub removed_ids: Vec<String> }

pub fn apply_transaction_to_vec<T: 'static>(rows: &mut Vec<T>, tx: GridTransaction<T>, row_key: &dyn Fn(&T) -> String) -> GridTransactionResult {
    let mut res = GridTransactionResult::default();
    if !tx.remove_ids.is_empty() {
        let rm: HashSet<String> = tx.remove_ids.into_iter().collect();
        rows.retain(|it| { let id = row_key(it); if rm.contains(&id) { res.removed_ids.push(id); false } else { true } });
    }
    if !tx.update.is_empty() {
        let mut idx: HashMap<String, usize> = rows.iter().enumerate().map(|(i, it)| (row_key(it), i)).collect();
        for it in tx.update {
            let id = row_key(&it);
            if let Some(&pos) = idx.get(&id) { rows[pos] = it; res.updated_ids.push(id); }
            else { idx.insert(id.clone(), rows.len()); rows.push(it); res.added_ids.push(id); }
        }
    }
    if !tx.add.is_empty() {
        let at = tx.add_index.unwrap_or(rows.len()).min(rows.len());
        res.added_ids.extend(tx.add.iter().map(row_key));
        rows.splice(at..at, tx.add);
    }
    res
}

pub struct GridMutableRows<T: 'static> {
    rows: Rc<RefCell<Vec<T>>>,
    version: Rc<Cell<u64>>,
    pending: Rc<RefCell<VecDeque<GridTransaction<T>>>>,
    pending_since_ms: Rc<Cell<Option<f64>>>,
    async_wait_ms: Rc<Cell<u64>>,
}
impl<T: 'static> Clone for GridMutableRows<T> {
    fn clone(&self) -> Self {
        Self {
            rows: Rc::clone(&self.rows),
            version: Rc::clone(&self.version),
            pending: Rc::clone(&self.pending),
            pending_since_ms: Rc::clone(&self.pending_since_ms),
            async_wait_ms: Rc::clone(&self.async_wait_ms),
        }
    }
}
impl<T: 'static> GridMutableRows<T> {
    pub fn new(initial: Vec<T>) -> Self {
        Self {
            rows: Rc::new(RefCell::new(initial)),
            version: Rc::new(Cell::new(1)),
            pending: Rc::new(RefCell::new(VecDeque::new())),
            pending_since_ms: Rc::new(Cell::new(None)),
            async_wait_ms: Rc::new(Cell::new(50)),
        }
    }
    pub fn version(&self) -> u64 { self.version.get() }
    pub fn len(&self) -> usize { self.rows.borrow().len() }
    pub fn is_empty(&self) -> bool { self.rows.borrow().is_empty() }
    pub fn with_row<R>(&self, idx: usize, f: impl FnOnce(&T) -> R) -> Option<R> { self.rows.borrow().get(idx).map(f) }
    pub fn with_slice<R>(&self, f: impl FnOnce(&[T]) -> R) -> R { f(&self.rows.borrow()) }
    pub fn with_row_mut<R>(&self, idx: usize, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let out = self.rows.borrow_mut().get_mut(idx).map(f);
        if out.is_some() { self.bump(); }
        out
    }
    pub fn snapshot_vec(&self) -> Vec<T> where T: Clone { self.rows.borrow().clone() }
    pub fn bump(&self) { self.version.set(self.version.get().wrapping_add(1).max(1)); }
    pub fn set_async_wait_ms(&self, ms: u64) { self.async_wait_ms.set(ms); }
    pub fn async_wait_ms(&self) -> u64 { self.async_wait_ms.get() }
    pub fn has_pending_async(&self) -> bool { !self.pending.borrow().is_empty() }
    pub fn pending_async_len(&self) -> usize { self.pending.borrow().len() }
    pub fn apply(&self, tx: GridTransaction<T>, row_key: &dyn Fn(&T) -> String) -> GridTransactionResult {
        let res = apply_transaction_to_vec(&mut self.rows.borrow_mut(), tx, row_key);
        if !res.added_ids.is_empty() || !res.updated_ids.is_empty() || !res.removed_ids.is_empty() { self.bump(); }
        res
    }
    pub fn apply_async(&self, tx: GridTransaction<T>) {
        if !tx.is_empty() {
            self.pending.borrow_mut().push_back(tx);
            if self.pending_since_ms.get().is_none() {
                self.pending_since_ms.set(Some(monotonic_now_ms()));
            }
        }
    }
    /// Queues an async transaction with an explicit timestamp (useful for deterministic tests).
    pub fn apply_async_at(&self, tx: GridTransaction<T>, now_ms: f64) {
        if !tx.is_empty() {
            self.pending.borrow_mut().push_back(tx);
            if self.pending_since_ms.get().is_none() {
                self.pending_since_ms.set(Some(now_ms));
            }
        }
    }
    pub fn flush_async(&self, row_key: &dyn Fn(&T) -> String) -> GridTransactionResult {
        let (mut combined, mut changed, mut vec) = (GridTransactionResult::default(), false, self.rows.borrow_mut());
        while let Some(tx) = self.pending.borrow_mut().pop_front() {
            let r = apply_transaction_to_vec(&mut vec, tx, row_key);
            changed |= !r.added_ids.is_empty() || !r.updated_ids.is_empty() || !r.removed_ids.is_empty();
            combined.added_ids.extend(r.added_ids); combined.updated_ids.extend(r.updated_ids); combined.removed_ids.extend(r.removed_ids);
        }
        drop(vec);
        self.pending_since_ms.set(None);
        if changed { self.bump(); }
        combined
    }
    /// Flushes queued async transactions if `now_ms - pending_since >= async_wait_ms`.
    /// Returns `None` when queue is empty or still within the batching window (0-FPS idle safe).
    pub fn flush_async_if_due(&self, now_ms: f64, row_key: &dyn Fn(&T) -> String) -> Option<GridTransactionResult> {
        if self.pending.borrow().is_empty() {
            self.pending_since_ms.set(None);
            return None;
        }
        let since = self.pending_since_ms.get().unwrap_or(now_ms);
        if now_ms - since >= self.async_wait_ms.get() as f64 {
            Some(self.flush_async(row_key))
        } else {
            None
        }
    }
    pub fn reorder_by_indices(&self, new_order: &[usize]) -> bool {
        let mut vec = self.rows.borrow_mut();
        if new_order.len() != vec.len() { return false; }
        let mut seen = vec![false; vec.len()];
        if !new_order.iter().all(|&i| i < vec.len() && !std::mem::replace(&mut seen[i], true)) { return false; }
        let mut slots: Vec<Option<T>> = vec.drain(..).map(Some).collect();
        for &idx in new_order { if let Some(it) = slots[idx].take() { vec.push(it); } }
        drop(vec);
        self.bump();
        true
    }
    pub(crate) fn ptr_id(&self) -> usize { Rc::as_ptr(&self.rows) as usize }
}

pub struct GridViewportFeed<T: 'static> {
    row_count: Rc<Cell<usize>>,
    rows: Rc<RefCell<HashMap<usize, T>>>,
    range: Rc<Cell<(usize, usize)>>,
    version: Rc<Cell<u64>>,
    on_range: Option<Rc<dyn Fn(usize, usize)>>,
}
impl<T: 'static> Clone for GridViewportFeed<T> {
    fn clone(&self) -> Self {
        Self { row_count: Rc::clone(&self.row_count), rows: Rc::clone(&self.rows), range: Rc::clone(&self.range), version: Rc::clone(&self.version), on_range: self.on_range.clone() }
    }
}
impl<T: 'static> GridViewportFeed<T> {
    pub fn new(row_count: usize) -> Self {
        Self { row_count: Rc::new(Cell::new(row_count)), rows: Rc::new(RefCell::new(HashMap::new())), range: Rc::new(Cell::new((0, 0))), version: Rc::new(Cell::new(1)), on_range: None }
    }
    pub fn on_range_change(mut self, f: impl Fn(usize, usize) + 'static) -> Self { self.on_range = Some(Rc::new(f)); self }
    pub fn set_row_count(&self, count: usize) { if self.row_count.get() != count { self.row_count.set(count); self.bump(); } }
    pub fn push_rows(&self, start: usize, items: impl IntoIterator<Item = T>) {
        let mut map = self.rows.borrow_mut();
        for (i, it) in items.into_iter().enumerate() { map.insert(start + i, it); }
        drop(map); self.bump();
    }
    pub fn evict_outside(&self, keep_start: usize, keep_end: usize) { self.rows.borrow_mut().retain(|&idx, _| idx >= keep_start && idx <= keep_end); }
    pub fn notify_viewport(&self, first: usize, last: usize) {
        if self.range.get() != (first, last) { self.range.set((first, last)); if let Some(cb) = &self.on_range { cb(first, last); } }
    }
    pub fn last_range(&self) -> (usize, usize) { self.range.get() }
    pub fn len(&self) -> usize { self.row_count.get() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn version(&self) -> u64 { self.version.get() }
    pub fn with_row<R>(&self, idx: usize, f: impl FnOnce(&T) -> R) -> Option<R> { self.rows.borrow().get(&idx).map(f) }
    fn bump(&self) { self.version.set(self.version.get().wrapping_add(1).max(1)); }
    pub(crate) fn ptr_id(&self) -> usize { Rc::as_ptr(&self.rows) as usize }
}

pub fn notify_rows_changed(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.cached_projection = None; st.agg_cache = None; st.invalidate_find();
    });
    tx.instant();
}

pub(crate) fn monotonic_now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

pub fn flash_transaction_cells(cx: &UiCtx, grid_key: &str, cells: &[(String, String)], tx: &mut Tx) {
    if cells.is_empty()
        || cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |_| ()).is_none()
    {
        return;
    }
    update_grid_state_in_place(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        let mut tracker = st.cell_changes.borrow_mut();
        for (rid, cid) in cells { if !st.flash_disabled_cols.contains(cid) { tracker.mark_flash(rid, cid); } }
    });
    tx.instant();
}
