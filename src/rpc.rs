use serde_json::{json, Value};
use std::thread;
use std::time::Duration;
use url::Url;

use crate::model::{BlockProfile, BlockSource};
use crate::parser;

pub struct RpcSource {
    client: Client,
}

impl RpcSource {
    pub fn new(url: &Url) -> Self {
        Self {
            client: Client::new(url.as_str()),
        }
    }
}

impl BlockSource for RpcSource {
    fn tip_height(&self) -> Result<u32, String> {
        self.client.get_block_count()
    }

    fn fetch_batch(&self, start: u32, count: u32) -> Result<Vec<BlockProfile>, String> {
        let mut results = Vec::with_capacity(count as usize);

        thread::scope(|s| {
            let handles: Vec<_> = (start..start + count)
                .map(|height| {
                    s.spawn(move || -> Result<BlockProfile, String> {
                        let raw = self.client.get_raw_block(height)?;
                        parser::parse_block(&raw, height)
                    })
                })
                .collect();

            for handle in handles {
                results.push(handle.join().map_err(|_| "thread panicked".to_string())??);
            }
            Ok::<_, String>(())
        })?;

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
