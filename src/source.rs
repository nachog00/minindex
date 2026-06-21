pub mod zebra_rpc;

/// Capability: fetch raw block data from a chain backend.
pub trait ChainSource: Send + Sync {
    fn tip_height(&self) -> Result<u32, SourceError>;
    fn raw_block(&self, height: u32) -> Result<Vec<u8>, SourceError>;
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// The data backend could not be reached or did not respond.
    #[error("source unavailable: {0}")]
    Unavailable(String),

    /// The backend returned data that could not be interpreted.
    #[error("bad response: {0}")]
    BadResponse(String),
}
