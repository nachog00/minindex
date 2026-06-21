use serde_json::{json, Value};
use std::thread;
use std::time::Duration;

pub struct Client {
    url: String,
    agent: ureq::Agent,
}

impl Client {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            agent: ureq::AgentBuilder::new()
                .timeout_read(Duration::from_secs(30))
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

    pub fn get_block_count(&self) -> Result<u32, String> {
        self.call("getblockcount", &[])?
            .as_u64()
            .map(|n| n as u32)
            .ok_or_else(|| "getblockcount: unexpected response".into())
    }

    pub fn get_raw_block(&self, height: u32) -> Result<Vec<u8>, String> {
        // Zebra accepts height as a string in getblock.
        // For zcashd compatibility, switch to getblockhash() + getblock(hash, 0).
        let result =
            self.call_with_retry("getblock", &[json!(height.to_string()), json!(0)])?;
        let hex_str = result
            .as_str()
            .ok_or_else(|| format!("getblock {height}: expected hex string"))?;
        hex::decode(hex_str).map_err(|e| format!("getblock {height}: hex decode: {e}"))
    }
}
