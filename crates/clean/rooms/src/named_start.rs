use enum_map::Enum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum NamedStart {
    LandingSite,
    StationStart,
    Elsewhere,
}
