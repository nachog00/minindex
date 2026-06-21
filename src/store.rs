pub mod sqlite;

use crate::model::BlockProfile;

/// Capability: persist and query indexed block profiles.
pub trait IndexStore {
    fn last_height(&self) -> Result<Option<u32>, String>;
    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), String>;
}
