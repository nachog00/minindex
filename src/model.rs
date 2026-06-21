/// Per-block object counts — the core data unit of the index.
pub struct BlockProfile {
    pub height: u32,
    pub txs: u32,
    pub transparent_txs: u32,
    pub vins: u32,
    pub vouts: u32,
    pub vin_scriptsig_bytes: u64,
    pub vout_script_bytes: u64,
    pub sprout_txs: u32,
    pub sprout_joinsplits: u32,
    pub sapling_txs: u32,
    pub sapling_spends: u32,
    pub sapling_outputs: u32,
    pub orchard_txs: u32,
    pub orchard_actions: u32,
}

/// Provides block data from some source (RPC, state DB, etc).
pub trait BlockSource: Sync {
    fn tip_height(&self) -> Result<u32, String>;
    fn fetch_batch(&self, start: u32, count: u32) -> Result<Vec<BlockProfile>, String>;
}

/// Persists indexed block profiles (SQLite, CSV, etc).
pub trait IndexStore {
    fn last_height(&self) -> Result<Option<u32>, String>;
    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), String>;
}
