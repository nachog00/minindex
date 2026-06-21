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

use cost_model::CostModel;
use store::IndexStore;

fn main() {
    tracing_subscriber::fmt().json().init();

    let cli = cli::Cli::parse();

    match cli.command {
        cli::Command::Sync(args) => {
            let source: Arc<dyn source::ChainSource> =
                Arc::new(source::zebra_rpc::ZebraRpc::new(&args.rpc_url));
            let profiler: Arc<dyn profiler::BlockProfiler> =
                Arc::new(profiler::adhoc::AdHocProfiler);
            let mut store = store::sqlite::SqliteStore::open(&args.db)
                .expect("failed to open database");

            indexer::run(source, profiler, &mut store, args.workers, args.batch_size);
        }
        cli::Command::Predict(args) => {
            let store = store::sqlite::SqliteStore::open(&args.db)
                .expect("failed to open database");

            let end = args.to.unwrap_or_else(|| {
                store
                    .last_height()
                    .expect("failed to query last height")
                    .expect("index is empty")
            });

            let profile = store
                .range_profile(args.from, end)
                .expect("failed to query range");

            let model = cost_model::zaino_v1::ZainoV1;
            let predicted = model.predict(&profile);

            println!("Range: {} → {}", args.from, end);
            println!("Blocks: {}", profile.blocks);
            println!("Transactions: {}", profile.txs);
            println!("Transparent: {} vins, {} vouts", profile.vins, profile.vouts);
            println!(
                "Sapling: {} spends, {} outputs",
                profile.sapling_spends, profile.sapling_outputs
            );
            println!("Orchard: {} actions", profile.orchard_actions);
            println!("Sprout: {} joinsplits", profile.sprout_joinsplits);
            println!();
            println!(
                "Predicted Zaino V1 DB size: {:.2} GB",
                predicted as f64 / 1_000_000_000.0
            );
        }
    }
}
