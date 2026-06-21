use std::path::PathBuf;
use std::sync::Arc;

use url::Url;

use crate::profiler::adhoc::AdHocProfiler;
use crate::source::zebra_rpc::ZebraRpc;
use crate::store::sqlite::SqliteStore;

#[derive(clap::Args)]
pub struct Args {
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

pub fn run(args: Args) {
    let source = Arc::new(ZebraRpc::new(&args.rpc_url));
    let profiler = Arc::new(AdHocProfiler);
    let mut store = SqliteStore::open(&args.db).expect("failed to open database");

    crate::indexer::run(source, profiler, &mut store, args.workers, args.batch_size);
}
