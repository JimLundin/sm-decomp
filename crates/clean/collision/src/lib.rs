#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};
use types::Hitbox;
use types::bounded::{add_words, subtract_words};

mod overlap;

pub use overlap::{ContactEdges, has_edge_contact, has_radii_overlap, is_wrapped_overlap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectionFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCount(pub u16);

impl ShotCount {
    #[must_use]
    pub const fn is_below_limit(self, limit: u16) -> bool {
        types::is_below(self.0, limit)
    }

    pub const fn record_shot(&mut self) {
        self.0 = add_words(self.0, 1).value.get();
    }

    pub const fn cancel_reservation(&mut self) {
        self.0 = subtract_words(self.0, 1);
    }

    pub fn end_shot(&mut self) {
        self.0 = subtract_words(self.0, 1)
            .cast_signed()
            .max(0)
            .cast_unsigned();
    }

    #[must_use]
    pub const fn active_shots(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorContact {
    Passable,
    WithoutFigure,
    Box(Hitbox),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ActorUpdates {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Interactions {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ContactTime {
    Running,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ProcessingMembership {
    Absent,
    Present,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactFacts {
    pub actor_updates: ActorUpdates,
    pub interactions: Interactions,
    pub samus_time: ContactTime,
    pub enemies_time: ContactTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactConditions {
    pub actor_updates: ActorUpdates,
    pub interactions: Interactions,
    pub samus_time: ContactTime,
    pub enemies_time: ContactTime,
    pub processing_membership: ProcessingMembership,
    pub protection_remaining: ProtectionFrames,
}

impl ContactConditions {
    #[must_use]
    pub const fn allowed_box(self, door: DoorContact, count: ShotCount) -> Option<Hitbox> {
        match (self, door, count) {
            (
                Self {
                    actor_updates: ActorUpdates::Enabled,
                    interactions: Interactions::Enabled,
                    samus_time: ContactTime::Running,
                    enemies_time: ContactTime::Running,
                    processing_membership: ProcessingMembership::Present,
                    protection_remaining: ProtectionFrames(0),
                },
                DoorContact::Box(figure),
                ShotCount(1..),
            ) => Some(figure),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotConsumption {
    Available,
    Consumed,
}

impl ShotConsumption {
    pub const fn consume(&mut self) {
        *self = Self::Consumed;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactShot {
    Free,
    Impact,
    Power {
        figure: Hitbox,
        consumed: ShotConsumption,
    },
}

#[must_use]
pub const fn has_door_overlap(shot: Hitbox, door: Hitbox) -> bool {
    has_radii_overlap(shot, door)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorMeeting {
    Consumed,
    Passed,
}

#[must_use]
pub const fn door_meeting(shot: ContactShot, door_box: Hitbox) -> DoorMeeting {
    match shot {
        ContactShot::Power { figure, .. } => {
            if has_door_overlap(figure, door_box) {
                DoorMeeting::Consumed
            } else {
                DoorMeeting::Passed
            }
        }
        ContactShot::Free | ContactShot::Impact => DoorMeeting::Passed,
    }
}
