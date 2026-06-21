//! # Zaino V1 LMDB cost model
//!
//! Predicts database storage size for Zaino's V1 schema based on
//! chain object counts from the minindex.
//!
//! ## Schema overview
//!
//! Zaino V1 uses 7 core LMDB named databases, all keyed by block height
//! (4-byte big-endian u32). Every value is wrapped in a versioned entry
//! envelope: `[version_tag(1)] [body] [blake2b_checksum(32)]`.
//! Variable-length entries add a CompactSize length prefix before the body.
//!
//! ## Tables and per-block cost formulas
//!
//! ### headers_1_0_0 — block headers
//!
//! One entry per block. Value = `StoredEntryVar<BlockHeaderData>`.
//!
//! Body = PersistentBlockContext(hash 32 + parent_hash 32 + chainwork 32 + height 4)
//!      + BlockData(version 4 + time 8 + merkle_root 32 + block_commitments 32
//!                  + bits 4 + nonce 32 + equihash_solution 1344)
//!      = 100 + 1456 = 1556 bytes
//!
//! Entry = key(4) + version(1) + CompactSize(3) + body(1556) + checksum(32) = 1596
//!
//! **Cost: 1596 bytes/block (fixed)**
//!
//! ### hashes_1_0_0 — block hash → height reverse index
//!
//! One entry per block. Key = 32-byte block hash (not height).
//! Value = `StoredEntryFixed<Height>`.
//!
//! Entry = key(32) + version(1) + height(4) + checksum(32) = 69
//!
//! **Cost: 69 bytes/block (fixed)**
//!
//! ### commitment_tree_data_1_0_0 — sapling/orchard tree roots and sizes
//!
//! One entry per block. Value = `StoredEntryFixed<CommitmentTreeData>`.
//!
//! Body = sapling_root(32) + orchard_root(32) + sapling_size(4) + orchard_size(4) = 72
//!
//! Entry = key(4) + version(1) + body(72) + checksum(32) = 109
//!
//! **Cost: 109 bytes/block (fixed)**
//!
//! ### txids_1_0_0 — transaction ID lists
//!
//! One entry per block. Value = `StoredEntryVar<TxidList>`.
//!
//! Body = CompactSize(n_txs) + n_txs × (version_tag(1) + txid(32))
//!
//! Entry = key(4) + version(1) + CompactSize(body_len) + body + checksum(32)
//!
//! **Cost: ~40 + 33 × n_txs bytes/block**
//!
//! ### transparent_1_0_0 — compact transparent data
//!
//! One entry per block. Value = `StoredEntryVar<TransparentTxList>`.
//!
//! For each tx in the block: `Option<TransparentCompactTx>`.
//! - None (no transparent component): 1 byte
//! - Some: 1(Some) + 1(version) + CompactSize(n_vin) + n_vin × TxInCompact
//!         + CompactSize(n_vout) + n_vout × TxOutCompact
//!
//! TxInCompact = version(1) + prevout_txid(32) + prevout_index(4) = 37 bytes
//! TxOutCompact = version(1) + value(8) + script_hash(20) + script_type(1) = 30 bytes
//!
//! Note: Zaino normalizes output scripts to a 20-byte hash regardless of
//! the on-chain script size. The `vout_script_bytes` counter in our index
//! captures raw sizes for consumers that store full scripts.
//!
//! **Cost: ~40 + (txs - transparent_txs) × 1 + transparent_txs × 4 + vins × 37 + vouts × 30**
//!
//! ### sapling_1_0_0 — compact sapling data
//!
//! One entry per block. Value = `StoredEntryVar<SaplingTxList>`.
//!
//! For each tx: `Option<SaplingCompactTx>`.
//! - None: 1 byte
//! - Some: 1(Some) + 1(version) + Option<i64> value_balance(1 or 9)
//!         + CompactSize(n_spends) + n_spends × CompactSaplingSpend
//!         + CompactSize(n_outputs) + n_outputs × CompactSaplingOutput
//!
//! CompactSaplingSpend = version(1) + nullifier(32) = 33 bytes
//! CompactSaplingOutput = version(1) + cmu(32) + ephemeral_key(32) + ciphertext(52) = 117 bytes
//!
//! **Cost: ~40 + (txs - sapling_txs) × 1 + sapling_txs × 12 + spends × 33 + outputs × 117**
//!
//! ### orchard_1_0_0 — compact orchard data
//!
//! One entry per block. Value = `StoredEntryVar<OrchardTxList>`.
//!
//! Same Option pattern as sapling.
//!
//! CompactOrchardAction = version(1) + nullifier(32) + cmx(32) + ephemeral_key(32)
//!                        + ciphertext(52) = 149 bytes
//!
//! **Cost: ~40 + (txs - orchard_txs) × 1 + orchard_txs × 12 + actions × 149**
//!
//! ## LMDB overhead
//!
//! LMDB stores data in a B+ tree with 4096-byte pages. Pages are not fully
//! packed due to tree structure, key ordering, and free space management.
//! Empirical overhead is typically 15-25%. We use 20% as default.
//!
//! ## Total formula
//!
//! ```text
//! raw_bytes = blocks × FIXED_PER_BLOCK
//!           + txs × TXID_PER_TX
//!           + (txs - transparent_txs) × TRANSPARENT_NONE + transparent_txs × TRANSPARENT_SOME
//!             + vins × VIN_BYTES + vouts × VOUT_BYTES
//!           + (txs - sapling_txs) × SAPLING_NONE + sapling_txs × SAPLING_SOME
//!             + sapling_spends × SPEND_BYTES + sapling_outputs × OUTPUT_BYTES
//!           + (txs - orchard_txs) × ORCHARD_NONE + orchard_txs × ORCHARD_SOME
//!             + orchard_actions × ACTION_BYTES
//!
//! predicted_bytes = raw_bytes × LMDB_OVERHEAD
//! ```
//!
//! ## Calibration
//!
//! All byte constants below are derived from the Zaino V1 schema spec.
//! Compare `predict()` output against a real Zaino DB (`du -sb`) to
//! calibrate `LMDB_OVERHEAD_PERCENT` and identify any missed overhead.

use super::CostModel;
use crate::model::RangeProfile;

// --- Fixed costs per block (summed across all 7 tables) ---

/// headers(1596) + hashes(69) + commitment_tree(109) = 1774
/// Plus 3 × entry overhead for txids + transparent + sapling + orchard tables
/// (key 4 + version 1 + CompactSize ~2 + checksum 32 ≈ 39 each, × 4 = 156)
const FIXED_PER_BLOCK: u64 = 1774 + 156;

// --- txids table ---

/// version_tag(1) + txid(32) per transaction
const TXID_PER_TX: u64 = 33;

// --- transparent table ---

/// None marker for txs without transparent component
const TRANSPARENT_NONE: u64 = 1;
/// Some(1) + version(1) + CompactSize×2 ≈ 4 bytes overhead per transparent tx
const TRANSPARENT_SOME: u64 = 4;
/// TxInCompact: version(1) + prevout_txid(32) + prevout_index(4)
const VIN_BYTES: u64 = 37;
/// TxOutCompact: version(1) + value(8) + script_hash(20) + script_type(1)
const VOUT_BYTES: u64 = 30;

// --- sapling table ---

const SAPLING_NONE: u64 = 1;
/// Some(1) + version(1) + value_balance Option(~9) + CompactSize×2 ≈ 12
const SAPLING_SOME: u64 = 14;
/// CompactSaplingSpend: version(1) + nullifier(32)
const SPEND_BYTES: u64 = 33;
/// CompactSaplingOutput: version(1) + cmu(32) + epk(32) + ciphertext(52)
const OUTPUT_BYTES: u64 = 117;

// --- orchard table ---

const ORCHARD_NONE: u64 = 1;
/// Same Option wrapper overhead as sapling
const ORCHARD_SOME: u64 = 14;
/// CompactOrchardAction: version(1) + nf(32) + cmx(32) + epk(32) + ciphertext(52)
const ACTION_BYTES: u64 = 149;

// --- LMDB B+ tree overhead ---

const LMDB_OVERHEAD_PERCENT: u64 = 20;

pub struct ZainoV1;

impl CostModel for ZainoV1 {
    fn predict(&self, p: &RangeProfile) -> u64 {
        let fixed = p.blocks * FIXED_PER_BLOCK;

        let txids = p.txs * TXID_PER_TX;

        let transparent = (p.txs - p.transparent_txs) * TRANSPARENT_NONE
            + p.transparent_txs * TRANSPARENT_SOME
            + p.vins * VIN_BYTES
            + p.vouts * VOUT_BYTES;

        let sapling = (p.txs - p.sapling_txs) * SAPLING_NONE
            + p.sapling_txs * SAPLING_SOME
            + p.sapling_spends * SPEND_BYTES
            + p.sapling_outputs * OUTPUT_BYTES;

        let orchard = (p.txs - p.orchard_txs) * ORCHARD_NONE
            + p.orchard_txs * ORCHARD_SOME
            + p.orchard_actions * ACTION_BYTES;

        let raw = fixed + txids + transparent + sapling + orchard;
        raw + raw * LMDB_OVERHEAD_PERCENT / 100
    }
}
