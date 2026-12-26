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
    ReplayDemo,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Probe => commands::probe::run(),
        Commands::ProbeAudio => commands::probe_audio::run(),
        Commands::CheckLoopback { url } => commands::check_loopback::run(&url),
        Commands::ReplayDemo => commands::replay_demo::run(),
    }
}
