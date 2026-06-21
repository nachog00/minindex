pub mod zebra_rpc;

/// Capability: fetch raw block data from a chain backend.
pub trait ChainSource: Send + Sync {
    fn tip_height(&self) -> Result<u32, String>;
    fn raw_block(&self, height: u32) -> Result<Vec<u8>, String>;
}
