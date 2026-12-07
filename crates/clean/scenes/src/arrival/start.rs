use enum_map::Enum;
use render::RowColours;
use serde::{Deserialize, Serialize};
use types::{Pair, Px, StationId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub place: Pair<Px>,
    pub view: Pair<Px>,
    pub station: StationId,
    pub own: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuitColours(pub RowColours);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum LoadingNews {
    MusicPauseBegins,
    StartReady,
}
