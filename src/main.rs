//! flow-map CLI: Salesforce Flow Execution Map

use anyhow::Result;
use clap::Parser;
use flow_map::{output::Format, parse_flow_file, flow::build_summary, write_output};
use std::path::PathBuf;
use serde_json;

#[derive(Parser)]
#[command(name = "flow-map")]
#[command(about = "Turn Salesforce Flow metadata into readable execution paths", long_about = None)]
struct Cli {
    /// Path to a .flow-meta.xml file or directory containing flows
    #[arg(value_name = "PATH")]
    input: PathBuf,

    /// Output format
    #[arg(value_enum, short, long, default_value = "text")]
    format: Format,

    /// Directory to resolve subflows (default: same as input directory when input is a file)
    #[arg(short = 'd', long)]
    flow_dir: Option<PathBuf>,

    /// Write Mermaid output to this file (only when --format mermaid)
    #[arg(long)]
    output: Option<PathBuf>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let flow_dir = cli.flow_dir.or_else(|| {
        cli.input.parent().map(|p| p.to_path_buf())
    });

    if cli.input.is_file() {
        let parsed = parse_flow_file(&cli.input)?;
    // Choix du writer (stdout ou fichier) – ça reste pareil
    let out: Box<dyn std::io::Write> = if let Some(path) = &cli.output {
        Box::new(std::fs::File::create(path)?)
    } else {
        Box::new(std::io::stdout())
    };
    match cli.format {
        // 1) Cas spécial pour le graphe brut
        Format::GraphJson => {
            let graph_json = flow_map::flow::build_graph_json(&parsed);
            serde_json::to_writer_pretty(out, &graph_json)?;
        }
        // 2) Tous les autres formats gardent le comportement existant
        other => {
            let summary = build_summary(&parsed, flow_dir.as_deref());
            write_output(&summary, other, out)?;
        }
    }
    return Ok(());
    }

    if cli.input.is_dir() {
        let flows = flow_map::parse_flow_dir(&cli.input)?;
        for (name, parsed) in flows {
            let summary = build_summary(&parsed, Some(&cli.input));
            println!("## Flow: {}", name);
            let out: Box<dyn std::io::Write> = Box::new(std::io::stdout());
            write_output(&summary, cli.format, out)?;
            println!();
        }
        return Ok(());
    }

    anyhow::bail!("Input must be a file or directory: {}", cli.input.display())
}
