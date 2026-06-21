pub mod sqlite;

use crate::model::{BlockProfile, RangeProfile};

/// Capability: persist and query indexed block profiles.
pub trait IndexStore {
    fn last_height(&self) -> Result<Option<u32>, ReadError>;
    fn block_count(&self) -> Result<u64, ReadError>;
    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), WriteError>;
    fn range_profile(&self, start: u32, end: u32) -> Result<RangeProfile, ReadError>;
    fn for_each_block(&self, f: &mut dyn FnMut(&BlockProfile)) -> Result<(), ReadError>;

    /// True if the index is contiguous from genesis to `last_height`.
    fn is_contiguous(&self) -> Result<bool, ReadError> {
        match self.last_height()? {
            None => Ok(true),
            Some(tip) => Ok(self.block_count()? == tip as u64 + 1),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("store read failed: {0}")]
pub struct ReadError(pub String);

#[derive(Debug, thiserror::Error)]
#[error("store write failed: {0}")]
pub struct WriteError(pub String);
