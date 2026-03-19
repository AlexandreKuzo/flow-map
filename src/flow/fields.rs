//! Extract modified fields from recordUpdates and recordCreates.

use crate::flow::graph::{FlowGraph, NodeKind};
use std::collections::{BTreeMap, BTreeSet};
use crate::flow::ImpactedObjects;

/// Collect list of Object.Field or Object (for record create) modified by this flow.
pub fn modified_fields(graph: &FlowGraph) -> Vec<String> {
    let mut out = Vec::new();
    for node in graph.nodes.values() {
        match &node.kind {
            NodeKind::RecordUpdate {
                input_reference,
                fields,
            } => {
                // inputReference might be like "recordVariable" - we don't have object name in XML easily
                let obj = input_reference
                    .as_deref()
                    .unwrap_or("Record")
                    .split('.')
                    .next()
                    .unwrap_or("Record");
                for f in fields {
                    if !f.is_empty() {
                        out.push(format!("{}.{}", obj, f));
                    }
                }
                if fields.is_empty() && input_reference.is_some() {
                    out.push(input_reference.as_deref().unwrap_or("Record").to_string());
                }
            }
            NodeKind::RecordCreate { object, fields } => {
                let obj = if object.is_empty() { "Record" } else { object.as_str() };
                for f in fields {
                    if !f.is_empty() {
                        out.push(format!("{}.{}", obj, f));
                    }
                }
                if fields.is_empty() && !object.is_empty() {
                    out.push(format!("{}.Created", object));
                }
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn impacted_objects(graph: &FlowGraph) -> ImpactedObjects {
    let mut out = ImpactedObjects {
        read: BTreeSet::new(),
        created: BTreeSet::new(),
        updated_fields: BTreeMap::new(),
    };

    for node in graph.nodes.values() {
        match &node.kind {
            NodeKind::RecordLookup { object } => {
                if !object.is_empty() { out.read.insert(object.clone()); }
            }
            NodeKind::RecordCreate { object, fields } => {
                if !object.is_empty() { out.created.insert(object.clone()); }
                // Optionnel: remplir updated_fields[object] avec fields si tu veux aussi les champs créés
            }
            NodeKind::RecordUpdate { fields, input_reference: _ } => {
                for f in fields {
                    // f peut être "Obj.Field" ou "Obj"
                    if let Some((obj, field)) = f.split_once('.') {
                        out.updated_fields.entry(obj.to_string()).or_default().insert(field.to_string());
                    } else if !f.is_empty() {
                        out.updated_fields.entry(f.clone()).or_default();
                    }
                }
            }
            _ => {}
        }
    }
    out
}
