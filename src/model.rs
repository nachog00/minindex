/// Per-block chain object counts — the core data unit of the index.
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
