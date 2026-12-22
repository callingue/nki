mod config;
mod plan;

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show jobs and their declared dependencies.
    Plan {
        #[arg(long, default_value = "nki.yaml")]
        file: PathBuf,
    },
}

fn main() -> Result<(), String> {
    match Cli::parse().command {
        Command::Plan { file } => show_plan(&file),
    }
}

fn show_plan(file: &Path) -> Result<(), String> {
    let input = std::fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;

    let pipeline = config::parse(&input)
        .map_err(|error| format!("invalid pipeline in {}: {error}", file.display()))?;

    plan::validate_dependencies(&pipeline)?;

    for (name, job) in &pipeline.jobs {
        if job.needs.is_empty() {
            println!("{name}");
        } else {
            println!("{name} <- {}", job.needs.join(", "));
        }
    }

    Ok(())
}
