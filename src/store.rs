pub mod sqlite;

use crate::model::{BlockProfile, RangeProfile};

/// Capability: persist and query indexed block profiles.
pub trait IndexStore {
    fn last_height(&self) -> Result<Option<u32>, String>;
    fn block_count(&self) -> Result<u64, String>;
    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), String>;
    fn range_profile(&self, start: u32, end: u32) -> Result<RangeProfile, String>;

    /// True if the index is contiguous from genesis to `last_height`.
    fn is_contiguous(&self) -> Result<bool, String> {
        match self.last_height()? {
            None => Ok(true),
            Some(tip) => Ok(self.block_count()? == tip as u64 + 1),
        }
    }
}
