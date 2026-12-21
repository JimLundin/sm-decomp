use types::{Parity, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum ReturnDissolve {
    Continuing,
    ReachesZero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotId(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum ShotKind {
    Missile,
    SuperMissile,
    Beam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotCandidate {
    pub id: ShotId,
    pub kind: ShotKind,
    pub x: Px,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPlay {
    pub samus_x: Px,
    pub shots: Vec<ShotCandidate>,
}

impl RoomPlay {
    #[must_use]
    pub fn first_missile(&self) -> Option<&ShotCandidate> {
        self.shots
            .iter()
            .find(|shot| shot.kind == ShotKind::Missile)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncounterTurn<'a> {
    pub parity: Parity,
    pub dissolve: ReturnDissolve,
    pub play: &'a RoomPlay,
}
