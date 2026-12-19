use types::DoorwayId;
use types::NamedStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingLoadEntry {
    pub start: NamedStart,
    pub entry_door: Option<DoorwayId>,
}
