mod engine;
mod signal;

use std::path::PathBuf;

use care_core::config::StreamConfig;
use care_core::config::StreamMode;
use clap::Parser;
use engine::Engine;

/// care-video streaming engine — RTSP in → FLV → RTSP/RTMP out
#[derive(Parser, Debug)]
#[command(name = "care-engine", version = "0.1.0")]
struct Cli {
    /// Path to TOML configuration file
    #[arg(short, long, default_value = "config/default.toml")]
    config: PathBuf,

    /// Streaming mode (default from config)
    #[arg(long)]
    mode: Option<String>,

    /// Disable serving (record + events only)
    #[arg(long)]
    no_serve: bool,

    /// Directory for recordings (default: recordings/)
    #[arg(long, default_value = "recordings")]
    recordings_dir: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    let config_str = std::fs::read_to_string(&cli.config)?;
    let mut stream_config: StreamConfig = toml::from_str(&config_str)?;

    if let Some(ref mode_str) = cli.mode {
        stream_config.mode = match mode_str.as_str() {
            "passthrough" => StreamMode::Passthrough,
            "processing" => StreamMode::Processing,
            other => anyhow::bail!("unknown mode: {other}"),
        };
    }

    let engine = Engine {
        stream_config,
        no_serve: cli.no_serve,
        recordings_dir: cli.recordings_dir,
    };

    tracing::info!("care-engine starting...");
    engine.run().await?;

    Ok(())
}
