//! Output formats: text, Markdown, Mermaid, JSON.

use crate::flow::{FlowSummary, Step};
use serde::Serialize;
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    Text,
    Markdown,
    Mermaid,
    Json,
    GraphJson,
}

#[derive(Serialize)]
struct JsonOutput {
    label: String,
    process_type: String,
    execution_path: Vec<JsonStep>,
    modified_fields: Vec<String>,
    subflow_details: std::collections::HashMap<String, Vec<JsonStep>>,
    impacted_objects: JsonImpactedObjects,
}

#[derive(Serialize)]
struct JsonImpactedObjects {
    read: Vec<String>,
    created: Vec<String>,
    updated_fields: std::collections::HashMap<String, Vec<String>>,
}

#[derive(Serialize)]
struct JsonStep {
    index: usize,
    node_name: String,
    label: String,
    description: String,
    kind: String,
}

fn step_to_json(s: &Step) -> JsonStep {
    JsonStep {
        index: s.index,
        node_name: s.node_name.clone(),
        label: s.label.clone(),
        description: s.description.clone(),
        kind: s.kind.clone(),
    }
}

pub fn write_output(summary: &FlowSummary, format: Format, w: impl Write) -> anyhow::Result<()> {
    match format {
        Format::Text => write_text(summary, w),
        Format::Markdown => write_markdown(summary, w),
        Format::Mermaid => write_mermaid(summary, w),
        Format::Json => write_json(summary, w),
        Format::GraphJson => unreachable!("graph-json is handled in main, not in write_output"),

    }
}

fn write_text(summary: &FlowSummary, w: impl Write) -> anyhow::Result<()> {
    
    let mut w = std::io::BufWriter::new(w);
    writeln!(w, "Flow: {}", summary.label)?;
    writeln!(w, "Type: {}", summary.process_type)?;
    writeln!(w)?;
    writeln!(w, "Execution path:")?;
    for step in &summary.execution_path {
        writeln!(w, "{}. {}", step.index, step.description)?;
    }
    if !summary.modified_fields.is_empty() {
        writeln!(w)?;
        writeln!(w, "Fields modified by this flow:")?;
        for f in &summary.modified_fields {
            writeln!(w, "  {}", f)?;
        }
    }
    for (subflow_node, steps) in &summary.subflow_details {
        writeln!(w)?;
        writeln!(w, "Subflow detected: {} — Actions inside:", subflow_node)?;
        for step in steps {
            writeln!(w, "  - {}", step.description)?;
        }
    }
    let io = &summary.impacted_objects;
    if !io.read.is_empty() || !io.created.is_empty() || !io.updated_fields.is_empty() {
        writeln!(w)?;
        writeln!(w, "Impacted objects:")?;
        if !io.read.is_empty() {
            writeln!(w, "  Read: {}", io.read.iter().cloned().collect::<Vec<_>>().join(", "))?;
        }
        if !io.created.is_empty() {
            writeln!(w, "  Created: {}", io.created.iter().cloned().collect::<Vec<_>>().join(", "))?;
        }
        if !io.updated_fields.is_empty() {
            writeln!(w, "  Updated:")?;
            for (obj, fields) in &io.updated_fields {
                let fields = fields.iter().cloned().collect::<Vec<_>>().join(", ");
                if fields.is_empty() {
                    writeln!(w, "    - {}", obj)?;
                } else {
                    writeln!(w, "    - {}: {}", obj, fields)?;
                }
            }
        }
    }
    Ok(())
}

fn write_markdown(summary: &FlowSummary, w: impl Write) -> anyhow::Result<()> {
    let mut w = std::io::BufWriter::new(w);
    writeln!(w, "# {}", summary.label)?;
    writeln!(w)?;
    writeln!(w, "**Type:** {}", summary.process_type)?;
    writeln!(w)?;
    writeln!(w, "## Execution path")?;
    writeln!(w)?;
    for step in &summary.execution_path {
        writeln!(w, "{}. {}", step.index, step.description)?;
    }
    if !summary.modified_fields.is_empty() {
        writeln!(w)?;
        writeln!(w, "## Fields modified")?;
        writeln!(w)?;
        for f in &summary.modified_fields {
            writeln!(w, "- `{}`", f)?;
        }
    }
    for (subflow_node, steps) in &summary.subflow_details {
        writeln!(w)?;
        writeln!(w, "## Subflow: {} — Actions inside", subflow_node)?;
        writeln!(w)?;
        for step in steps {
            writeln!(w, "- {}", step.description)?;
        }
    }
    let io = &summary.impacted_objects;
    if !io.read.is_empty() || !io.created.is_empty() || !io.updated_fields.is_empty() {
        writeln!(w)?;
        writeln!(w, "## Impacted objects")?;
        writeln!(w)?;

        if !io.read.is_empty() {
            writeln!(w, "### Read")?;
            for o in &io.read {
                writeln!(w, "- `{}`", o)?;
            }
            writeln!(w)?;
        }

        if !io.created.is_empty() {
            writeln!(w, "### Created")?;
            for o in &io.created {
                writeln!(w, "- `{}`", o)?;
            }
            writeln!(w)?;
        }

        if !io.updated_fields.is_empty() {
            writeln!(w, "### Updated")?;
            for (obj, fields) in &io.updated_fields {
                let fields = fields.iter().cloned().collect::<Vec<_>>().join(", ");
                if fields.is_empty() {
                    writeln!(w, "- `{}`", obj)?;
                } else {
                    writeln!(w, "- `{}`: {}", obj, fields)?;
                }
            }
        }
    }
    Ok(())
}

fn write_mermaid(summary: &FlowSummary, w: impl Write) -> anyhow::Result<()> {
    let mut w = std::io::BufWriter::new(w);
    writeln!(w, "flowchart TD")?;
    let start_id = "start";
    if let Some(first) = summary.execution_path.first() {
        let first_id = mermaid_id(&first.node_name);
        writeln!(w, "    {}[Start]", start_id)?;
        writeln!(w, "    {}[\"{}\"]", first_id, escape_mermaid(&first.description))?;
        writeln!(w, "    {} --> {}", start_id, first_id)?;
    }
    for (i, step) in summary.execution_path.iter().enumerate() {
        let id = mermaid_id(&step.node_name);
        if i > 0 {
            let prev_id = mermaid_id(&summary.execution_path[i - 1].node_name);
            writeln!(w, "    {} --> {}", prev_id, id)?;
        }
        if i == 0 {
            continue;
        }
        writeln!(w, "    {}[\"{}\"]", id, escape_mermaid(&step.description))?;
    }
    Ok(())
}

fn mermaid_id(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}

fn escape_mermaid(s: &str) -> String {
    s.replace('"', "#quot;").replace('\n', " ")
}

fn write_json(summary: &FlowSummary, w: impl Write) -> anyhow::Result<()> {
    let impacted_objects = JsonImpactedObjects {
        read: summary.impacted_objects.read.iter().cloned().collect(),
        created: summary.impacted_objects.created.iter().cloned().collect(),
        updated_fields: summary
            .impacted_objects
            .updated_fields
            .iter()
            .map(|(obj, fields)| (obj.clone(), fields.iter().cloned().collect()))
            .collect(),
    };
    let out = JsonOutput {
        label: summary.label.clone(),
        process_type: summary.process_type.clone(),
        execution_path: summary
            .execution_path
            .iter()
            .map(step_to_json)
            .collect(),
        modified_fields: summary.modified_fields.clone(),
        subflow_details: summary
            .subflow_details
            .iter()
            .map(|(k, v)| (k.clone(), v.iter().map(step_to_json).collect()))
            .collect(),
            impacted_objects,
    };
    
    serde_json::to_writer_pretty(w, &out)?;
    Ok(())
}


