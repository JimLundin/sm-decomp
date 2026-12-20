use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::clock::ActorClock;
use crate::slots::Slot;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPoint {
    pub x: u16,
    pub y: u16,
}

impl From<types::Pair<types::Px>> for RoomPoint {
    fn from(point: types::Pair<types::Px>) -> Self {
        Self {
            x: point.x.0,
            y: point.y.0,
        }
    }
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

impl DrawView {
    pub(crate) fn mounted_origin(
        self,
        mount: RoomPoint,
        offset: Displacement,
        clock: &mut ActorClock,
    ) -> Option<ScreenPoint> {
        let shake = Displacement {
            dx: clock.spend_shake(),
            dy: 0,
        };
        let origin = mount.relative_to(self.0).shifted(offset).shifted(shake);
        if origin.in_picture_window() {
            Some(origin)
        } else {
            None
        }
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectSlot(pub(crate) usize);

pub(crate) const EFFECT_SLOT_COUNT: usize = 18;

impl EffectSlot {
    #[must_use]
    pub const fn new(index: usize) -> Option<Self> {
        if index < EFFECT_SLOT_COUNT {
            Some(Self(index))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BodyChoice {
    Ordinary,
    Standing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ElevatorAtStart {
    Unlocked,
    Locked,
}

types::stored_choice!(ElevatorAtStart, false => Unlocked, true => Locked);

impl ElevatorAtStart {
    #[must_use]
    pub const fn is_locked(self) -> bool {
        matches!(self, Self::Locked)
    }

    #[must_use]
    pub fn before_reach<T>(self, visit: impl FnOnce() -> T) -> Option<T> {
        match self {
            Self::Unlocked => Some(visit()),
            Self::Locked => None,
        }
    }

    #[must_use]
    pub const fn reached(self, reach: Option<super::rotation::ElevatorLock>) -> Self {
        if reach.is_some() { Self::Locked } else { self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftRoute {
    Play(ShaftRoomWork),
    Passage,
}

impl ShaftRoute {
    #[must_use]
    pub fn ordinary_draw<T>(self, visit: impl FnOnce() -> T) -> Option<T> {
        match self {
            Self::Play(ShaftRoomWork::Continued) => Some(visit()),
            Self::Play(ShaftRoomWork::Held) | Self::Passage => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftRoomWork {
    Continued,
    Held,
}

impl From<bool> for ShaftRoomWork {
    fn from(new_work: bool) -> Self {
        if new_work {
            Self::Continued
        } else {
            Self::Held
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayVisit {
    Visited,
    Skipped,
}

impl From<bool> for OverlayVisit {
    fn from(visited: bool) -> Self {
        if visited {
            Self::Visited
        } else {
            Self::Skipped
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftPictureOpportunity {
    Hold,
    Prepare(ShaftPreparation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftPreparation {
    Ordinary(BodyChoice),
    Passage(BodyChoice),
}

impl ShaftPictureOpportunity {
    #[must_use]
    pub const fn preparation(self) -> Option<ShaftPreparation> {
        match self {
            Self::Hold => None,
            Self::Prepare(preparation) => Some(preparation),
        }
    }

    #[must_use]
    pub const fn for_turn(
        route: ShaftRoute,
        overlay: OverlayVisit,
        elevator_at_start: ElevatorAtStart,
    ) -> Self {
        if matches!(overlay, OverlayVisit::Skipped)
            || matches!(route, ShaftRoute::Play(ShaftRoomWork::Held))
        {
            return Self::Hold;
        }
        let body = match elevator_at_start {
            ElevatorAtStart::Unlocked => BodyChoice::Ordinary,
            ElevatorAtStart::Locked => BodyChoice::Standing,
        };
        Self::Prepare(match route {
            ShaftRoute::Play(_) => ShaftPreparation::Ordinary(body),
            ShaftRoute::Passage => ShaftPreparation::Passage(body),
        })
    }

    #[must_use]
    pub fn compose<T, H>(
        self,
        contributions: impl IntoIterator<Item = ShaftContribution<T, H>>,
    ) -> ShaftPicture<T, H> {
        let Self::Prepare(preparation) = self else {
            return ShaftPicture::Hold;
        };
        ShaftPicture::Prepare(preparation.compose(contributions))
    }
}

impl ShaftPreparation {
    #[must_use]
    pub fn compose<T, H>(
        self,
        contributions: impl IntoIterator<Item = ShaftContribution<T, H>>,
    ) -> Vec<ShaftContribution<T, H>> {
        let mut ordered: Vec<_> = contributions
            .into_iter()
            .filter(|contribution| self.includes(contribution.order()))
            .collect();
        ordered.sort_by_key(ShaftContribution::order);
        ordered
    }

    #[must_use]
    pub fn visit<T>(self, order: ShaftPictureOrder, draw: impl FnOnce() -> T) -> Option<T> {
        if self.includes(order) {
            Some(draw())
        } else {
            None
        }
    }

    #[must_use]
    pub const fn dust_visit(self) -> bool {
        matches!(self, Self::Ordinary(_))
    }

    #[must_use]
    pub const fn body_choice(self) -> BodyChoice {
        match self {
            Self::Ordinary(body) | Self::Passage(body) => body,
        }
    }

    #[must_use]
    pub fn includes(self, order: ShaftPictureOrder) -> bool {
        match order {
            ShaftPictureOrder::Countdown | ShaftPictureOrder::Dust => self.dust_visit(),
            ShaftPictureOrder::Body(body) => body == self.body_choice(),
            ShaftPictureOrder::HeldBody => matches!(self, Self::Passage(_)),
            ShaftPictureOrder::Effect(_)
            | ShaftPictureOrder::Overlay
            | ShaftPictureOrder::Vent(_) => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShaftPictureOrder {
    Countdown,
    Effect(Reverse<EffectSlot>),
    Overlay,
    Dust,
    Body(BodyChoice),
    Vent(Slot),
    HeldBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureRequest {
    pub figure: FigureId,
    pub origin: ScreenPoint,
    pub order: ShaftPictureOrder,
}

impl FigureRequest {
    #[must_use]
    pub fn burst_piece_row(row: i32, hidden: u8) -> i32 {
        i32::from(u8::try_from(row).unwrap_or(hidden))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftContribution<T, H = T> {
    Sprite { order: ShaftPictureOrder, draw: T },
    HorizontalDust(H),
}

impl<T, H> ShaftContribution<T, H> {
    #[must_use]
    pub const fn order(&self) -> ShaftPictureOrder {
        match self {
            Self::Sprite { order, .. } => *order,
            Self::HorizontalDust(_) => ShaftPictureOrder::Dust,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShaftPicture<T, H = T> {
    Hold,
    Prepare(Vec<ShaftContribution<T, H>>),
}
