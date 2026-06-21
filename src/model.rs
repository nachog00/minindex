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

impl RangeProfile {
    pub fn accumulate(&mut self, bp: &BlockProfile) {
        self.blocks += 1;
        self.txs += bp.txs as u64;
        self.transparent_txs += bp.transparent_txs as u64;
        self.vins += bp.vins as u64;
        self.vouts += bp.vouts as u64;
        self.vin_scriptsig_bytes += bp.vin_scriptsig_bytes;
        self.vout_script_bytes += bp.vout_script_bytes;
        self.sprout_txs += bp.sprout_txs as u64;
        self.sprout_joinsplits += bp.sprout_joinsplits as u64;
        self.sapling_txs += bp.sapling_txs as u64;
        self.sapling_spends += bp.sapling_spends as u64;
        self.sapling_outputs += bp.sapling_outputs as u64;
        self.orchard_txs += bp.orchard_txs as u64;
        self.orchard_actions += bp.orchard_actions as u64;
    }
}
