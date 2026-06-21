use std::path::PathBuf;

use clap::Parser;
use url::Url;

#[derive(Parser)]
#[command(name = "minindex", about = "Zcash chain object inventory")]
pub struct Config {
    /// Zebra JSON-RPC endpoint
    #[arg(long, default_value = "http://127.0.0.1:8232")]
    pub rpc_url: Url,

    /// SQLite database path
    #[arg(long, default_value = "minindex.db")]
    pub db: PathBuf,

    /// Blocks fetched in parallel per round
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u32).range(1..=512))]
    pub batch_size: u32,
}
