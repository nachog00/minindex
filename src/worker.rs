use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::model::BlockProfile;
use crate::profiler::{BlockProfiler, ParseError};
use crate::source::{ChainSource, SourceError};

/// Fixed-size thread pool with persistent connections.
///
/// Each worker holds its own reference to the source and profiler,
/// maintaining keep-alive connections across requests. Heights are
/// pulled from a shared work channel — no thread churn, no port
/// exhaustion.
pub struct WorkerPool {
    work_tx: mpsc::Sender<u32>,
    result_rx: mpsc::Receiver<Result<BlockProfile, WorkerError>>,
    _workers: Vec<JoinHandle<()>>,
}

#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    #[error(transparent)]
    Source(#[from] SourceError),

    #[error(transparent)]
    Parse(#[from] ParseError),

    #[error("worker pool shut down")]
    PoolShutdown,
}

impl WorkerPool {
    pub fn new(
        source: Arc<dyn ChainSource>,
        profiler: Arc<dyn BlockProfiler>,
        num_workers: u32,
    ) -> Self {
        let (work_tx, work_rx) = mpsc::channel::<u32>();
        let (result_tx, result_rx) = mpsc::channel();
        let work_rx = Arc::new(Mutex::new(work_rx));

        let workers = (0..num_workers)
            .map(|_| {
                let work_rx = work_rx.clone();
                let result_tx = result_tx.clone();
                let source = source.clone();
                let profiler = profiler.clone();

                thread::spawn(move || loop {
                    let height = match work_rx.lock().unwrap().recv() {
                        Ok(h) => h,
                        Err(_) => return,
                    };
                    let result = source
                        .raw_block(height)
                        .map_err(WorkerError::from)
                        .and_then(|raw| {
                            profiler.profile(&raw, height).map_err(WorkerError::from)
                        });
                    if result_tx.send(result).is_err() {
                        return;
                    }
                })
            })
            .collect();

        Self {
            work_tx,
            result_rx,
            _workers: workers,
        }
    }

    pub fn fetch_batch(&self, start: u32, count: u32) -> Result<Vec<BlockProfile>, WorkerError> {
        for height in start..start + count {
            self.work_tx
                .send(height)
                .map_err(|_| WorkerError::PoolShutdown)?;
        }

        let mut results = Vec::with_capacity(count as usize);
        for _ in 0..count {
            results.push(
                self.result_rx
                    .recv()
                    .map_err(|_| WorkerError::PoolShutdown)??,
            );
        }

        results.sort_by_key(|bp| bp.height);
        Ok(results)
    }
}
