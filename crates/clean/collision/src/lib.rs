#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};
use types::Hitbox;

mod overlap;

pub use overlap::{ContactEdges, edges_touch, radii_overlap, wrapped_radii_overlap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectionFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCount(pub u16);

impl ShotCount {
    #[must_use]
    pub const fn below_limit(self, limit: u16) -> bool {
        types::below(self.0, limit)
    }

    pub const fn record_shot(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    pub const fn cancel_reservation(&mut self) {
        self.0 = self.0.wrapping_sub(1);
    }

    pub fn end_shot(&mut self) {
        self.0 = self.0.wrapping_sub(1).cast_signed().max(0).cast_unsigned();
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
        if !matches!(self.actor_updates, ActorUpdates::Enabled)
            || !matches!(self.interactions, Interactions::Enabled)
            || matches!(self.samus_time, ContactTime::Stopped)
            || matches!(self.enemies_time, ContactTime::Stopped)
            || !matches!(self.processing_membership, ProcessingMembership::Present)
            || self.protection_remaining.0 != 0
            || count.is_empty()
        {
            return None;
        }
        match door {
            DoorContact::Box(figure) => Some(figure),
            DoorContact::Passable | DoorContact::WithoutFigure => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotConsumption {
    Available,
    Consumed,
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
pub const fn overlaps_door(shot: Hitbox, door: Hitbox) -> bool {
    radii_overlap(shot, door)
}

#[must_use]
pub fn consumption<Slot>(
    conditions: ContactConditions,
    door: DoorContact,
    count: ShotCount,
    shots: impl IntoIterator<Item = (Slot, ContactShot)>,
) -> Option<Slot> {
    let door_box = conditions.allowed_box(door, count)?;
    shots.into_iter().find_map(|(slot, body)| match body {
        ContactShot::Power { figure, .. } => {
            if overlaps_door(figure, door_box) {
                Some(slot)
            } else {
                None
            }
        }
        ContactShot::Free | ContactShot::Impact => None,
    })
}
