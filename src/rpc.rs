use serde_json::{json, Value};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use url::Url;

use crate::model::{BlockProfile, BlockSource};
use crate::parser;

pub struct RpcSource {
    work_tx: mpsc::Sender<u32>,
    result_rx: mpsc::Receiver<Result<BlockProfile, String>>,
    _workers: Vec<JoinHandle<()>>,
    url: String,
}

impl RpcSource {
    pub fn new(url: &Url, num_workers: u32) -> Self {
        let (work_tx, work_rx) = mpsc::channel::<u32>();
        let (result_tx, result_rx) = mpsc::channel();
        let work_rx = std::sync::Arc::new(std::sync::Mutex::new(work_rx));

        let mut workers = Vec::with_capacity(num_workers as usize);
        for _ in 0..num_workers {
            let work_rx = work_rx.clone();
            let result_tx = result_tx.clone();
            let url = url.as_str().to_string();

            workers.push(thread::spawn(move || {
                let client = Client::new(&url);
                loop {
                    let height = match work_rx.lock().unwrap().recv() {
                        Ok(h) => h,
                        Err(_) => return, // channel closed, shutdown
                    };
                    let result = client
                        .get_raw_block(height)
                        .and_then(|raw| parser::parse_block(&raw, height));
                    if result_tx.send(result).is_err() {
                        return;
                    }
                }
            }));
        }

        Self {
            work_tx,
            result_rx,
            _workers: workers,
            url: url.as_str().to_string(),
        }
    }
}

impl BlockSource for RpcSource {
    fn tip_height(&self) -> Result<u32, String> {
        Client::new(&self.url).get_block_count()
    }

    fn fetch_batch(&self, start: u32, count: u32) -> Result<Vec<BlockProfile>, String> {
        for height in start..start + count {
            self.work_tx
                .send(height)
                .map_err(|_| "worker pool shut down".to_string())?;
        }

        let mut results = Vec::with_capacity(count as usize);
        for _ in 0..count {
            results.push(
                self.result_rx
                    .recv()
                    .map_err(|_| "worker pool shut down".to_string())??,
            );
        }

        results.sort_by_key(|bp| bp.height);
        Ok(results)
    }
}

// --- JSON-RPC client ---

struct Client {
    url: String,
    agent: ureq::Agent,
}

impl Client {
    fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            agent: ureq::AgentBuilder::new()
                .timeout_read(Duration::from_secs(60))
                .timeout_write(Duration::from_secs(10))
                .build(),
        }
    }

    fn call(&self, method: &str, params: &[Value]) -> Result<Value, String> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let resp = self
            .agent
            .post(&self.url)
            .set("Content-Type", "application/json")
            .send_json(&body)
            .map_err(|e| format!("RPC {method}: {e}"))?;

        let result: Value = resp
            .into_json()
            .map_err(|e| format!("RPC {method} response: {e}"))?;

        if let Some(err) = result.get("error").filter(|e| !e.is_null()) {
            return Err(format!("RPC {method} error: {err}"));
        }

        Ok(result["result"].clone())
    }

    fn call_with_retry(&self, method: &str, params: &[Value]) -> Result<Value, String> {
        let max_retries = 5;
        for attempt in 0..=max_retries {
            match self.call(method, params) {
                Ok(v) => return Ok(v),
                Err(e) if attempt < max_retries => {
                    let delay = Duration::from_secs(1 << attempt);
                    eprintln!("  retry {attempt}/{max_retries} ({e}), waiting {delay:?}");
                    thread::sleep(delay);
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }

    fn get_block_count(&self) -> Result<u32, String> {
        self.call("getblockcount", &[])?
            .as_u64()
            .map(|n| n as u32)
            .ok_or_else(|| "getblockcount: unexpected response".into())
    }

    fn get_raw_block(&self, height: u32) -> Result<Vec<u8>, String> {
        let result =
            self.call_with_retry("getblock", &[json!(height.to_string()), json!(0)])?;
        let hex_str = result
            .as_str()
            .ok_or_else(|| format!("getblock {height}: expected hex string"))?;
        hex::decode(hex_str).map_err(|e| format!("getblock {height}: hex decode: {e}"))
    }
}
