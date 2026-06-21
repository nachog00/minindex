pub mod adhoc;

use crate::model::BlockProfile;

/// Capability: extract chain object counts from raw block bytes.
pub trait BlockProfiler: Send + Sync {
    fn profile(&self, raw: &[u8], height: u32) -> Result<BlockProfile, ParseError>;
}

#[derive(Debug, thiserror::Error)]
#[error("parse error at height {height}: {detail}")]
pub struct ParseError {
    pub height: u32,
    pub detail: String,
}
