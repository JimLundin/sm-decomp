#![cfg(not(doctest))]

use enum_map::{Enum, EnumMap};

pub mod actor;
pub mod effect;
pub mod picture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectionFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum ShotSlot {
    Slot0,
    Slot1,
    Slot2,
    Slot3,
    Slot4,
}

pub const SHOT_SLOTS: [ShotSlot; 5] = [
    ShotSlot::Slot0,
    ShotSlot::Slot1,
    ShotSlot::Slot2,
    ShotSlot::Slot3,
    ShotSlot::Slot4,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotBody {
    Free,
    Impact,
    Power { figure: ContactBox, consumed: bool },
}

pub type Shots = EnumMap<ShotSlot, ShotBody>;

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
pub fn consumption(
    conditions: ContactConditions,
    door: DoorContact,
    count: ShotCount,
    shots: &Shots,
) -> Option<ShotSlot> {
    let door_box = conditions.allowed_box(door, count)?;
    SHOT_SLOTS.into_iter().find(|slot| match shots[*slot] {
        ShotBody::Power {
            figure,
            consumed: _,
        } => figure.overlaps_door(door_box),
        ShotBody::Free | ShotBody::Impact => false,
    })
}
