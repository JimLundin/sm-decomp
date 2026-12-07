use boss_ceres_ridley::Clearing;
use render::Colour;
use types::{Pair, Px};

use crate::loader::colours::ColourInRow;
use crate::loader::request::RoomLoadProgress;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Species(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorPlacement {
    pub species: Species,
    pub place: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorSlot(pub usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnColours {
    pub from: ColourInRow,
    pub colours: Vec<Colour>,
}

pub trait ActorFamilies {
    fn leave(&mut self, clearing: Clearing);

    fn place(&mut self, actor: &ActorPlacement, slot: ActorSlot) -> Option<OwnColours>;
}

pub fn leaving(was: RoomLoadProgress, now: RoomLoadProgress) -> Option<Clearing> {
    match (was, now) {
        (RoomLoadProgress::Graphics | RoomLoadProgress::Done, _)
        | (RoomLoadProgress::Setup | RoomLoadProgress::Gone(_), RoomLoadProgress::Setup) => None,
        (
            RoomLoadProgress::Setup | RoomLoadProgress::Gone(_),
            RoomLoadProgress::Graphics | RoomLoadProgress::Done,
        ) => Some(Clearing::Whole),
        (RoomLoadProgress::Setup, RoomLoadProgress::Gone(first)) => {
            Some(Clearing::Leave(first.get()))
        }
        (RoomLoadProgress::Gone(before), RoomLoadProgress::Gone(first)) => first
            .get()
            .checked_sub(before.get())
            .filter(|&more| more != 0)
            .map(Clearing::Leave),
    }
}

pub fn furthest(was: RoomLoadProgress, now: RoomLoadProgress) -> RoomLoadProgress {
    match (was, now) {
        (RoomLoadProgress::Gone(before), RoomLoadProgress::Gone(first)) => {
            RoomLoadProgress::Gone(before.max(first))
        }
        (RoomLoadProgress::Done, _)
        | (RoomLoadProgress::Graphics, RoomLoadProgress::Setup | RoomLoadProgress::Gone(_))
        | (RoomLoadProgress::Gone(_), RoomLoadProgress::Setup) => was,
        (RoomLoadProgress::Setup, _)
        | (
            RoomLoadProgress::Graphics | RoomLoadProgress::Gone(_),
            RoomLoadProgress::Graphics | RoomLoadProgress::Done,
        ) => now,
    }
}
