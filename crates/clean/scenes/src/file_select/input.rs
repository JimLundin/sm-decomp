use types::Set;
use types::file_select::Slot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveMemory {
    pub files: Set<Slot>,
    pub last_chosen: Option<Slot>,
}
