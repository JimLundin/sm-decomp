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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorContact {
    Passable,
    WithoutFigure,
    Box(Hitbox),
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "The spec declares five independent boolean facts"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactConditions {
    pub actor_updates_enabled: bool,
    pub interactions_enabled: bool,
    pub samus_time_stopped: bool,
    pub enemies_stopped_in_time: bool,
    pub processing_membership: bool,
    pub protection_remaining: ProtectionFrames,
}

impl ContactConditions {
    #[must_use]
    pub const fn allowed_box(self, door: DoorContact, count: ShotCount) -> Option<Hitbox> {
        if !self.actor_updates_enabled
            || !self.interactions_enabled
            || self.samus_time_stopped
            || self.enemies_stopped_in_time
            || !self.processing_membership
            || self.protection_remaining.0 != 0
            || count.0 == 0
        {
            return None;
        }
        match door {
            DoorContact::Box(figure) => Some(figure),
            DoorContact::Passable | DoorContact::WithoutFigure => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactShot {
    Free,
    Impact,
    Power { figure: Hitbox, consumed: bool },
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
        ContactShot::Power {
            figure,
            consumed: _,
        } => {
            if overlaps_door(figure, door_box) {
                Some(slot)
            } else {
                None
            }
        }
        ContactShot::Free | ContactShot::Impact => None,
    })
}
