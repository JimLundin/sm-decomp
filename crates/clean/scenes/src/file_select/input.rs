use types::Set;
use types::file_select::Slot;

pub trait SaveMemory {
    fn files(&self) -> Set<Slot>;
    fn last_chosen(&self) -> Option<Slot>;
}
