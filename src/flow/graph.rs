//! Flow graph: nodes, execution path, subflow resolution.

use crate::flow::parse::parse_flow_xml;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct FlowGraph {
    pub start: Option<String>,
    pub nodes: HashMap<String, Node>,
    pub label: String,
    pub process_type: String,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub label: String,
    pub kind: NodeKind,
    pub next: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    ActionCall {
        action_name: String,
        action_type: String,
    },
    Assignment,
    Decision {
        default_connector: Option<String>,
        rules: Vec<(String, String)>,
    },
    RecordLookup { object: String },
    RecordUpdate {
        input_reference: Option<String>,
        fields: Vec<String>,
    },
    RecordCreate {
        object: String,
        fields: Vec<String>,
    },
    Screen,
    Subflow { flow_name: String },
    Loop,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub index: usize,
    pub node_name: String,
    pub label: String,
    pub description: String,
    pub kind: String,
}

#[derive(Serialize)]
pub struct GraphJson {
    pub label: String,
    pub process_type: String,
    pub start: Option<String>,
    pub nodes: Vec<GraphJsonNode>,
}
#[derive(Serialize)]
pub struct GraphJsonNode {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub next: Vec<String>,
}

impl FlowGraph {
    pub fn add_node(&mut self, node: Node) {
        self.nodes.insert(node.name.clone(), node);
    }
    pub fn to_graph_json(&self) -> GraphJson {
        let mut nodes = Vec::new();
        for node in self.nodes.values() {
            nodes.push(GraphJsonNode {
                name: node.name.clone(),
                label: node.label.clone(),
                kind: match &node.kind {
                    NodeKind::ActionCall { .. } => "ActionCall".to_string(),
                    NodeKind::Assignment => "Assignment".to_string(),
                    NodeKind::Decision { .. } => "Decision".to_string(),
                    NodeKind::RecordLookup { .. } => "RecordLookup".to_string(),
                    NodeKind::RecordUpdate { .. } => "RecordUpdate".to_string(),
                    NodeKind::RecordCreate { .. } => "RecordCreate".to_string(),
                    NodeKind::Screen => "Screen".to_string(),
                    NodeKind::Subflow { .. } => "Subflow".to_string(),
                    NodeKind::Loop => "Loop".to_string(),
                },
                next: node.next.clone(),
            });
        }
        GraphJson {
            label: self.label.clone(),
            process_type: self.process_type.clone(),
            start: self.start.clone(),
            nodes,
        }
    }
}

/// Build ordered execution path from start (DFS, visiting each node once per path).
/// Branches (decision outcomes) are flattened: we follow one branch then continue.
pub fn execution_path(graph: &FlowGraph) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut visited = HashSet::new();
    let start = graph
        .start
        .as_ref()
        .cloned()
        .unwrap_or_else(|| String::new());
    if start.is_empty() {
        return steps;
    }
    visit(graph, &start, &mut steps, &mut visited, 0);
    steps
}

fn visit(
    graph: &FlowGraph,
    name: &str,
    steps: &mut Vec<Step>,
    visited: &mut HashSet<String>,
    depth: usize,
) {
    if depth > 500 {
        return;
    }
    if visited.contains(name) {
        return;
    }
    visited.insert(name.to_string());
    let node = match graph.nodes.get(name) {
        Some(n) => n,
        None => return,
    };
    let (kind_str, description) = describe_node(node);
    let index = steps.len() + 1;
    steps.push(Step {
        index,
        node_name: node.name.clone(),
        label: node.label.clone(),
        description: description.clone(),
        kind: kind_str.to_string(),
    });

    for next in &node.next {
        if !next.is_empty() && !visited.contains(next) {
            visit(graph, next, steps, visited, depth + 1);
        }
    }
}

fn describe_node(node: &Node) -> (&'static str, String) {
    match &node.kind {
        NodeKind::ActionCall {
            action_name,
            action_type: _,
        } => (
            "Action",
            format!("{} ({})", node.label, action_name),
        ),
        NodeKind::Assignment => ("Assignment", node.label.clone()),
        NodeKind::Decision { rules, .. } => {
            let conds: Vec<String> = rules.iter().map(|(l, _)| l.clone()).collect();
            let c = if conds.is_empty() {
                "branch".to_string()
            } else {
                conds.join(", ")
            };
            ("Decision", format!("{}: {}", node.label, c))
        }
        NodeKind::RecordLookup { object } => (
            "Record Lookup",
            format!("{} ({})", node.label, object),
        ),
        NodeKind::RecordUpdate { fields, .. } => {
            let f = if fields.is_empty() {
                "record".to_string()
            } else {
                format!("fields: {}", fields.join(", "))
            };
            ("Record Update", format!("{} — {}", node.label, f))
        }
        NodeKind::RecordCreate { object, .. } => (
            "Record Create",
            format!("{} ({})", node.label, object),
        ),
        NodeKind::Screen => ("Screen", node.label.clone()),
        NodeKind::Subflow { flow_name } => (
            "Subflow",
            format!("{} → {}", node.label, flow_name),
        ),
        NodeKind::Loop => ("Loop", node.label.clone()),
    }
}

/// Resolve subflows: for each Subflow node, try to load the child flow from dir and return its execution path.
pub fn resolve_subflows(
    graph: &FlowGraph,
    flow_dir: &Path,
) -> HashMap<String, Vec<Step>> {
    let mut out = HashMap::new();
    for node in graph.nodes.values() {
        if let NodeKind::Subflow { flow_name } = &node.kind {
            let path = find_flow_file(flow_dir, flow_name);
            if let Some(p) = path {
                if let Ok(xml) = std::fs::read_to_string(&p) {
                    if let Ok(parsed) = parse_flow_xml(&xml) {
                        let path_steps = execution_path(&parsed.graph);
                        out.insert(node.name.clone(), path_steps);
                    }
                }
            }
        }
    }
    out
}

fn find_flow_file(dir: &Path, flow_name: &str) -> Option<std::path::PathBuf> {
    for entry in walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if p.is_file() {
            if let Some(stem) = p.file_stem() {
                let s = stem.to_string_lossy();
                let name = s.trim_end_matches(".flow-meta");
                if name == flow_name || s == format!("{}.flow-meta", flow_name) {
                    return Some(p.to_path_buf());
                }
            }
        }
    }
    None
}
