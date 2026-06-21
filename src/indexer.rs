use std::sync::Arc;
use std::time::Instant;
use tracing::{error, info};

use crate::profiler::BlockProfiler;
use crate::source::ChainSource;
use crate::store::IndexStore;
use crate::worker::WorkerPool;

pub fn run(
    source: Arc<dyn ChainSource>,
    profiler: Arc<dyn BlockProfiler>,
    store: &mut dyn IndexStore,
    num_workers: u32,
    batch_size: u32,
) {
    let start = match store.last_height() {
        Ok(h) => h.map(|h| h + 1).unwrap_or(0),
        Err(e) => {
            error!(error = %e, "failed to query last height");
            std::process::exit(1);
        }
    };

    let tip = match source.tip_height() {
        Ok(t) => t,
        Err(e) => {
            error!(error = %e, "failed to get chain tip");
            std::process::exit(1);
        }
    };

    if start > tip {
        info!(tip, "already at tip, nothing to do");
        return;
    }

    let total = tip - start + 1;
    info!(start, tip, total, batch_size, num_workers, "starting scan");

    let pool = WorkerPool::new(source, profiler, num_workers);
    let clock = Instant::now();
    let mut height = start;
    let mut last_log = Instant::now();

    while height <= tip {
        let count = batch_size.min(tip - height + 1);

        let profiles = match pool.fetch_batch(height, count) {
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

        if last_log.elapsed().as_secs_f64() >= 10.0 {
            let elapsed = clock.elapsed().as_secs_f64();
            let rate = (height - start) as f64 / elapsed;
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
            last_log = Instant::now();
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
