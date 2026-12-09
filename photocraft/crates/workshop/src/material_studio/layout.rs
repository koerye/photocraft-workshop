//! Topological DAG auto-layout, card geometry, cycle checking, and graph mutation helpers
//! for the Substance-Designer-style Material Node Graph.

use std::collections::{HashMap, HashSet};

use craft_matgraph::{InputRef, MaterialGraph, NodeDef};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::node_meta::{OpKind, PbrChannel, default_output_port, input_slots, output_ports};

/// Standard graph-space card width.
pub const NODE_WIDTH: f32 = 136.0;
/// Header bar height in graph units.
pub const NODE_HEADER_H: f32 = 22.0;
/// Footer metadata bar height in graph units.
pub const NODE_FOOTER_H: f32 = 18.0;
/// Thumbnail side length inside a node card in graph units.
pub const NODE_THUMB_SIZE: f32 = 96.0;
/// Minimum vertical space per port socket.
pub const PORT_ROW_SPACING: f32 = 19.0;
/// Horizontal column spacing between DAG depths.
pub const COL_STEP_X: f32 = 216.0;
/// Vertical gap between stacked cards in the same column.
pub const ROW_GAP_Y: f32 = 28.0;

/// Compute the graph-space height of a regular node card so multi-port nodes never crowd sockets.
pub fn node_card_height(node: &NodeDef) -> f32 {
    let in_count = input_slots(&node.op).len();
    let out_count = output_ports(&node.op).len();
    let max_ports = in_count.max(out_count).max(1) as f32;
    let body_for_thumb = NODE_THUMB_SIZE + 8.0;
    let body_for_ports = max_ports * PORT_ROW_SPACING + 12.0;
    NODE_HEADER_H + body_for_thumb.max(body_for_ports) + NODE_FOOTER_H
}

/// Standard graph-space size of a PBR Output Sink card.
pub fn sink_card_size() -> Vec2 {
    vec2(NODE_WIDTH, NODE_HEADER_H + NODE_THUMB_SIZE + 8.0 + NODE_FOOTER_H)
}

/// Graph-space rectangle of a regular node card.
pub fn node_rect(pos: Pos2, node: &NodeDef) -> Rect {
    Rect::from_min_size(pos, vec2(NODE_WIDTH, node_card_height(node)))
}

/// Graph-space rectangle of a PBR Output Sink card.
pub fn sink_rect(pos: Pos2) -> Rect {
    Rect::from_min_size(pos, sink_card_size())
}

/// Graph-space center of an input port socket on a card of height `card_h`.
pub fn input_port_pos(pos: Pos2, card_h: f32, index: usize, total: usize) -> Pos2 {
    let body_top = pos.y + NODE_HEADER_H + 4.0;
    let body_h = (card_h - NODE_HEADER_H - NODE_FOOTER_H - 8.0).max(20.0);
    let step = body_h / (total.max(1) as f32 + 1.0);
    pos2(pos.x, body_top + step * (index as f32 + 1.0))
}

/// Graph-space center of an output port socket on a card of height `card_h`.
pub fn output_port_pos(pos: Pos2, card_h: f32, index: usize, total: usize) -> Pos2 {
    let body_top = pos.y + NODE_HEADER_H + 4.0;
    let body_h = (card_h - NODE_HEADER_H - NODE_FOOTER_H - 8.0).max(20.0);
    let step = body_h / (total.max(1) as f32 + 1.0);
    pos2(pos.x + NODE_WIDTH, body_top + step * (index as f32 + 1.0))
}

/// Clean topological left-to-right column layout by DAG depth with barycenter ordering.
/// Guarantees finite coordinates and ZERO overlapping node or output-sink cards.
pub fn auto_layout_graph(graph: &MaterialGraph) -> HashMap<String, Pos2> {
    let index_map: HashMap<&str, usize> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    let depths = compute_dag_depths(graph, &index_map);
    let max_depth = depths.iter().copied().max().unwrap_or(0);

    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); max_depth + 1];
    for (idx, &d) in depths.iter().enumerate() {
        if let Some(col) = columns.get_mut(d) {
            col.push(idx);
        }
    }

    let mut positions: HashMap<String, Pos2> =
        HashMap::with_capacity(graph.nodes.len() + PbrChannel::ALL.len());
    let mut y_centers: Vec<f32> = vec![0.0; graph.nodes.len()];

    for (col_idx, col) in columns.iter_mut().enumerate() {
        if col_idx > 0 {
            sort_column_by_barycenter(col, graph, &index_map, &y_centers);
        }
        place_column_cards(col_idx, col, graph, &mut positions, &mut y_centers);
    }

    // Place the 6 PBR Output Sink cards on the rightmost column, centered vertically at y = 0.
    let sink_col = max_depth + 1;
    let sink_size = sink_card_size();
    let count = PbrChannel::ALL.len() as f32;
    let total_sink_h = count * sink_size.y + (count - 1.0).max(0.0) * ROW_GAP_Y;
    let mut cur_y = -0.5 * total_sink_h;
    let sink_x = (sink_col as f32) * COL_STEP_X + 24.0;
    for ch in PbrChannel::ALL {
        positions.insert(ch.sink_id().to_string(), pos2(sink_x, cur_y));
        cur_y += sink_size.y + ROW_GAP_Y;
    }

    positions
}

fn compute_dag_depths(graph: &MaterialGraph, index_map: &HashMap<&str, usize>) -> Vec<usize> {
    let n = graph.nodes.len();
    let mut memo: Vec<Option<usize>> = vec![None; n];
    let mut visiting = vec![false; n];

    fn dfs(
        i: usize,
        graph: &MaterialGraph,
        index_map: &HashMap<&str, usize>,
        memo: &mut [Option<usize>],
        visiting: &mut [bool],
    ) -> usize {
        if let Some(d) = memo.get(i).copied().flatten() {
            return d;
        }
        if visiting.get(i).copied().unwrap_or(false) {
            return 0;
        }
        if let Some(v) = visiting.get_mut(i) {
            *v = true;
        }
        let mut best = 0usize;
        if let Some(node) = graph.nodes.get(i) {
            for input_ref in node.inputs.values() {
                if let Some(&up_idx) = index_map.get(input_ref.node.as_str()) {
                    let up_d = dfs(up_idx, graph, index_map, memo, visiting);
                    best = best.max(up_d + 1);
                }
            }
        }
        if let Some(v) = visiting.get_mut(i) {
            *v = false;
        }
        if let Some(slot) = memo.get_mut(i) {
            *slot = Some(best);
        }
        best
    }

    let mut out = vec![0usize; n];
    for i in 0..n {
        if let Some(slot) = out.get_mut(i) {
            *slot = dfs(i, graph, index_map, &mut memo, &mut visiting);
        }
    }
    out
}

fn sort_column_by_barycenter(
    col: &mut [usize],
    graph: &MaterialGraph,
    index_map: &HashMap<&str, usize>,
    y_centers: &[f32],
) {
    col.sort_by(|&a, &b| {
        let ba = parent_barycenter(a, graph, index_map, y_centers);
        let bb = parent_barycenter(b, graph, index_map, y_centers);
        ba.total_cmp(&bb).then_with(|| a.cmp(&b))
    });
}

fn parent_barycenter(
    idx: usize,
    graph: &MaterialGraph,
    index_map: &HashMap<&str, usize>,
    y_centers: &[f32],
) -> f32 {
    let Some(node) = graph.nodes.get(idx) else {
        return 0.0;
    };
    let mut sum = 0.0f32;
    let mut count = 0usize;
    for input_ref in node.inputs.values() {
        if let Some(&up_idx) = index_map.get(input_ref.node.as_str())
            && let Some(&yc) = y_centers.get(up_idx)
        {
            sum += yc;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        sum / (count as f32)
    }
}

fn place_column_cards(
    col_idx: usize,
    col: &[usize],
    graph: &MaterialGraph,
    positions: &mut HashMap<String, Pos2>,
    y_centers: &mut [f32],
) {
    let heights: Vec<f32> = col
        .iter()
        .map(|&i| graph.nodes.get(i).map_or(144.0, node_card_height))
        .collect();
    let total_h: f32 = heights.iter().sum::<f32>()
        + (col.len().saturating_sub(1) as f32) * ROW_GAP_Y;
    let x = (col_idx as f32) * COL_STEP_X;
    let mut cur_y = -0.5 * total_h;
    for (&node_idx, &h) in col.iter().zip(heights.iter()) {
        if let Some(node) = graph.nodes.get(node_idx) {
            positions.insert(node.id.clone(), pos2(x, cur_y));
        }
        if let Some(yc) = y_centers.get_mut(node_idx) {
            *yc = cur_y + 0.5 * h;
        }
        cur_y += h + ROW_GAP_Y;
    }
}

/// Compute the graph-space bounding box of all regular nodes and PBR output sinks.
pub fn graph_bounds(graph: &MaterialGraph, positions: &HashMap<String, Pos2>) -> Option<Rect> {
    let mut rect: Option<Rect> = None;
    for node in &graph.nodes {
        if let Some(&p) = positions.get(&node.id) {
            let r = node_rect(p, node);
            rect = Some(match rect {
                Some(acc) => acc.union(r),
                None => r,
            });
        }
    }
    for ch in PbrChannel::ALL {
        if let Some(&p) = positions.get(ch.sink_id()) {
            let r = sink_rect(p);
            rect = Some(match rect {
                Some(acc) => acc.union(r),
                None => r,
            });
        }
    }
    rect
}

/// Compute the graph-space bounding box of the PBR Output Sinks and their immediate upstream columns
/// so large 100+ node graphs open framed cleanly at Substance-Designer legible scale.
pub fn output_cluster_bounds(
    graph: &MaterialGraph,
    positions: &HashMap<String, Pos2>,
) -> Option<Rect> {
    let sink_x = PbrChannel::ALL
        .iter()
        .filter_map(|ch| positions.get(ch.sink_id()).map(|p| p.x))
        .next()?;
    let min_x = sink_x - COL_STEP_X * 3.6;
    let mut rect: Option<Rect> = None;
    for ch in PbrChannel::ALL {
        if let Some(&p) = positions.get(ch.sink_id()) {
            let r = sink_rect(p);
            rect = Some(match rect {
                Some(acc) => acc.union(r),
                None => r,
            });
        }
    }
    for node in &graph.nodes {
        if let Some(&p) = positions.get(&node.id)
            && p.x >= min_x
        {
            let r = node_rect(p, node);
            rect = Some(match rect {
                Some(acc) => acc.union(r),
                None => r,
            });
        }
    }
    rect
}

/// Check if adding a wire `src_node -> dst_node` would create a cycle in the DAG.
pub fn would_create_cycle(graph: &MaterialGraph, src_node: &str, dst_node: &str) -> bool {
    if src_node == dst_node {
        return true;
    }
    let node_map: HashMap<&str, &NodeDef> = graph
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();
    // Adding edge src_node -> dst_node creates a cycle iff dst_node is reachable upstream from src_node.
    let mut stack: Vec<&str> = vec![src_node];
    let mut visited: HashSet<&str> = HashSet::new();
    while let Some(cur) = stack.pop() {
        if !visited.insert(cur) {
            continue;
        }
        if let Some(def) = node_map.get(cur) {
            for input_ref in def.inputs.values() {
                if input_ref.node == dst_node {
                    return true;
                }
                stack.push(input_ref.node.as_str());
            }
        }
    }
    false
}

/// Generate a unique node ID for a newly added `OpKind`.
pub fn next_unique_node_id(graph: &MaterialGraph, kind: OpKind) -> String {
    let prefix = kind.id_prefix();
    let existing: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    for idx in 1..10_000usize {
        let candidate = format!("{prefix}_{idx}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
    }
    format!("{prefix}_new")
}

/// Add a new node of `kind` to `graph` at `pos`, returning its assigned unique ID.
pub fn add_node(
    graph: &mut MaterialGraph,
    positions: &mut HashMap<String, Pos2>,
    kind: OpKind,
    pos: Pos2,
) -> String {
    let id = next_unique_node_id(graph, kind);
    graph.nodes.push(NodeDef::new(id.clone(), kind.default_op()));
    positions.insert(id.clone(), pos);
    id
}

/// Connect `(src_node, src_port)` into `(dst_node, dst_slot)` if acyclic.
pub fn connect_node_wire(
    graph: &mut MaterialGraph,
    src_node: &str,
    src_port: Option<&str>,
    dst_node: &str,
    dst_slot: &str,
) -> Result<(), String> {
    if would_create_cycle(graph, src_node, dst_node) {
        return Err("连接会形成循环依赖，已阻止".to_string());
    }
    let default_port = graph
        .nodes
        .iter()
        .find(|n| n.id == src_node)
        .map(|n| default_output_port(&n.op));
    let input_ref = match src_port {
        Some(p) if Some(p) != default_port => InputRef::port(src_node, p),
        _ => InputRef::node(src_node),
    };
    let Some(target) = graph.nodes.iter_mut().find(|n| n.id == dst_node) else {
        return Err(format!("找不到目标节点: {dst_node}"));
    };
    target.inputs.insert(dst_slot.to_string(), input_ref);
    Ok(())
}

/// Connect `(src_node, src_port)` into a PBR output sink channel.
pub fn connect_sink_wire(
    graph: &mut MaterialGraph,
    src_node: &str,
    src_port: Option<&str>,
    channel: PbrChannel,
) {
    let default_port = graph
        .nodes
        .iter()
        .find(|n| n.id == src_node)
        .map(|n| default_output_port(&n.op));
    let input_ref = match src_port {
        Some(p) if Some(p) != default_port => InputRef::port(src_node, p),
        _ => InputRef::node(src_node),
    };
    *channel.get_mut(&mut graph.outputs) = Some(input_ref);
}

/// Disconnect an input slot on `dst_node`. Returns `true` if a connection was removed.
pub fn disconnect_node_slot(graph: &mut MaterialGraph, dst_node: &str, dst_slot: &str) -> bool {
    graph
        .nodes
        .iter_mut()
        .find(|n| n.id == dst_node)
        .and_then(|n| n.inputs.remove(dst_slot))
        .is_some()
}

/// Delete a node from `graph`, cleanly removing any downstream wires, PBR outputs, and bindings
/// referencing it.
pub fn delete_node(
    graph: &mut MaterialGraph,
    positions: &mut HashMap<String, Pos2>,
    node_id: &str,
) -> bool {
    let before = graph.nodes.len();
    graph.nodes.retain(|n| n.id != node_id);
    if graph.nodes.len() == before {
        return false;
    }
    positions.remove(node_id);
    for node in &mut graph.nodes {
        node.inputs.retain(|_, r| r.node != node_id);
    }
    for ch in PbrChannel::ALL {
        let slot = ch.get_mut(&mut graph.outputs);
        if slot.as_ref().is_some_and(|r| r.node == node_id) {
            *slot = None;
        }
    }
    if graph
        .outputs
        .emissive
        .as_ref()
        .is_some_and(|r| r.node == node_id)
    {
        graph.outputs.emissive = None;
    }
    for param in graph.exposed_params.values_mut() {
        param.bindings.retain(|b| b.node_id != node_id);
    }
    true
}

/// Duplicate an existing node (preserving its `NodeOp` and input bindings) slightly offset from
/// the original card, returning the newly assigned unique node ID.
pub fn duplicate_node(
    graph: &mut MaterialGraph,
    positions: &mut HashMap<String, Pos2>,
    node_id: &str,
) -> Option<String> {
    let orig = graph.nodes.iter().find(|n| n.id == node_id)?.clone();
    let existing: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    let mut new_id = format!("{node_id}_copy");
    if existing.contains(new_id.as_str()) {
        for idx in 2..10_000usize {
            let cand = format!("{node_id}_copy_{idx}");
            if !existing.contains(cand.as_str()) {
                new_id = cand;
                break;
            }
        }
    }
    let orig_pos = positions.get(node_id).copied().unwrap_or(Pos2::ZERO);
    let mut cloned = orig;
    cloned.id = new_id.clone();
    graph.nodes.push(cloned);
    positions.insert(new_id.clone(), pos2(orig_pos.x + 36.0, orig_pos.y + 36.0));
    Some(new_id)
}
