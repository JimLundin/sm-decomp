use std::cmp::{Ordering, Reverse};
use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

use types::bounded::{Bounded, add_words, subtract_words};

use crate::clock::ActorClock;
use crate::slots::Slot;

pub use crate::shaft::look::FigureId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPoint {
    pub x: u16,
    pub y: u16,
}

impl From<types::Pair<types::Px>> for RoomPoint {
    fn from(
        types::Pair {
            x: core::num::Wrapping(x),
            y: core::num::Wrapping(y),
        }: types::Pair<types::Px>,
    ) -> Self {
        Self { x, y }
    }
}

const fn screen_difference(position: u16, origin: u16) -> i16 {
    subtract_words(position, origin).cast_signed()
}

impl RoomPoint {
    pub(crate) const fn relative_to(self, view: Self) -> ScreenPoint {
        ScreenPoint {
            x: screen_difference(self.x, view.x),
            y: screen_difference(self.y, view.y),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreScrollView(pub RoomPoint);

impl PreScrollView {
    pub(crate) const fn on_screen(self, point: RoomPoint) -> ScreenPoint {
        point.relative_to(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawView(pub RoomPoint);

impl DrawView {
    pub(crate) const fn on_screen(self, point: RoomPoint) -> ScreenPoint {
        point.relative_to(self.0)
    }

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
        let origin = self.on_screen(mount) + offset + shake;
        if origin.is_in_picture() {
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

impl Add<Displacement> for ScreenPoint {
    type Output = Self;

    fn add(self, offset: Displacement) -> Self {
        Self {
            x: add_words(self.x.cast_unsigned(), offset.dx.cast_unsigned())
                .value
                .get()
                .cast_signed(),
            y: add_words(self.y.cast_unsigned(), offset.dy.cast_unsigned())
                .value
                .get()
                .cast_signed(),
        }
    }
}

impl Sub<Displacement> for ScreenPoint {
    type Output = Self;

    fn sub(self, offset: Displacement) -> Self {
        Self {
            x: screen_difference(self.x.cast_unsigned(), offset.dx.cast_unsigned()),
            y: screen_difference(self.y.cast_unsigned(), offset.dy.cast_unsigned()),
        }
    }
}

impl Sub for ScreenPoint {
    type Output = Displacement;

    fn sub(self, other: Self) -> Displacement {
        Displacement {
            dx: screen_difference(self.x.cast_unsigned(), other.x.cast_unsigned()),
            dy: screen_difference(self.y.cast_unsigned(), other.y.cast_unsigned()),
        }
    }
}

impl ScreenPoint {
    pub(crate) fn is_in_picture(self) -> bool {
        (PICTURE_MIN..=PICTURE_MAX).contains(&self.x)
            && (PICTURE_MIN..=PICTURE_MAX).contains(&self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectSlot(Bounded<u8, 0, LAST_EFFECT_SLOT>);

const LAST_EFFECT_SLOT: u16 = 17;
pub(crate) const EFFECT_SLOT_COUNT: usize = Bounded::<u8, 0, LAST_EFFECT_SLOT>::COUNT;

impl EffectSlot {
    #[must_use]
    pub const fn new(index: usize) -> Option<Self> {
        if index >= EFFECT_SLOT_COUNT {
            None
        } else {
            let [low, ..] = index.to_le_bytes();
            match Bounded::<u8, 0, LAST_EFFECT_SLOT>::new(low) {
                Some(slot) => Some(Self(slot)),
                None => None,
            }
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        types::bounded::byte_index(self.0.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyChoice {
    Ordinary,
    Standing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ElevatorAtStart {
    Unlocked,
    Locked,
}

impl ElevatorAtStart {
    #[must_use]
    pub const fn room_lock(self) -> types::RoomLock {
        match self {
            Self::Unlocked => types::RoomLock::Open,
            Self::Locked => types::RoomLock::Locked,
        }
    }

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
        match reach {
            Some(_) => Self::Locked,
            None => self,
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum ShaftRoomWork {
    Continued,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum OverlayVisit {
    Visited,
    Skipped,
}

impl OverlayVisit {
    #[must_use]
    pub const fn from_turn(turn: Option<super::overlay::OverlayTurn>) -> Self {
        match turn {
            Some(_) => Self::Visited,
            None => Self::Skipped,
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
        match (overlay, route) {
            (OverlayVisit::Skipped, _) | (_, ShaftRoute::Play(ShaftRoomWork::Held)) => Self::Hold,
            (OverlayVisit::Visited, ShaftRoute::Play(ShaftRoomWork::Continued)) => {
                Self::Prepare(ShaftPreparation::Ordinary(shaft_body(elevator_at_start)))
            }
            (OverlayVisit::Visited, ShaftRoute::Passage) => {
                Self::Prepare(ShaftPreparation::Passage(shaft_body(elevator_at_start)))
            }
        }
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

const fn shaft_body(elevator: ElevatorAtStart) -> BodyChoice {
    match elevator {
        ElevatorAtStart::Unlocked => BodyChoice::Ordinary,
        ElevatorAtStart::Locked => BodyChoice::Standing,
    }
}

impl ShaftPreparation {
    #[must_use]
    pub fn compose<T, H>(
        self,
        contributions: impl IntoIterator<Item = ShaftContribution<T, H>>,
    ) -> Vec<ShaftContribution<T, H>> {
        let mut ordered = Vec::from_iter(
            contributions
                .into_iter()
                .filter(|contribution| self.has_order(contribution.order())),
        );
        ordered.sort_by(ShaftContribution::compare_order);
        ordered
    }

    #[must_use]
    pub fn visit<T>(self, order: ShaftPictureOrder, draw: impl FnOnce() -> T) -> Option<T> {
        if self.has_order(order) {
            Some(draw())
        } else {
            None
        }
    }

    #[must_use]
    pub const fn is_dust_visit(self) -> bool {
        matches!(self, Self::Ordinary(_))
    }

    #[must_use]
    pub const fn body_choice(self) -> BodyChoice {
        match self {
            Self::Ordinary(body) | Self::Passage(body) => body,
        }
    }

    #[must_use]
    pub fn has_order(self, order: ShaftPictureOrder) -> bool {
        match order {
            ShaftPictureOrder::Countdown | ShaftPictureOrder::Dust => self.is_dust_visit(),
            ShaftPictureOrder::Body(body) => body == self.body_choice(),
            ShaftPictureOrder::HeldBody => matches!(self, Self::Passage(_)),
            ShaftPictureOrder::Effect(_)
            | ShaftPictureOrder::Overlay
            | ShaftPictureOrder::Vent(_) => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftPictureOrder {
    Countdown,
    Effect(Reverse<EffectSlot>),
    Overlay,
    Dust,
    Body(BodyChoice),
    Vent(Slot),
    HeldBody,
}

impl ShaftPictureOrder {
    const fn priority(self) -> u8 {
        match self {
            Self::Countdown => 0,
            Self::Effect(_) => 1,
            Self::Overlay => 2,
            Self::Dust => 3,
            Self::Body(BodyChoice::Ordinary) => 4,
            Self::Body(BodyChoice::Standing) => 5,
            Self::Vent(_) => 6,
            Self::HeldBody => 7,
        }
    }

    fn compare(self, other: Self) -> Ordering {
        match (self, other) {
            (Self::Effect(a), Self::Effect(b)) => a.cmp(&b),
            (Self::Vent(a), Self::Vent(b)) => a.cmp(&b),
            _ => self.priority().cmp(&other.priority()),
        }
    }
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
        if (i32::from(u8::MIN)..=i32::from(u8::MAX)).contains(&row) {
            row
        } else {
            i32::from(hidden)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftContribution<T, H = T> {
    Sprite { order: ShaftPictureOrder, draw: T },
    HorizontalDust(H),
}

impl<T, H> ShaftContribution<T, H> {
    fn compare_order(&self, other: &Self) -> Ordering {
        self.order().compare(other.order())
    }

    #[must_use]
    pub const fn order(&self) -> ShaftPictureOrder {
        match self {
            &Self::Sprite { order, .. } => order,
            Self::HorizontalDust(_) => ShaftPictureOrder::Dust,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShaftPicture<T, H = T> {
    Hold,
    Prepare(Vec<ShaftContribution<T, H>>),
}
