use crate::cost_model::CostModel;
use crate::model::RangeProfile;
use crate::store::{IndexStore, ReadError};

/// A data point on the predicted DB size curve.
pub struct CurvePoint {
    pub height: u32,
    pub predicted_bytes: u64,
}

/// Computes the predicted DB size at regular height intervals.
///
/// Single sequential scan over all blocks, maintaining a running
/// accumulator. Emits a point every `step` blocks.
pub fn compute(
    store: &dyn IndexStore,
    model: &dyn CostModel,
    step: u32,
) -> Result<Vec<CurvePoint>, ReadError> {
    let mut points = Vec::new();
    let mut running = RangeProfile::default();

    store.for_each_block(&mut |bp| {
        running.accumulate(bp);
        if bp.height % step == 0 {
            points.push(CurvePoint {
                height: bp.height,
                predicted_bytes: model.predict(&running),
            });
        }
    })?;

    // Always include the final height
    if points.last().map(|p| p.height) != store.last_height().ok().flatten() {
        points.push(CurvePoint {
            height: running.blocks as u32 - 1,
            predicted_bytes: model.predict(&running),
        });
    }

    Ok(points)
}
