mod commands;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "khairn",
    about = "Headless CLI for Khairn local meeting companion"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Probe host CPU/OS attributes and print recommended hardware profile.
    Probe,
    /// Probe Linux PipeWire / PulseAudio dual-channel sources and echo-cancel status.
    ProbeAudio,
    /// Validate an inference server URL against Khairn's loopback-only policy.
    CheckLoopback { url: String },
    /// Run a deterministic end-to-end offline replay -> STT -> notes -> Markdown demo.
    ReplayDemo {
        /// Optional strictly-loopback Ollama endpoint (e.g. http://127.0.0.1:11434).
        #[arg(long)]
        endpoint: Option<String>,
        /// Optional model tag when using --endpoint (default: gemma4:e4b).
        #[arg(long)]
        model: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Probe => commands::probe::run(),
        Commands::ProbeAudio => commands::probe_audio::run(),
        Commands::CheckLoopback { url } => commands::check_loopback::run(&url),
        Commands::ReplayDemo { endpoint, model } => {
            commands::replay_demo::run(endpoint.as_deref(), model.as_deref())
        }
    }
}
