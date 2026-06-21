use std::time::Instant;

mod model;
mod parser;
mod rpc;
mod sqlite;

use model::{BlockSource, IndexStore};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("minindex — Zcash chain object inventory");
        eprintln!();
        eprintln!("Usage: minindex [RPC_URL] [OUTPUT_DB] [BATCH_SIZE]");
        eprintln!();
        eprintln!("  RPC_URL     Zebra JSON-RPC endpoint (default: http://127.0.0.1:8232)");
        eprintln!("  OUTPUT_DB   SQLite database path (default: minindex.db)");
        eprintln!("  BATCH_SIZE  Blocks fetched in parallel per round (default: 64)");
        eprintln!();
        eprintln!("Automatically resumes from the last indexed height.");
        std::process::exit(0);
    }

    let rpc_url = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("http://127.0.0.1:8232");
    let db_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("minindex.db");
    let batch_size: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(64);

    let source = rpc::RpcSource::new(rpc_url);
    let mut store = sqlite::SqliteStore::open(db_path).expect("failed to open database");

    let start = store
        .last_height()
        .expect("failed to query last height")
        .map(|h| h + 1)
        .unwrap_or(0);

    let tip = source.tip_height().expect("failed to get block count");

    if start > tip {
        eprintln!("Already at tip ({tip}). Nothing to do.");
        return;
    }

    eprintln!("Chain tip: {tip}");
    eprintln!("Database: {db_path}");
    eprintln!(
        "Scanning {start}..={tip} ({} blocks, batch size {batch_size})",
        tip - start + 1
    );

    let clock = Instant::now();
    let mut height = start;

    while height <= tip {
        let count = batch_size.min(tip - height + 1);
        let profiles = source
            .fetch_batch(height, count)
            .unwrap_or_else(|e| panic!("fetch at height {height}: {e}"));
        store
            .insert_batch(&profiles)
            .unwrap_or_else(|e| panic!("store at height {height}: {e}"));

        height += count;

        let done = (height - start) as f64;
        let elapsed = clock.elapsed().as_secs_f64();
        if elapsed > 0.0 && (height - start) % (batch_size * 10) == 0 {
            let rate = done / elapsed;
            let remaining = (tip + 1 - height) as f64 / rate;
            eprintln!(
                "  {height}/{tip} ({:.1}%) {:.0} blk/s ETA {:.0}m",
                height as f64 / tip as f64 * 100.0,
                rate,
                remaining / 60.0,
            );
        }
    }

    let elapsed = clock.elapsed();
    eprintln!(
        "Done. {} blocks in {}m{:.0}s",
        tip - start + 1,
        elapsed.as_secs() / 60,
        elapsed.as_secs() % 60,
    );
}
