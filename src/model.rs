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

/// Aggregated chain object counts over a height range.
///
/// Computed by summing per-block profiles. All fields are totals
/// for the range, enabling size predictions and range comparisons.
#[derive(Default)]
pub struct RangeProfile {
    pub blocks: u64,
    pub txs: u64,
    pub transparent_txs: u64,
    pub vins: u64,
    pub vouts: u64,
    pub vin_scriptsig_bytes: u64,
    pub vout_script_bytes: u64,
    pub sprout_txs: u64,
    pub sprout_joinsplits: u64,
    pub sapling_txs: u64,
    pub sapling_spends: u64,
    pub sapling_outputs: u64,
    pub orchard_txs: u64,
    pub orchard_actions: u64,
}
