use crate::state::{RunSnapshot, StoredRun};
pub trait StorageRules {
    fn cleared(&self) -> StoredRun;
    fn project(&self, run: &RunSnapshot) -> Result<StoredRun, types::ControllerButton>;
}
