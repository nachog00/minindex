mod cli;
mod indexer;
mod model;
mod parser;
mod rpc;
mod sqlite;

use clap::Parser;

fn main() {
    tracing_subscriber::fmt().json().init();

    let config = cli::Config::parse();
    let source = rpc::RpcSource::new(&config.rpc_url, config.workers);
    let mut store = sqlite::SqliteStore::open(&config.db).expect("failed to open database");

    indexer::run(&source, &mut store, config.batch_size);
}
