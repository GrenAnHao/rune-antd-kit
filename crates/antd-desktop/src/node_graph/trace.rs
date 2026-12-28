//! Optional topological DAG execution pulse runner (`IDLE -> RUN -> OK`).
//! Strictly idle (`0 FPS`) unless explicitly started by clicking Run or `FlowController::start_trace`.

use std::collections::{HashMap, HashSet, VecDeque};

use super::model::{GraphDocument, NodeStatus};

#[derive(Clone, Debug, Default)]
pub(crate) struct TraceRunnerState {
    pub(crate) running: bool,
    pub(crate) waves: Vec<Vec<String>>,
    pub(crate) current_wave: usize,
    pub(crate) last_step_time: Option<f64>,
    pub(crate) step_duration_secs: f64,
    pub(crate) status_overrides: HashMap<String, NodeStatus>,
    pub(crate) active_edge_nodes: HashSet<String>,
}

/// Computes Kahn topological execution waves over visible non-group nodes (cycle-safe).
pub fn compute_dag_waves(doc: &GraphDocument) -> Vec<Vec<String>> {
    let mut ids: Vec<String> = doc
        .nodes
        .iter()
        .filter(|n| !n.is_group() && !n.hidden)
        .map(|n| n.id.clone())
        .collect();
    ids.sort();
    if ids.is_empty() {
        return Vec::new();
    }
    let id_to_idx: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let n = ids.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg: Vec<usize> = vec![0; n];

    for e in &doc.edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(e.from_node.as_str()),
            id_to_idx.get(e.to_node.as_str()),
        ) else {
            continue;
        };
        if u != v && !adj[u].contains(&v) {
            adj[u].push(v);
            in_deg[v] += 1;
        }
    }

    let mut layer = vec![0usize; n];
    let mut placed = vec![false; n];
    let mut queue = VecDeque::new();
    for (i, &d) in in_deg.iter().enumerate() {
        if d == 0 {
            queue.push_back(i);
        }
    }
    let mut remaining = n;
    while remaining > 0 {
        while let Some(u) = queue.pop_front() {
            if placed[u] {
                continue;
            }
            placed[u] = true;
            remaining -= 1;
            for &v in &adj[u] {
                layer[v] = layer[v].max(layer[u] + 1);
                in_deg[v] = in_deg[v].saturating_sub(1);
                if in_deg[v] == 0 && !placed[v] {
                    queue.push_back(v);
                }
            }
        }
        if remaining > 0
            && let Some((next_u, _)) = ids
                .iter()
                .enumerate()
                .filter(|(i, _)| !placed[*i])
                .min_by(|a, b| a.1.cmp(b.1))
        {
            queue.push_back(next_u);
        }
    }

    let max_layer = layer.iter().copied().max().unwrap_or(0);
    let mut waves: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
    for (i, &lv) in layer.iter().enumerate() {
        waves[lv].push(ids[i].clone());
    }
    waves.retain(|w| !w.is_empty());
    waves
}

/// Initializes a fresh trace session starting at wave 0 (`RUN`), all later waves `IDLE`.
pub(crate) fn start_trace_state(doc: &GraphDocument) -> TraceRunnerState {
    let waves = compute_dag_waves(doc);
    let mut status_overrides = HashMap::new();
    let mut active_edge_nodes = HashSet::new();
    for (wi, wave) in waves.iter().enumerate() {
        for nid in wave {
            if wi == 0 {
                status_overrides.insert(nid.clone(), NodeStatus::Running);
                active_edge_nodes.insert(nid.clone());
            } else {
                status_overrides.insert(nid.clone(), NodeStatus::Idle);
            }
        }
    }
    TraceRunnerState {
        running: !waves.is_empty(),
        waves,
        current_wave: 0,
        last_step_time: None,
        step_duration_secs: 0.45,
        status_overrides,
        active_edge_nodes,
    }
}

/// Advances the trace runner according to timestamp `now`.
/// Returns `(state_changed, still_running)`.
pub(crate) fn advance_trace_state(trace: &mut TraceRunnerState, now: f64) -> (bool, bool) {
    if !trace.running {
        return (false, false);
    }
    let Some(t0) = trace.last_step_time else {
        trace.last_step_time = Some(now);
        return (false, true);
    };
    if now - t0 < trace.step_duration_secs {
        return (false, true);
    }
    if let Some(wave) = trace.waves.get(trace.current_wave) {
        for nid in wave {
            trace.status_overrides.insert(nid.clone(), NodeStatus::Success);
        }
    }
    trace.current_wave += 1;
    trace.active_edge_nodes.clear();
    if let Some(next_wave) = trace.waves.get(trace.current_wave) {
        for nid in next_wave {
            trace.status_overrides.insert(nid.clone(), NodeStatus::Running);
            trace.active_edge_nodes.insert(nid.clone());
        }
        trace.last_step_time = Some(now);
        (true, true)
    } else {
        trace.running = false;
        trace.last_step_time = None;
        (true, false)
    }
}
