use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPoint {
    pub x: u16,
    pub y: u16,
}

impl RoomPoint {
    pub(crate) const fn relative_to(self, view: Self) -> ScreenPoint {
        ScreenPoint {
            x: i16::from_ne_bytes(self.x.wrapping_sub(view.x).to_ne_bytes()),
            y: i16::from_ne_bytes(self.y.wrapping_sub(view.y).to_ne_bytes()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreScrollView(pub RoomPoint);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawView(pub RoomPoint);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Displacement {
    pub dx: i16,
    pub dy: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i16,
    pub y: i16,
}

const PICTURE_MIN: i16 = -128;
const PICTURE_MAX: i16 = 383;

impl ScreenPoint {
    pub(crate) const fn shifted(self, offset: Displacement) -> Self {
        Self {
            x: self.x.wrapping_add(offset.dx),
            y: self.y.wrapping_add(offset.dy),
        }
    }

    pub(crate) fn in_picture_window(self) -> bool {
        (PICTURE_MIN..=PICTURE_MAX).contains(&self.x)
            && (PICTURE_MIN..=PICTURE_MAX).contains(&self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectSlot(pub(crate) usize);

impl EffectSlot {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacementSlot(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShaftPictureOrder {
    Effect(Reverse<EffectSlot>),
    Overlay,
    Vent(PlacementSlot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureRequest {
    pub figure: FigureId,
    pub origin: ScreenPoint,
    pub order: ShaftPictureOrder,
}
