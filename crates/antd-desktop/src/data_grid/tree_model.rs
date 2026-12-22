//! Hierarchical tree-row flattening extracted from `row_model`.

use std::collections::{HashMap, HashSet};

use super::row_model::{DisplayRowNode, GridRows};
use super::{GridShared, GridStoreState};

/// Flattens parent-child tree data using `GridShared::tree_parent`.
pub(super) fn project_tree<T: 'static>(
    rows: &GridRows<T>,
    sorted_orig: &[usize],
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Vec<DisplayRowNode> {
    let Some(tree_fn) = &shared.tree_parent else {
        return sorted_orig
            .iter()
            .map(|&orig_idx| DisplayRowNode::Data {
                orig_idx,
                depth: 0,
                has_children: false,
                expanded: false,
                tree_parent: None,
            })
            .collect();
    };
    let mut children_map: HashMap<Option<usize>, Vec<(usize, bool)>> = HashMap::new();
    let mut flag_map: HashMap<usize, bool> = HashMap::new();
    let present: HashSet<usize> = sorted_orig.iter().copied().collect();
    for &orig_idx in sorted_orig {
        let info = rows.with_row(orig_idx, |r| tree_fn(r, orig_idx)).flatten();
        // Parent filtered out or missing -> treat as root so the row is still visible.
        let (parent, has_children) = info.map_or((None, false), |(p, hc)| {
            // A self-parent is malformed; treat the row as a childless root instead of a
            // phantom expandable node whose only child is itself.
            if p == orig_idx {
                (None, false)
            } else {
                (present.contains(&p).then_some(p), hc)
            }
        });
        flag_map.insert(orig_idx, has_children);
        children_map
            .entry(parent)
            .or_default()
            .push((orig_idx, has_children));
    }
    let mut out = Vec::with_capacity(sorted_orig.len());
    let mut visited: HashSet<usize> = HashSet::with_capacity(sorted_orig.len());
    fn mark_collapsed_subtree(
        orig_idx: usize,
        children_map: &HashMap<Option<usize>, Vec<(usize, bool)>>,
        seen: &mut HashSet<usize>,
    ) {
        if !seen.insert(orig_idx) {
            return;
        }
        if let Some(children) = children_map.get(&Some(orig_idx)) {
            for &(child, _) in children {
                mark_collapsed_subtree(child, children_map, seen);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn emit_subtree<T: 'static>(
        orig_idx: usize,
        depth: u32,
        parent: Option<usize>,
        children_map: &HashMap<Option<usize>, Vec<(usize, bool)>>,
        flag_map: &HashMap<usize, bool>,
        shared: &GridShared<T>,
        state: &GridStoreState,
        visited: &mut HashSet<usize>,
        out: &mut Vec<DisplayRowNode>,
    ) {
        // Cycle / repeat guard: a malformed parent chain never recurses infinitely.
        if !visited.insert(orig_idx) {
            return;
        }
        let key = shared
            .row_key_at(orig_idx, None)
            .unwrap_or_else(|| orig_idx.to_string());
        let expanded = (state.expanded_tree.contains(&key) || depth < shared.default_expanded_depth)
            && !state.collapsed_tree.contains(&key);
        let has_children = flag_map.get(&orig_idx).copied().unwrap_or(false)
            || children_map.contains_key(&Some(orig_idx));
        out.push(DisplayRowNode::Data {
            orig_idx,
            depth,
            has_children,
            expanded,
            tree_parent: parent,
        });
        if shared.detail_render.is_some() && state.expanded_detail.contains(&key) {
            out.push(DisplayRowNode::Detail {
                orig_idx,
                height: shared.detail_height.max(40.0),
            });
        }
        if has_children
            && let Some(children) = children_map.get(&Some(orig_idx))
        {
            if expanded {
                for &(child, _) in children {
                    emit_subtree(
                        child,
                        depth.saturating_add(1),
                        Some(orig_idx),
                        children_map,
                        flag_map,
                        shared,
                        state,
                        visited,
                        out,
                    );
                }
            } else {
                // Collapsed descendants are reachable (not orphan cycles); mark them seen so the
                // cycle-promotion pass below does not re-emit them as roots.
                for &(child, _) in children {
                    mark_collapsed_subtree(child, children_map, visited);
                }
            }
        }
    }
    if let Some(roots) = children_map.get(&None) {
        for &(orig_idx, _) in roots {
            emit_subtree(
                orig_idx,
                0,
                None,
                &children_map,
                &flag_map,
                shared,
                state,
                &mut visited,
                &mut out,
            );
        }
    }
    // Cyclic components with no `None` root are promoted to visible root rows.
    for &orig_idx in sorted_orig {
        if !visited.contains(&orig_idx) {
            emit_subtree(
                orig_idx,
                0,
                None,
                &children_map,
                &flag_map,
                shared,
                state,
                &mut visited,
                &mut out,
            );
        }
    }
    out
}
