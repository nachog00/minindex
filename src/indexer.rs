use std::time::Instant;
use tracing::{error, info};

use crate::model::{BlockSource, IndexStore};

pub fn run(source: &dyn BlockSource, store: &mut dyn IndexStore, batch_size: u32) {
    let start = store
        .last_height()
        .expect("failed to query last height")
        .map(|h| h + 1)
        .unwrap_or(0);

    let tip = source.tip_height().expect("failed to get chain tip");

    if start > tip {
        info!(tip, "already at tip, nothing to do");
        return;
    }

    let total = tip - start + 1;
    info!(start, tip, total, batch_size, "starting scan");

    let clock = Instant::now();
    let mut height = start;

    while height <= tip {
        let count = batch_size.min(tip - height + 1);

        let profiles = match source.fetch_batch(height, count) {
            Ok(p) => p,
            Err(e) => {
                error!(height, error = %e, "fetch failed");
                std::process::exit(1);
            }
        };

        if let Err(e) = store.insert_batch(&profiles) {
            error!(height, error = %e, "store failed");
            std::process::exit(1);
        }

        height += count;

        let done = (height - start) as f64;
        let elapsed = clock.elapsed().as_secs_f64();
        if elapsed > 0.0 && (height - start) % (batch_size * 10) == 0 {
            let rate = done / elapsed;
            let eta_min = (tip + 1 - height) as f64 / rate / 60.0;
            let pct = height as f64 / tip as f64 * 100.0;
            info!(
                height,
                tip,
                pct = format!("{pct:.1}"),
                blk_per_sec = format!("{rate:.0}"),
                eta_min = format!("{eta_min:.0}"),
                "progress"
            );
        }
    }

    let elapsed = clock.elapsed();
    info!(
        total,
        elapsed_sec = elapsed.as_secs(),
        avg_blk_per_sec = format!("{:.0}", total as f64 / elapsed.as_secs_f64()),
        "scan complete"
    );
}
