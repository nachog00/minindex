use std::path::PathBuf;

use crate::cost_model::zaino_v1::ZainoV1;
use crate::cost_model::CostModel;
use crate::store::sqlite::SqliteStore;
use crate::store::IndexStore;

#[derive(clap::Args)]
pub struct Args {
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

pub fn run(args: Args) {
    let store = SqliteStore::open(&args.db).expect("failed to open database");

    let end = args.to.unwrap_or_else(|| {
        store
            .last_height()
            .expect("failed to query last height")
            .expect("index is empty")
    });

    let profile = store
        .range_profile(args.from, end)
        .expect("failed to query range");

    let model = ZainoV1;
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
