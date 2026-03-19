//! Parse Salesforce Flow metadata XML into a FlowGraph.

use crate::flow::graph::{FlowGraph, Node, NodeKind};
use anyhow::Result;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::Cursor;

const _NS: &str = "http://soap.sforce.com/2006/04/metadata";

pub fn parse_flow_xml(xml: &str) -> Result<crate::flow::ParsedFlow> {
    let mut graph = FlowGraph {
        start: None,
        nodes: HashMap::new(),
        label: String::new(),
        process_type: String::new(),
    };

    let mut reader = Reader::from_reader(Cursor::new(xml));
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut depth = 0u32;
    let mut path: Vec<String> = Vec::new();

    // Current element being parsed (for multi-child elements like actionCalls)
    let mut current_node_kind: Option<&'static str> = None;
    let mut current_name = String::new();
    let mut current_label = String::new();
    let mut current_connector: Option<String> = None;
    let mut current_default_connector: Option<String> = None;
    let mut current_rules: Vec<(String, String)> = Vec::new(); // (label, target)
    let mut current_object: Option<String> = None;
    let mut current_action_name = String::new();
    let mut current_action_type = String::new();
    let mut current_input_ref: Option<String> = None;
    let mut current_subflow_ref: Option<String> = None;
    let mut current_input_assignments: Vec<String> = Vec::new(); // "Object.Field" or "Object"
    let mut in_rule = false;
    let mut rule_label = String::new();
    let mut rule_connector: Option<String> = None;
    let mut in_input_assignment = false;
    let mut assignment_field: Option<String> = None;

    let mut flow_label = String::new();
    let mut process_type = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                depth += 1;
                let name = e.name().as_ref().to_vec();
                let local = strip_ns(&name);
                path.push(local.to_string());

                match (depth, path.last().map(|s| s.as_str())) {
                    (2, Some("label")) => {}
                    (2, Some("processType")) => {}
                    (2, Some("start")) => {}
                    (_, Some("actionCalls")) => {
                        current_node_kind = Some("actionCalls");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_action_name.clear();
                        current_action_type.clear();
                    }
                    (_, Some("assignments")) => {
                        current_node_kind = Some("assignments");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                    }
                    (_, Some("decisions")) => {
                        current_node_kind = Some("decisions");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_default_connector = None;
                        current_rules.clear();
                    }
                    (_, Some("recordLookups")) => {
                        current_node_kind = Some("recordLookups");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_object = None;
                    }
                    (_, Some("recordUpdates")) => {
                        current_node_kind = Some("recordUpdates");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_input_ref = None;
                        current_input_assignments.clear();
                    }
                    (_, Some("recordCreates")) => {
                        current_node_kind = Some("recordCreates");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_object = None;
                        current_input_assignments.clear();
                    }
                    (_, Some("screens")) => {
                        current_node_kind = Some("screens");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                    }
                    (_, Some("subflows")) => {
                        current_node_kind = Some("subflows");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                        current_subflow_ref = None;
                    }
                    (_, Some("flowName")) => {}
                    (_, Some("loops")) => {
                        current_node_kind = Some("loops");
                        current_name.clear();
                        current_label.clear();
                        current_connector = None;
                    }
                    (_, Some("rules")) => in_rule = true,
                    (_, Some("inputAssignments")) => in_input_assignment = true,
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name().as_ref().to_vec();
                let local = strip_ns(&name);
                match (current_node_kind, local) {
                    (Some("actionCalls"), "actionCalls") => {
                        let kind = NodeKind::ActionCall {
                            action_name: current_action_name.clone(),
                            action_type: current_action_type.clone(),
                        };
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("assignments"), "assignments") => {
                        let kind = NodeKind::Assignment;
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("decisions"), "decisions") => {
                        let kind = NodeKind::Decision {
                            default_connector: current_default_connector.clone(),
                            rules: current_rules.clone(),
                        };
                        let mut next: Vec<String> = current_connector.clone().into_iter().collect();
                        next.extend(current_default_connector.clone());
                        for (_, t) in &current_rules {
                            next.push(t.clone());
                        }
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("recordLookups"), "recordLookups") => {
                        let kind = NodeKind::RecordLookup {
                            object: current_object.clone().unwrap_or_default(),
                        };
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("recordUpdates"), "recordUpdates") => {
                        let kind = NodeKind::RecordUpdate {
                            input_reference: current_input_ref.clone(),
                            fields: current_input_assignments.clone(),
                        };
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("recordCreates"), "recordCreates") => {
                        let kind = NodeKind::RecordCreate {
                            object: current_object.clone().unwrap_or_default(),
                            fields: current_input_assignments.clone(),
                        };
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("screens"), "screens") => {
                        let kind = NodeKind::Screen;
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("subflows"), "subflows") => {
                        let flow_ref = current_subflow_ref.clone().unwrap_or_else(|| current_label.clone());
                        let kind = NodeKind::Subflow {
                            flow_name: flow_ref,
                        };
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (Some("loops"), "loops") => {
                        let kind = NodeKind::Loop;
                        let next = current_connector.clone().into_iter().collect();
                        graph.add_node(Node {
                            name: current_name.clone(),
                            label: current_label.clone(),
                            kind,
                            next,
                        });
                        current_node_kind = None;
                    }
                    (_, "rules") => in_rule = false,
                    (_, "inputAssignments") => in_input_assignment = false,
                    (_, "start") => {}
                    _ => {}
                }
                if local == "rules" && in_rule {
                    if let Some(t) = rule_connector.take() {
                        current_rules.push((rule_label.clone(), t));
                    }
                    rule_label.clear();
                    in_rule = false;
                }
                if local == "inputAssignments" && in_input_assignment {
                    if let Some(f) = assignment_field.take() {
                        current_input_assignments.push(f);
                    }
                    in_input_assignment = false;
                }
                path.pop();
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Empty(_)) => {
                // Empty element: no Start was emitted, so we don't alter path/depth
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().trim().to_string();
                if text.is_empty() {
                    buf.clear();
                    continue;
                }
                let full = path.join("/");
                if full.ends_with("label") && depth >= 2 {
                    if current_node_kind.is_some() {
                        current_label = text.clone();
                    } else if path.len() == 2 {
                        flow_label = text.clone();
                    }
                } else if full.ends_with("processType") {
                    process_type = text.clone();
                } else if full.ends_with("name") && current_node_kind.is_some() && !in_rule {
                    current_name = text.clone();
                } else if full.ends_with("targetReference") {
                    if path.iter().rev().nth(1).map(|s| s.as_str()) == Some("defaultConnector") {
                        current_default_connector = Some(text.clone());
                    } else if in_rule {
                        rule_connector = Some(text.clone());
                    } else {
                        current_connector = Some(text.clone());
                    }
                } else if full.ends_with("object") {
                    current_object = Some(text.clone());
                } else if full.ends_with("actionName") {
                    current_action_name = text.clone();
                } else if full.ends_with("actionType") {
                    current_action_type = text.clone();
                } else if full.ends_with("inputReference") {
                    current_input_ref = Some(text.clone());
                } else if full.ends_with("flowName") {
                    current_subflow_ref = Some(text.clone());
                } else if full.ends_with("name") && current_node_kind == Some("subflows") && current_subflow_ref.is_none() {
                    current_subflow_ref = Some(text.clone());
                } else if in_input_assignment && full.ends_with("field") {
                    assignment_field = Some(text.clone());
                } else if in_rule && path.iter().rev().nth(1).map(|s| s.as_str()) == Some("label") {
                    rule_label = text.clone();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow::anyhow!("XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    // Re-read for start connector and label/processType (simplified: we may have missed some text in mixed content)
    let mut reader2 = Reader::from_reader(Cursor::new(xml));
    reader2.config_mut().trim_text(true);
    let mut buf2 = Vec::new();
    let mut path2: Vec<String> = Vec::new();
    let mut in_start = false;
    let mut start_target: Option<String> = None;
    loop {
        match reader2.read_event_into(&mut buf2) {
            Ok(Event::Start(e)) => {
                path2.push(strip_ns(e.name().as_ref()).to_string());
                if path2.last().map(|s| s.as_str()) == Some("start") {
                    in_start = true;
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name().as_ref().to_vec();
                let local = strip_ns(&name);
                if local == "start" {
                    in_start = false;
                }
                path2.pop();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().trim().to_string();
                if in_start && path2.last().map(|s| s.as_str()) == Some("targetReference") && !text.is_empty() {
                    start_target = Some(text.clone());
                }
                if path2.len() == 2 {
                    if path2.last().map(|s| s.as_str()) == Some("label") && flow_label.is_empty() {
                        flow_label = text.clone();
                    }
                    if path2.last().map(|s| s.as_str()) == Some("processType") && process_type.is_empty() {
                        process_type = text;
                    }
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
        buf2.clear();
    }
    if let Some(t) = start_target {
        graph.start = Some(t);
    }
    graph.label = if flow_label.is_empty() { "Flow".to_string() } else { flow_label };
    graph.process_type = if process_type.is_empty() { "Flow".to_string() } else { process_type };

    let modified_fields = crate::flow::fields::modified_fields(&graph);
    Ok(crate::flow::ParsedFlow {
        label: graph.label.clone(),
        process_type: graph.process_type.clone(),
        graph,
        modified_fields,
    })
}

fn strip_ns(name: &[u8]) -> &str {
    let s = std::str::from_utf8(name).unwrap_or("");
    if let Some(i) = s.find('}') {
        &s[i + 1..]
    } else {
        s
    }
}
