use crate::named_start::NamedStart;
use types::DoorwayId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingLoadEntry {
    pub start: NamedStart,
    pub entry_door: Option<DoorwayId>,
}
