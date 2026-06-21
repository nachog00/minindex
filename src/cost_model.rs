pub mod zaino_v1;

use crate::model::RangeProfile;

/// Capability: predict DB storage cost from chain object counts.
///
/// Each implementation encodes a specific DB schema's storage behavior.
/// Given a `RangeProfile` (aggregated counts over a height range),
/// it returns the predicted byte cost of storing that range.
///
/// This enables:
/// - Total DB size prediction: `model.predict(&full_chain_profile)`
/// - Growth analysis: `model.predict(&range_B) - model.predict(&range_A)`
/// - Schema comparison: `zaino_v1.predict(&p)` vs `hypothetical_v2.predict(&p)`
/// - Upgrade planning: add counters for new object types, write a new model
pub trait CostModel {
    fn predict(&self, profile: &RangeProfile) -> u64;
}
