#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectionFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCount(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Centre {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radii {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactBox {
    pub centre: Centre,
    pub radii: Radii,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorContact {
    Passable,
    WithoutFigure,
    Box(ContactBox),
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
    pub const fn allowed_box(self, door: DoorContact, count: ShotCount) -> Option<ContactBox> {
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
    Power { figure: ContactBox, consumed: bool },
}

const SIGN_BIT: u16 = 0x8000;

const fn axis_overlap(
    shot_centre: u16,
    door_centre: u16,
    shot_radius: u16,
    door_radius: u16,
) -> bool {
    let delta = shot_centre.wrapping_sub(door_centre);
    let distance = if delta & SIGN_BIT != 0 {
        delta.wrapping_neg()
    } else {
        delta
    };
    distance < shot_radius || distance.wrapping_sub(shot_radius) < door_radius
}

impl ContactBox {
    #[must_use]
    pub const fn overlaps_door(self, door: Self) -> bool {
        axis_overlap(self.centre.x, door.centre.x, self.radii.x, door.radii.x)
            && axis_overlap(self.centre.y, door.centre.y, self.radii.y, door.radii.y)
    }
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
        } => figure.overlaps_door(door_box).then_some(slot),
        ContactShot::Free | ContactShot::Impact => None,
    })
}
