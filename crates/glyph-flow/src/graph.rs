//! Graph model: nodes, typed edges, validation, topology and serialization.

use crate::catalog::{self, SocketType};
use glyph_core::{codes, GlyphError, GlyphResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub params: BTreeMap<String, Json>,
    /// Bypass passes the primary input straight to the primary output.
    #[serde(default)]
    pub bypass: bool,
    /// Collapsed node card in the editor.
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub node: String,
    pub socket: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from: Port,
    pub to: Port,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default)]
    pub selected: Vec<String>,
}
fn one() -> f32 {
    1.0
}
impl Default for View {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            selected: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    #[serde(default = "one_u")]
    pub version: u32,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub view: View,
}
fn one_u() -> u32 {
    1
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            version: 1,
            nodes: Vec::new(),
            edges: Vec::new(),
            view: View::default(),
        }
    }
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    fn next_id(&self, kind: &str) -> String {
        let base = kind.replace('.', "-");
        let mut n = 1;
        loop {
            let id = format!("{base}-{n}");
            if self.node(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }

    /// Add a node with default parameters.
    pub fn add_node(&mut self, kind: &str, x: f32, y: f32) -> GlyphResult<String> {
        let spec = catalog::spec(kind).ok_or_else(|| {
            GlyphError::new(
                codes::FLOW_UNKNOWN_NODE,
                format!("unknown node kind '{kind}'"),
            )
        })?;
        let id = self.next_id(kind);
        self.nodes.push(Node {
            id: id.clone(),
            kind: kind.to_string(),
            title: spec.title.to_string(),
            x,
            y,
            params: catalog::default_params(kind),
            bypass: false,
            collapsed: false,
        });
        Ok(id)
    }

    pub fn remove_node(&mut self, id: &str) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|n| n.id != id);
        self.edges.retain(|e| e.from.node != id && e.to.node != id);
        self.view.selected.retain(|s| s != id);
        self.nodes.len() != before
    }

    /// Duplicate a node next to the original (edges are not copied).
    pub fn duplicate_node(&mut self, id: &str) -> GlyphResult<String> {
        let src = self.node(id).cloned().ok_or_else(|| {
            GlyphError::new(codes::FLOW_INVALID_GRAPH, format!("node '{id}' not found"))
        })?;
        let new_id = self.next_id(&src.kind);
        let mut n = src;
        n.id = new_id.clone();
        n.x += 32.0;
        n.y += 32.0;
        self.nodes.push(n);
        Ok(new_id)
    }

    pub fn move_node(&mut self, id: &str, x: f32, y: f32) -> GlyphResult<()> {
        let n = self.node_mut(id).ok_or_else(|| {
            GlyphError::new(codes::FLOW_INVALID_GRAPH, format!("node '{id}' not found"))
        })?;
        n.x = x;
        n.y = y;
        Ok(())
    }

    pub fn set_param(&mut self, id: &str, key: &str, value: Json) -> GlyphResult<()> {
        let n = self.node_mut(id).ok_or_else(|| {
            GlyphError::new(codes::FLOW_INVALID_GRAPH, format!("node '{id}' not found"))
        })?;
        let spec = catalog::spec(&n.kind).ok_or_else(|| {
            GlyphError::new(
                codes::FLOW_UNKNOWN_NODE,
                format!("unknown node kind '{}'", n.kind),
            )
        })?;
        let ps = spec.params.iter().find(|p| p.key == key).ok_or_else(|| {
            GlyphError::new(
                codes::UNKNOWN_PARAMETER,
                format!("node {} has no parameter '{key}'", n.kind),
            )
        })?;
        let ok = match ps.kind {
            catalog::ParamKind::Float => value.is_number(),
            catalog::ParamKind::Int => {
                value.is_i64()
                    || value.is_u64()
                    || value.as_f64().map(|f| f.fract() == 0.0).unwrap_or(false)
            }
            catalog::ParamKind::Bool => value.is_boolean(),
            catalog::ParamKind::Text | catalog::ParamKind::Mode | catalog::ParamKind::Effect => {
                value.is_string()
            }
            catalog::ParamKind::Color => value
                .as_str()
                .map(|s| s.starts_with('#') && (s.len() == 7 || s.len() == 9))
                .unwrap_or(false),
            catalog::ParamKind::Choice(_) => value.is_string() || value.is_number(),
            catalog::ParamKind::EffectParam => true,
        };
        if !ok {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                format!("parameter '{key}' has the wrong type for node {}", n.kind),
            ));
        }
        if let catalog::ParamKind::Choice(opts) = ps.kind {
            let s = match &value {
                Json::String(s) => s.clone(),
                other => other.to_string(),
            };
            if !opts.contains(&s.as_str()) {
                return Err(GlyphError::new(
                    codes::INVALID_PARAMETER,
                    format!("'{s}' is not a valid choice for '{key}'"),
                ));
            }
        }
        n.params.insert(key.to_string(), value);
        Ok(())
    }

    pub fn select(&mut self, ids: &[String]) {
        self.view.selected = ids.to_vec();
    }

    fn socket_type(&self, port: &Port, output_side: bool) -> GlyphResult<SocketType> {
        let n = self.node(&port.node).ok_or_else(|| {
            GlyphError::new(
                codes::FLOW_INVALID_GRAPH,
                format!("node '{}' not found", port.node),
            )
        })?;
        let spec = catalog::spec(&n.kind).ok_or_else(|| {
            GlyphError::new(
                codes::FLOW_UNKNOWN_NODE,
                format!("unknown node kind '{}'", n.kind),
            )
        })?;
        let list = if output_side {
            spec.outputs
        } else {
            spec.inputs
        };
        list.iter()
            .find(|s| s.name == port.socket)
            .map(|s| s.ty)
            .ok_or_else(|| {
                GlyphError::new(
                    codes::INVALID_PARAMETER,
                    format!(
                        "node {} has no {} socket '{}'",
                        n.kind,
                        if output_side { "output" } else { "input" },
                        port.socket
                    ),
                )
            })
    }

    /// Validate a connection without changing the graph.
    pub fn validate_connection(&self, from: &Port, to: &Port) -> GlyphResult<()> {
        if from.node == to.node {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "cannot connect a node to itself",
            ));
        }
        let ft = self.socket_type(from, true)?;
        let tt = self.socket_type(to, false)?;
        if !tt.accepts(ft) {
            return Err(GlyphError::new(
                codes::FLOW_PORT_TYPE_MISMATCH,
                format!(
                    "cannot connect {} output to {} input",
                    ft.label(),
                    tt.label()
                ),
            ));
        }
        if self.edges.iter().any(|e| e.from == *from && e.to == *to) {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "connection already exists",
            ));
        }
        // A cycle would form if `from.node` is reachable from `to.node`.
        if self.reachable(&to.node, &from.node) {
            return Err(GlyphError::new(
                codes::FLOW_CYCLE,
                "connection would create a cycle",
            ));
        }
        Ok(())
    }

    /// Connect two ports. An input socket takes one connection, so an existing
    /// edge into the same input is replaced.
    pub fn connect(&mut self, from: &Port, to: &Port) -> GlyphResult<()> {
        self.validate_connection(from, to)?;
        self.edges.retain(|e| e.to != *to);
        self.edges.push(Edge {
            from: from.clone(),
            to: to.clone(),
        });
        Ok(())
    }

    pub fn disconnect(&mut self, from: &Port, to: &Port) -> bool {
        let before = self.edges.len();
        self.edges.retain(|e| !(e.from == *from && e.to == *to));
        self.edges.len() != before
    }

    pub fn disconnect_input(&mut self, to: &Port) -> bool {
        let before = self.edges.len();
        self.edges.retain(|e| e.to != *to);
        self.edges.len() != before
    }

    /// True when `target` is reachable from `start` following edge direction.
    pub fn reachable(&self, start: &str, target: &str) -> bool {
        if start == target {
            return true;
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut q = VecDeque::new();
        q.push_back(start);
        while let Some(cur) = q.pop_front() {
            for e in &self.edges {
                if e.from.node == cur && seen.insert(e.from.node.as_str()) {
                    if e.to.node == target {
                        return true;
                    }
                    q.push_back(&e.to.node);
                }
            }
        }
        false
    }

    pub fn has_cycle(&self) -> bool {
        let mut indeg: HashMap<&str, usize> =
            self.nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
        for e in &self.edges {
            if let Some(d) = indeg.get_mut(e.to.node.as_str()) {
                *d += 1;
            }
        }
        let mut q: VecDeque<&str> = indeg
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(k, _)| *k)
            .collect();
        let mut seen = 0;
        let mut deg = indeg.clone();
        while let Some(n) = q.pop_front() {
            seen += 1;
            for e in &self.edges {
                if e.from.node == n {
                    if let Some(d) = deg.get_mut(e.to.node.as_str()) {
                        *d -= 1;
                        if *d == 0 {
                            q.push_back(&e.to.node);
                        }
                    }
                }
            }
        }
        seen != self.nodes.len()
    }

    /// Topological order of nodes (Kahn, stable by node position on ties).
    pub fn topo_order(&self) -> GlyphResult<Vec<String>> {
        if self.has_cycle() {
            return Err(GlyphError::new(codes::FLOW_CYCLE, "graph contains a cycle"));
        }
        let mut indeg: HashMap<&str, usize> =
            self.nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
        for e in &self.edges {
            *indeg.entry(e.to.node.as_str()).or_insert(0) += 1;
        }
        let mut ready: Vec<&str> = self
            .nodes
            .iter()
            .filter(|n| indeg[n.id.as_str()] == 0)
            .map(|n| n.id.as_str())
            .collect();
        let mut out = Vec::with_capacity(self.nodes.len());
        while let Some(id) = ready.first().copied() {
            ready.remove(0);
            out.push(id.to_string());
            for e in self.edges.iter().filter(|e| e.from.node == id) {
                if let Some(d) = indeg.get_mut(e.to.node.as_str()) {
                    *d -= 1;
                    if *d == 0 {
                        ready.push(
                            self.node(&e.to.node)
                                .map(|n| n.id.as_str())
                                .unwrap_or_default(),
                        );
                    }
                }
            }
        }
        if out.len() != self.nodes.len() {
            return Err(GlyphError::new(codes::FLOW_CYCLE, "graph contains a cycle"));
        }
        Ok(out)
    }

    /// All downstream nodes of `id` including itself (what an invalidation of
    /// `id` affects).
    pub fn descendants(&self, id: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut stack = vec![id.to_string()];
        while let Some(cur) = stack.pop() {
            if !out.insert(cur.clone()) {
                continue;
            }
            for e in &self.edges {
                if e.from.node == cur {
                    stack.push(e.to.node.clone());
                }
            }
        }
        out
    }

    /// Validate the whole graph: known kinds, unique ids, valid edge endpoints
    /// and socket types, no cycles, required inputs connected.
    pub fn validate(&self) -> GlyphResult<()> {
        let mut ids = HashSet::new();
        for n in &self.nodes {
            if !ids.insert(n.id.as_str()) {
                return Err(GlyphError::new(
                    codes::INVALID_PARAMETER,
                    format!("duplicate node id '{}'", n.id),
                ));
            }
            let spec = catalog::spec(&n.kind).ok_or_else(|| {
                GlyphError::new(
                    codes::INVALID_PARAMETER,
                    format!("node '{}' has unknown kind '{}'", n.id, n.kind),
                )
            })?;
            for k in n.params.keys() {
                if !spec.params.iter().any(|p| p.key == k) {
                    return Err(GlyphError::new(
                        codes::UNKNOWN_PARAMETER,
                        format!("node '{}' ({}) has unknown parameter '{k}'", n.id, n.kind),
                    ));
                }
            }
        }
        for e in &self.edges {
            if !self.nodes.iter().any(|n| n.id == e.from.node)
                || !self.nodes.iter().any(|n| n.id == e.to.node)
            {
                return Err(GlyphError::new(
                    codes::FLOW_INVALID_GRAPH,
                    "connection references a missing node",
                ));
            }
            let ft = self.socket_type(&e.from, true)?;
            let tt = self.socket_type(&e.to, false)?;
            if !tt.accepts(ft) {
                return Err(GlyphError::new(
                    codes::INVALID_PARAMETER,
                    format!(
                        "edge {}:{} -> {}:{} has incompatible types",
                        e.from.node, e.from.socket, e.to.node, e.to.socket
                    ),
                ));
            }
        }
        let _ = self.topo_order()?;
        for n in &self.nodes {
            let spec = catalog::spec(&n.kind).unwrap();
            if n.bypass {
                continue;
            }
            for i in spec.inputs.iter().filter(|i| !i.optional) {
                if !self
                    .edges
                    .iter()
                    .any(|e| e.to.node == n.id && e.to.socket == i.name)
                {
                    return Err(GlyphError::new(
                        codes::INVALID_PARAMETER,
                        format!(
                            "node '{}' ({}) is missing a connection to '{}'",
                            n.id, n.title, i.name
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        serde_json::to_value(self).unwrap_or(Json::Null)
    }

    pub fn from_json(v: &Json) -> GlyphResult<Self> {
        let g: Graph = serde_json::from_value(v.clone()).map_err(|e| {
            GlyphError::new(codes::INVALID_PARAMETER, format!("invalid graph: {e}"))
        })?;
        if g.version > 1 {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                format!("graph version {} is newer than this app", g.version),
            ));
        }
        g.validate()?;
        Ok(g)
    }

    /// Simple auto-layout in columns by longest path from sources; useful for
    /// "Organise graph".
    pub fn auto_layout(&mut self, col_w: f32, row_h: f32) {
        let Ok(order) = self.topo_order() else { return };
        let mut depth: HashMap<String, usize> = HashMap::new();
        for id in &order {
            let d = self
                .edges
                .iter()
                .filter(|e| e.to.node == *id)
                .filter_map(|e| depth.get(&e.from.node).copied())
                .max()
                .map(|m| m + 1)
                .unwrap_or(0);
            depth.insert(id.clone(), d);
        }
        let mut rows: HashMap<usize, usize> = HashMap::new();
        for id in &order {
            let d = depth.get(id).copied().unwrap_or(0);
            let r = rows.entry(d).or_insert(0);
            if let Some(n) = self.node_mut(id) {
                n.x = 40.0 + d as f32 * col_w;
                n.y = 40.0 + *r as f32 * row_h;
            }
            *r += 1;
        }
    }

    pub fn summary(&self) -> Json {
        json!({ "nodes": self.nodes.len(), "edges": self.edges.len(), "categories": catalog::categories() })
    }
}
