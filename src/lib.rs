pub mod flow;
pub mod output;

pub use flow::{build_summary, FlowGraph, FlowSummary, ParsedFlow};
pub use output::{Format, write_output};

use anyhow::Result;
use std::path::Path;

/// Parse a flow from XML file path and build the execution map.
pub fn parse_flow_file(path: &Path) -> Result<ParsedFlow> {
    let xml = std::fs::read_to_string(path)?;
    flow::parse_flow_xml(&xml)
}

/// Parse flows from a directory (all *.flow-meta.xml files).
pub fn parse_flow_dir(path: &Path) -> Result<Vec<(String, ParsedFlow)>> {
    let mut results = Vec::new();
    for entry in walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension() {
                if ext == "xml" {
                    if let Some(stem) = p.file_stem() {
                        let s = stem.to_string_lossy();
                        if s.ends_with(".flow-meta") {
                            if let Ok(parsed) = parse_flow_file(p) {
                                let name = s.trim_end_matches(".flow-meta").to_string();
                                results.push((name, parsed));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(results)
}
