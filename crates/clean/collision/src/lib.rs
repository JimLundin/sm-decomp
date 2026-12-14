#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};
use types::{Hitbox, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectionFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCount(pub u16);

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

const SIGN_BIT: u16 = 0x8000;

const fn axis_overlap(shot_centre: Px, door_centre: Px, shot_radius: Px, door_radius: Px) -> bool {
    let (shot_radius, door_radius) = (shot_radius.0, door_radius.0);
    let delta = shot_centre.0.wrapping_sub(door_centre.0);
    let distance = if delta & SIGN_BIT != 0 {
        delta.wrapping_neg()
    } else {
        delta
    };
    distance < shot_radius || distance.wrapping_sub(shot_radius) < door_radius
}

#[must_use]
pub const fn overlaps_door(shot: Hitbox, door: Hitbox) -> bool {
    axis_overlap(shot.centre.x, door.centre.x, shot.radius.x, door.radius.x)
        && axis_overlap(shot.centre.y, door.centre.y, shot.radius.y, door.radius.y)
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
