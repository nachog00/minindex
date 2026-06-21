use std::path::PathBuf;

use clap::{Parser, Subcommand};
use url::Url;

#[derive(Parser)]
#[command(name = "minindex", about = "Zcash chain object inventory")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Build the chain index by syncing from a zebra node
    Sync(SyncArgs),

    /// Predict DB size using a cost model against the index
    Predict(PredictArgs),
}

#[derive(clap::Args)]
pub struct SyncArgs {
    /// Zebra JSON-RPC endpoint
    #[arg(long, default_value = "http://127.0.0.1:8232")]
    pub rpc_url: Url,

    /// SQLite database path
    #[arg(long, default_value = "minindex.db")]
    pub db: PathBuf,

    /// Number of persistent RPC worker threads
    #[arg(long, default_value_t = 16, value_parser = clap::value_parser!(u32).range(1..=128))]
    pub workers: u32,

    /// Blocks written to SQLite per transaction
    #[arg(long, default_value_t = 128, value_parser = clap::value_parser!(u32).range(1..=4096))]
    pub batch_size: u32,
}

#[derive(clap::Args)]
pub struct PredictArgs {
    /// SQLite database path
    #[arg(long, default_value = "minindex.db")]
    pub db: PathBuf,

    /// Start height (default: genesis)
    #[arg(long, default_value_t = 0)]
    pub from: u32,

    /// End height (default: latest in index)
    #[arg(long)]
    pub to: Option<u32>,
}
