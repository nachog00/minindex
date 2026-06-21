use serde_json::{json, Value};
use std::thread;
use std::time::Duration;
use url::Url;

use super::{ChainSource, SourceError};

pub struct ZebraRpc {
    url: String,
    agent: ureq::Agent,
}

impl ZebraRpc {
    pub fn new(url: &Url) -> Self {
        Self {
            url: url.as_str().to_string(),
            agent: ureq::AgentBuilder::new()
                .timeout_read(Duration::from_secs(60))
                .timeout_write(Duration::from_secs(10))
                .build(),
        }
    }

    fn call(&self, method: &str, params: &[Value]) -> Result<Value, SourceError> {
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
            .map_err(|e| SourceError::Unavailable(e.to_string()))?;

        let result: Value = resp
            .into_json()
            .map_err(|e| SourceError::BadResponse(format!("{method}: {e}")))?;

        if let Some(err) = result.get("error").filter(|e| !e.is_null()) {
            return Err(SourceError::BadResponse(format!("{method}: {err}")));
        }

        Ok(result["result"].clone())
    }

    fn call_with_retry(&self, method: &str, params: &[Value]) -> Result<Value, SourceError> {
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
}

impl ChainSource for ZebraRpc {
    fn tip_height(&self) -> Result<u32, SourceError> {
        self.call("getblockcount", &[])?
            .as_u64()
            .map(|n| n as u32)
            .ok_or_else(|| SourceError::BadResponse("getblockcount: not a number".into()))
    }

    fn raw_block(&self, height: u32) -> Result<Vec<u8>, SourceError> {
        let result =
            self.call_with_retry("getblock", &[json!(height.to_string()), json!(0)])?;
        let hex_str = result
            .as_str()
            .ok_or_else(|| SourceError::BadResponse(format!("block {height}: not a string")))?;
        hex::decode(hex_str)
            .map_err(|e| SourceError::BadResponse(format!("block {height}: hex: {e}")))
    }
}
