mod cli;
mod cost_model;
mod indexer;
mod model;
mod profiler;
mod source;
mod store;
mod worker;

use std::sync::Arc;

use clap::Parser;

fn main() {
    tracing_subscriber::fmt().json().init();

    let config = cli::Config::parse();

    let source: Arc<dyn source::ChainSource> =
        Arc::new(source::zebra_rpc::ZebraRpc::new(&config.rpc_url));
    let profiler: Arc<dyn profiler::BlockProfiler> =
        Arc::new(profiler::adhoc::AdHocProfiler);
    let mut store =
        store::sqlite::SqliteStore::open(&config.db).expect("failed to open database");

    indexer::run(source, profiler, &mut store, config.workers, config.batch_size);
}
