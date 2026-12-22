mod config;
mod engine;
mod plan;
mod runner;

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
    /// Check the connection to Docker or Podman.
    EnginePing {
        #[arg(long, env = "NKI_CONTAINER_SOCKET")]
        socket: String,
    },
    /// Run pipeline jobs locally.
    Run {
        #[arg(long, default_value = "nki.yaml")]
        file: PathBuf,
        #[arg(long, env = "NKI_CONTAINER_SOCKET")]
        socket: String,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), String> {
    match Cli::parse().command {
        Command::Plan { file } => show_plan(&read_pipeline(&file)?),
        Command::Run { file, socket } => runner::run(&read_pipeline(&file)?, &socket).await,
        Command::EnginePing { socket } => {
            engine::connect(&socket).await?;
            println!("Connected to container engine at {socket}");
            Ok(())
        }
    }
}

fn read_pipeline(file: &Path) -> Result<config::Pipeline, String> {
    let input = std::fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;

    config::parse(&input)
        .map_err(|error| format!("invalid pipeline in {}: {error}", file.display()))
}

fn show_plan(pipeline: &config::Pipeline) -> Result<(), String> {
    let order = plan::ordered_jobs(pipeline)?;

    for name in order {
        let job = &pipeline.jobs[name];

        if job.needs.is_empty() {
            println!("{name}");
        } else {
            println!("{name} <- {}", job.needs.join(", "));
        }
    }

    Ok(())
}
