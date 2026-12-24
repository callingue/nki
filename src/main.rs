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
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Check the connection to Docker or Podman.
    EnginePing {
        #[arg(long, env = "NKI_CONTAINER_SOCKET")]
        socket: String,
    },
    /// Run pipeline jobs locally.
    Run {
        #[arg(long)]
        file: Option<PathBuf>,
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

fn read_pipeline(file: &Option<PathBuf>) -> Result<config::Pipeline, String> {
    const PIPELINE_FILE_NAME: &str = "nki";

    let default_file;
    let file = match file.as_deref() {
        Some(path) => path,
        None => {
            let base = Path::new(PIPELINE_FILE_NAME);
            let yml = base.with_extension("yml");
            let yaml = base.with_extension("yaml");

            default_file = match (pipeline_file_exists(&yml)?, pipeline_file_exists(&yaml)?) {
                (true, false) => yml,
                (false, true) => yaml,
                (true, true) => {
                    return Err("both nki.yml and nki.yaml exist; use --file to choose one".into());
                }
                (false, false) => {
                    return Err("neither nki.yml nor nki.yaml was found".into());
                }
            };

            default_file.as_path()
        }
    };

    let input = std::fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;

    config::parse(&input)
        .map_err(|error| format!("invalid pipeline in {}: {error}", file.display()))
}

fn pipeline_file_exists(path: &Path) -> Result<bool, String> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(format!("expected a file at {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("cannot inspect {}: {error}", path.display())),
    }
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
