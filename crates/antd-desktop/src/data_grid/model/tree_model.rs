//! Hierarchical tree-row flattening extracted from `row_model`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::data_grid::model::row_model::{DisplayRowNode, GridRows, GridTreeParentFn};
use crate::data_grid::{GridShared, GridStoreState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridTreeFilterMode { #[default] IncludeAncestors, IncludeSubtree, PromoteOrphans }

type TreeParentIdFn<T> = Rc<dyn Fn(&T, usize) -> Option<String>>;
type TreeDataPathFn<T> = Rc<dyn Fn(&T, usize) -> Vec<String>>;

pub enum GridTreeMode<T: 'static> {
    ParentIndex(GridTreeParentFn<T>),
    ParentId(TreeParentIdFn<T>),
    DataPath(TreeDataPathFn<T>),
}

pub fn flatten_nested_tree<T: 'static>(roots: Vec<T>, children_of: impl Fn(&T) -> Vec<T>) -> (Vec<T>, Vec<Option<usize>>) {
    let (mut flat, mut parents) = (Vec::new(), Vec::new());
    fn visit<T: 'static>(node: T, parent: Option<usize>, children_of: &impl Fn(&T) -> Vec<T>, flat: &mut Vec<T>, parents: &mut Vec<Option<usize>>) {
        let idx = flat.len();
        let children = children_of(&node);
        flat.push(node);
        parents.push(parent);
        for child in children { visit(child, Some(idx), children_of, flat, parents); }
    }
    for root in roots { visit(root, None, &children_of, &mut flat, &mut parents); }
    (flat, parents)
}

pub(crate) fn resolve_tree_mode<T: 'static>(
    rows: &GridRows<T>, row_key: &Rc<dyn Fn(&T) -> String>, mode: &GridTreeMode<T>,
) -> GridTreeParentFn<T> {
    let wrap_parent_idx = |parent_idx: Vec<Option<usize>>, has_children: HashSet<usize>| -> GridTreeParentFn<T> {
        Rc::new(move |_: &T, idx: usize| parent_idx.get(idx).copied().flatten().map(|p| (p, has_children.contains(&idx))))
    };
    match mode {
        GridTreeMode::ParentIndex(f) => Rc::clone(f),
        GridTreeMode::ParentId(pid_fn) => {
            let n = rows.len();
            let mut id_map = HashMap::with_capacity(n);
            for i in 0..n { if let Some(k) = rows.key_at(i, |r| row_key(r)) { id_map.insert(k, i); } }
            let (mut has_children, mut parent_idx) = (HashSet::new(), Vec::with_capacity(n));
            for i in 0..n {
                let p = rows.with_row(i, |r| pid_fn(r, i)).flatten().and_then(|pid| id_map.get(&pid).copied()).filter(|&pi| pi != i);
                if let Some(pi) = p { has_children.insert(pi); }
                parent_idx.push(p);
            }
            wrap_parent_idx(parent_idx, has_children)
        }
        GridTreeMode::DataPath(path_fn) => {
            let n = rows.len();
            let (mut path_map, mut paths) = (HashMap::with_capacity(n), Vec::with_capacity(n));
            for i in 0..n {
                let p = rows.with_row(i, |r| path_fn(r, i)).unwrap_or_default();
                if !p.is_empty() { path_map.insert(p.clone(), i); }
                paths.push(p);
            }
            let (mut has_children, mut parent_idx) = (HashSet::new(), Vec::with_capacity(n));
            for (i, path) in paths.iter().enumerate() {
                let p = (path.len() > 1).then(|| path_map.get(&path[..path.len() - 1]).copied()).flatten().filter(|&pi| pi != i);
                if let Some(pi) = p { has_children.insert(pi); }
                parent_idx.push(p);
            }
            wrap_parent_idx(parent_idx, has_children)
        }
    }
}

pub(crate) fn would_create_tree_cycle<T: 'static>(rows: &GridRows<T>, tree_fn: &GridTreeParentFn<T>, from: usize, new_parent: Option<usize>) -> bool {
    let (mut cur, mut seen) = (new_parent, HashSet::new());
    while let Some(idx) = cur {
        if idx == from || !seen.insert(idx) { return true; }
        cur = rows.with_row(idx, |r| tree_fn(r, idx)).flatten().map(|(p, _)| p);
    }
    false
}

pub(in crate::data_grid) fn project_tree<T: 'static>(
    rows: &GridRows<T>,
    sorted_orig: &[usize],
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Vec<DisplayRowNode> {
    let Some(tree_fn) = &shared.tree_parent else {
        return sorted_orig.iter().map(|&orig_idx| DisplayRowNode::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None }).collect();
    };
    let (mut children_map, mut flag_map): (HashMap<Option<usize>, Vec<usize>>, HashMap<usize, bool>) = (HashMap::new(), HashMap::new());
    let present: HashSet<usize> = sorted_orig.iter().copied().collect();
    for &orig_idx in sorted_orig {
        let (parent, has_children) = rows.with_row(orig_idx, |r| tree_fn(r, orig_idx)).flatten()
            .map_or((None, false), |(p, hc)| if p == orig_idx { (None, false) } else { (present.contains(&p).then_some(p), hc) });
        flag_map.insert(orig_idx, has_children);
        children_map.entry(parent).or_default().push(orig_idx);
    }
    let (mut out, mut visited) = (Vec::with_capacity(sorted_orig.len()), HashSet::with_capacity(sorted_orig.len()));
    fn mark_collapsed(idx: usize, map: &HashMap<Option<usize>, Vec<usize>>, seen: &mut HashSet<usize>) {
        if !seen.insert(idx) { return; }
        if let Some(ch) = map.get(&Some(idx)) { for &c in ch { mark_collapsed(c, map, seen); } }
    }
    #[allow(clippy::too_many_arguments)]
    fn emit<T: 'static>(
        orig_idx: usize, depth: u32, parent: Option<usize>,
        map: &HashMap<Option<usize>, Vec<usize>>, flags: &HashMap<usize, bool>,
        shared: &GridShared<T>, state: &GridStoreState,
        visited: &mut HashSet<usize>, out: &mut Vec<DisplayRowNode>,
    ) {
        if !visited.insert(orig_idx) { return; }
        let key = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
        let expanded = (state.expanded_tree.contains(&key) || depth < shared.default_expanded_depth) && !state.collapsed_tree.contains(&key);
        let has_children = flags.get(&orig_idx).copied().unwrap_or(false) || map.contains_key(&Some(orig_idx));
        out.push(DisplayRowNode::Data { orig_idx, depth, has_children, expanded, tree_parent: parent });
        let is_master = shared.is_row_master.as_ref().is_none_or(|f| {
            shared.rows.with_row(orig_idx, |it| f(it, orig_idx)).unwrap_or(true)
        });
        if shared.detail_render.is_some() && is_master && state.expanded_detail.contains(&key) {
            let h = shared.detail_height_fn.as_ref()
                .and_then(|f| shared.rows.with_row(orig_idx, |it| f(it, orig_idx)))
                .unwrap_or(shared.detail_height)
                .max(40.0);
            out.push(DisplayRowNode::Detail { orig_idx, height: h });
        }
        if has_children && let Some(ch) = map.get(&Some(orig_idx)) {
            if expanded {
                for &c in ch { emit(c, depth.saturating_add(1), Some(orig_idx), map, flags, shared, state, visited, out); }
            } else {
                for &c in ch { mark_collapsed(c, map, visited); }
            }
        }
    }
    if let Some(roots) = children_map.get(&None) {
        for &orig_idx in roots { emit(orig_idx, 0, None, &children_map, &flag_map, shared, state, &mut visited, &mut out); }
    }
    for &orig_idx in sorted_orig {
        if !visited.contains(&orig_idx) { emit(orig_idx, 0, None, &children_map, &flag_map, shared, state, &mut visited, &mut out); }
    }
    out
}
