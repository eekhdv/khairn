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
    /// List locally installed LiteRT-LM, llama.cpp, and whisper.cpp model bundles.
    Models {
        /// Optional override directory to scan instead of $XDG_DATA_HOME/khairn/models.
        #[arg(long)]
        dir: Option<String>,
    },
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
    /// Index a local file or folder into an ephemeral SQLite store and run grounded Q&A.
    RagDemo {
        /// Local file or directory path to index.
        path: String,
        /// Question to answer from indexed local sources.
        question: String,
        /// Optional override directory for local model bundles instead of $XDG_DATA_HOME/khairn/models.
        #[arg(long)]
        models_dir: Option<String>,
    },
    /// Benchmark discovered local STT backends (whisper.cpp, tinyasr, Parakeet) on a WAV manifest.
    BenchStt {
        /// Path to manifest.json describing evaluation clips and reference transcripts.
        manifest: String,
        /// Optional override directory for local STT models instead of $XDG_DATA_HOME/khairn/models.
        #[arg(long)]
        models_dir: Option<String>,
        /// Backends to run: all, whisper, tinyasr, or parakeet.
        #[arg(long, default_value = "all")]
        backends: String,
        /// Worker threads passed to engines that support it.
        #[arg(long, default_value_t = 4)]
        threads: usize,
        /// Output format: markdown, json, or table.
        #[arg(long, default_value = "markdown")]
        format: String,
        /// Optional global context prompt/hotwords for context-biasing comparison.
        #[arg(long)]
        context_prompt: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Probe => commands::probe::run(),
        Commands::Models { dir } => commands::models::run(dir.as_deref()),
        Commands::ProbeAudio => commands::probe_audio::run(),
        Commands::CheckLoopback { url } => commands::check_loopback::run(&url),
        Commands::ReplayDemo { endpoint, model } => {
            commands::replay_demo::run(endpoint.as_deref(), model.as_deref())
        }
        Commands::RagDemo {
            path,
            question,
            models_dir,
        } => commands::rag_demo::run(&path, &question, models_dir.as_deref()),
        Commands::BenchStt {
            manifest,
            models_dir,
            backends,
            threads,
            format,
            context_prompt,
        } => commands::bench_stt::run(
            &manifest,
            models_dir.as_deref(),
            &backends,
            threads,
            &format,
            context_prompt.as_deref(),
        ),
    }
}
