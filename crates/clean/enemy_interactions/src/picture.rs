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
pub struct PlacementSlot(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BodyChoice {
    Ordinary,
    Standing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevatorAtStart {
    Unlocked,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftRoute {
    Play { new_room_work: bool },
    Passage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftPictureOpportunity {
    /// No new drawing, draw-time shake spend or refresh. Publication stays with the scheduler.
    Hold,
    Prepare(ShaftPreparation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftPreparation {
    ordinary_play: bool,
    body: BodyChoice,
}

impl ShaftPictureOpportunity {
    /// Use the room schedule, not the visibility of the overlay or the publication timing.
    #[must_use]
    pub const fn for_turn(
        route: ShaftRoute,
        overlay_turn: bool,
        elevator_at_start: ElevatorAtStart,
    ) -> Self {
        if !overlay_turn
            || matches!(
                route,
                ShaftRoute::Play {
                    new_room_work: false
                }
            )
        {
            return Self::Hold;
        }
        let body = match elevator_at_start {
            ElevatorAtStart::Unlocked => BodyChoice::Ordinary,
            ElevatorAtStart::Locked => BodyChoice::Standing,
        };
        Self::Prepare(ShaftPreparation {
            ordinary_play: matches!(route, ShaftRoute::Play { .. }),
            body,
        })
    }

    /// A held picture does not consume the contributions. For a new picture,
    /// supply contributions in their owner's order within each drawing key.
    #[must_use]
    pub fn compose<T, H>(
        self,
        contributions: impl IntoIterator<Item = ShaftContribution<T, H>>,
    ) -> ShaftPicture<T, H> {
        let Self::Prepare(preparation) = self else {
            return ShaftPicture::Hold;
        };
        let mut ordered: Vec<_> = contributions
            .into_iter()
            .filter(|contribution| preparation.includes(contribution.order()))
            .collect();
        ordered.sort_by_key(ShaftContribution::order);
        ShaftPicture::Prepare(ordered)
    }
}

impl ShaftPreparation {
    /// Offer one dust visit even if the ordinary body is hidden by flicker.
    #[must_use]
    pub const fn dust_visit(self) -> bool {
        self.ordinary_play
    }

    /// The turn that reaches and locks the elevator still uses the ordinary body.
    #[must_use]
    pub const fn body_choice(self) -> BodyChoice {
        self.body
    }

    /// Whether to request this row on the new picture. Its owner may still omit the draw.
    #[must_use]
    pub fn includes(self, order: ShaftPictureOrder) -> bool {
        match order {
            ShaftPictureOrder::Countdown | ShaftPictureOrder::Dust => self.ordinary_play,
            ShaftPictureOrder::Body(body) => body == self.body_choice(),
            ShaftPictureOrder::HeldBody => !self.ordinary_play,
            ShaftPictureOrder::Effect(_)
            | ShaftPictureOrder::Overlay
            | ShaftPictureOrder::Vent(_) => true,
        }
    }
}

/// Earlier rows sort first. Slot keys rank effects and vents within their own rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShaftPictureOrder {
    Countdown,
    Effect(Reverse<EffectSlot>),
    Overlay,
    Dust,
    Body(BodyChoice),
    Vent(PlacementSlot),
    HeldBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureRequest {
    pub figure: FigureId,
    pub origin: ScreenPoint,
    pub order: ShaftPictureOrder,
}

/// A sprite carries the owner's complete draw payload, including its sprite-budget draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftContribution<T, H = T> {
    Sprite {
        order: ShaftPictureOrder,
        draw: T,
    },
    /// Appearance supplies a horizontal position but uses no sprite slot.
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
