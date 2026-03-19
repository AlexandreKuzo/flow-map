use std::collections::{BTreeMap, BTreeSet};

mod parse;
mod graph;
mod fields;

#[cfg(test)]
mod parse_tests;

pub use parse::parse_flow_xml;
pub use graph::{FlowGraph, Node, NodeKind, Step, GraphJson, GraphJsonNode};
pub use fields::{modified_fields, impacted_objects};

use std::collections::HashMap;

/// Parsed flow with graph and metadata.
#[derive(Debug, Clone)]
pub struct ParsedFlow {
    pub label: String,
    pub process_type: String,
    pub graph: FlowGraph,
    pub modified_fields: Vec<String>,
}

/// Build execution path and optional subflow expansion from a parsed flow.
/// flow_dir: path to directory containing other flow-meta.xml files for subflow resolution.
pub fn build_summary(
    flow: &ParsedFlow,
    flow_dir: Option<&std::path::Path>,
) -> FlowSummary {
    let path = graph::execution_path(&flow.graph);
    let subflow_details = if let Some(dir) = flow_dir {
        graph::resolve_subflows(&flow.graph, dir)
    } else {
        HashMap::new()
    };
    FlowSummary {
        label: flow.label.clone(),
        process_type: flow.process_type.clone(),
        execution_path: path,
        modified_fields: flow.modified_fields.clone(),
        subflow_details,
        impacted_objects: fields::impacted_objects(&flow.graph),
    }
}

pub fn build_graph_json(flow: &ParsedFlow) -> GraphJson {
    flow.graph.to_graph_json()
}

/// Summary for output: execution path, modified fields, subflow details.
#[derive(Debug, Clone)]
pub struct FlowSummary {
    pub label: String,
    pub process_type: String,
    pub execution_path: Vec<Step>,
    pub modified_fields: Vec<String>,
    pub subflow_details: HashMap<String, Vec<Step>>,
    pub impacted_objects: ImpactedObjects,
}


#[derive(Debug, Clone)]
pub struct ImpactedObjects {
    pub read : BTreeSet<String>,
    pub created : BTreeSet<String>,
    pub updated_fields: BTreeMap<String, BTreeSet<String>>,
}
