use core::num;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use types::weapons::UpdateMode;

pub const EXHAUST_POSITIONS: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum ShotSlot {
    Slot0,
    Slot1,
    Slot2,
    Slot3,
    Slot4,
}
impl ShotSlot {
    pub const DESCENDING: [Self; 5] = [
        Self::Slot4,
        Self::Slot3,
        Self::Slot2,
        Self::Slot1,
        Self::Slot0,
    ];
    #[must_use]
    pub const fn even(self) -> bool {
        matches!(self, Self::Slot0 | Self::Slot2 | Self::Slot4)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Heading {
    DownLeft,
    DownRight,
    DownFacingLeft,
    DownFacingRight,
    Left,
    Right,
    UpLeft,
    UpRight,
    UpFacingLeft,
    UpFacingRight,
}
impl Heading {
    #[must_use]
    pub const fn axes(self) -> Axes<i16> {
        match self {
            Self::DownLeft => Axes { x: -1, y: 1 },
            Self::DownRight => Axes { x: 1, y: 1 },
            Self::DownFacingLeft | Self::DownFacingRight => Axes { x: 0, y: 1 },
            Self::Left => Axes { x: -1, y: 0 },
            Self::Right => Axes { x: 1, y: 0 },
            Self::UpLeft => Axes { x: -1, y: -1 },
            Self::UpRight => Axes { x: 1, y: -1 },
            Self::UpFacingLeft | Self::UpFacingRight => Axes { x: 0, y: -1 },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Axes<T> {
    pub x: T,
    pub y: T,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameWord(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCount(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedPosition(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelFraction(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeamSpeed(pub i16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Radius(pub u8);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Damage(pub(crate) u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FrameHold(pub(crate) u16);
const MAX_NONNEGATIVE: u16 = 32767;
macro_rules! nonnegative_word {
    ($name:ident) => {
        impl $name {
            #[must_use]
            pub const fn new(value: u16) -> Option<Self> {
                if value <= MAX_NONNEGATIVE {
                    Some(Self(value))
                } else {
                    None
                }
            }
            #[must_use]
            pub const fn value(self) -> u16 {
                self.0
            }
        }
        impl TryFrom<u16> for $name {
            type Error = &'static str;
            fn try_from(value: u16) -> Result<Self, Self::Error> {
                Self::new(value).ok_or("value exceeds nonnegative word range")
            }
        }
        impl From<$name> for u16 {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}
nonnegative_word!(Damage);
nonnegative_word!(FrameHold);
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ClipId(pub String);
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureId(pub String);
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TrailAppearanceId(pub String);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipFrame(usize);
impl ClipFrame {
    #[must_use]
    pub const fn new(index: usize, frame_count: usize) -> Option<Self> {
        if index <= frame_count {
            Some(Self(index))
        } else {
            None
        }
    }
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
    pub(crate) const fn at(index: usize) -> Self {
        Self(index)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: FrameHold,
    pub picture: PictureId,
    pub radius: Axes<Radius>,
    pub trail_appearance: Option<TrailAppearanceId>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipEnding {
    Remove,
    RepeatFrom(ClipFrame),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub ending: ClipEnding,
}
pub type ClipLibrary = BTreeMap<ClipId, Clip>;
#[derive(Clone, Debug)]
pub struct PowerBeam {
    pub damage: Damage,
    pub flying_clips: EnumMap<Heading, ClipId>,
    pub impact_clip: ClipId,
    pub clips: ClipLibrary,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExhaustFrame {
    pub hold: num::NonZeroU16,
    pub picture: PictureId,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExhaustAppearance {
    pub offset: Offset,
    pub frames: Vec<ExhaustFrame>,
}
#[derive(Clone, Debug)]
pub struct MissileContent {
    pub damage: Damage,
    pub flight_clip: ClipId,
    pub impact_clip: ClipId,
    pub clips: ClipLibrary,
    pub exhaust: BTreeMap<TrailAppearanceId, ExhaustAppearance>,
}
#[derive(Clone, Debug)]
pub struct WeaponContent {
    pub beam: PowerBeam,
    pub missile: MissileContent,
}
impl WeaponContent {
    #[must_use]
    pub const fn clips(&self, kind: ShotKind) -> &ClipLibrary {
        match kind {
            ShotKind::Beam => &self.beam.clips,
            ShotKind::Missile(_) => &self.missile.clips,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offset {
    pub x: i64,
    pub y: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuzzleAim {
    Forbidden,
    PreviousAim,
    Aimed(Heading),
}
#[derive(Clone, Debug)]
pub struct Muzzle {
    pub aim: MuzzleAim,
    pub lift: u64,
    pub stationary: EnumMap<Heading, Offset>,
    pub moving: EnumMap<Heading, Offset>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamusCentre(pub Axes<u16>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenOrigin(pub Axes<u16>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenCentre(pub Axes<u16>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementDistance {
    pub whole: u16,
    pub fraction: PixelFraction,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inheritance {
    pub left: MovementDistance,
    pub right: MovementDistance,
    pub up: MovementDistance,
    pub down: MovementDistance,
    pub camera_vertical_fraction: PixelFraction,
}
impl Inheritance {
    #[must_use]
    pub const fn stationary() -> Self {
        let zero = MovementDistance {
            whole: 0,
            fraction: PixelFraction(0),
        };
        Self {
            left: zero,
            right: zero,
            up: zero,
            down: zero,
            camera_vertical_fraction: PixelFraction(0),
        }
    }
}
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent neighbouring actions and muzzle selection are specified inputs"
)]
#[derive(Clone, Debug)]
pub struct CannonInput {
    pub shoot: bool,
    pub new_press: bool,
    pub previous_new_press: bool,
    pub muzzle: Muzzle,
    pub previous_muzzle: MuzzleAim,
    pub moving_muzzle: bool,
    pub pending_aim: Option<Heading>,
    pub centre: SamusCentre,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileSupply {
    pub eligible: bool,
    pub selected: bool,
    pub ammo: u16,
    pub cancel_after_shot: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomScreens(pub Axes<u16>);
#[derive(Clone, Debug)]
pub struct UpdateInput {
    pub mode: UpdateMode,
    pub time_stopped: bool,
    pub cannon: CannonInput,
    pub inheritance: Inheritance,
    pub camera: ScreenOrigin,
    pub room: RoomScreens,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissileLaunch {
    Pending,
    Launched,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotKind {
    Beam,
    Missile(MissileLaunch),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotBody {
    pub kind: ShotKind,
    pub position: Axes<FixedPosition>,
    pub heading: Heading,
    pub speed: Axes<BeamSpeed>,
    pub radius: Axes<Radius>,
    pub damage: Damage,
    pub trail: FrameWord,
    pub clip: ClipId,
    pub next_frame: ClipFrame,
    pub remaining_hold: FrameWord,
    pub picture: Option<PictureId>,
    pub trail_appearance: Option<TrailAppearanceId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotState {
    Free {
        trail: FrameWord,
        retained_fraction: Axes<PixelFraction>,
    },
    Flying {
        body: ShotBody,
        consumed: bool,
    },
    Impact {
        body: ShotBody,
    },
}
impl ShotState {
    #[must_use]
    pub const fn body(&self) -> Option<&ShotBody> {
        match self {
            Self::Free { .. } => None,
            Self::Flying { body, .. } | Self::Impact { body } => Some(body),
        }
    }
    fn contact_body(&self) -> collision::ShotBody {
        match self {
            Self::Free { .. } => collision::ShotBody::Free,
            Self::Impact { .. } => collision::ShotBody::Impact,
            Self::Flying { body, consumed } => collision::ShotBody::Power {
                figure: collision::ContactBox {
                    centre: collision::Centre {
                        x: body.position.x.integer(),
                        y: body.position.y.integer(),
                    },
                    radii: collision::Radii {
                        x: u16::from(body.radius.x.0),
                        y: u16::from(body.radius.y.0),
                    },
                },
                consumed: *consumed,
            },
        }
    }
    pub(crate) const fn body_mut(&mut self) -> Option<&mut ShotBody> {
        match self {
            Self::Free { .. } => None,
            Self::Flying { body, .. } | Self::Impact { body } => Some(body),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustPuff {
    pub position: Axes<u16>,
    pub appearance: TrailAppearanceId,
    pub picture: Option<PictureId>,
    pub next_frame: ClipFrame,
    pub remaining_hold: FrameWord,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExhaustSlot {
    Free,
    Puff(ExhaustPuff),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub cooldown: FrameWord,
    pub count: ShotCount,
    pub slots: EnumMap<ShotSlot, ShotState>,
    pub exhaust: [ExhaustSlot; EXHAUST_POSITIONS],
}
impl State {
    #[must_use]
    pub fn newly_created() -> Self {
        Self::without_shots(EnumMap::from_fn(|_| Axes {
            x: PixelFraction(0),
            y: PixelFraction(0),
        }))
    }
    #[must_use]
    pub fn reset(fractions: EnumMap<ShotSlot, Axes<PixelFraction>>) -> Self {
        Self::without_shots(fractions)
    }
    fn without_shots(fractions: EnumMap<ShotSlot, Axes<PixelFraction>>) -> Self {
        Self {
            cooldown: FrameWord(0),
            count: ShotCount(0),
            slots: EnumMap::from_fn(|slot| ShotState::Free {
                trail: FrameWord(0),
                retained_fraction: fractions[slot],
            }),
            exhaust: std::array::from_fn(|_| ExhaustSlot::Free),
        }
    }
    pub fn consume(&mut self, slot: ShotSlot) {
        if let ShotState::Flying { consumed, .. } = &mut self.slots[slot] {
            *consumed = true;
        }
    }
    pub fn contact_door(
        &mut self,
        conditions: collision::ContactConditions,
        door: collision::DoorContact,
    ) -> Option<ShotSlot> {
        let shots = ShotSlot::DESCENDING
            .into_iter()
            .rev()
            .map(|slot| (slot, self.slots[slot].contact_body()));
        let slot =
            collision::consumption(conditions, door, collision::ShotCount(self.count.0), shots)?;
        self.consume(slot);
        Some(slot)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    pub slot: ShotSlot,
    pub heading: Heading,
    pub axis: Axis,
    pub centre: Axes<u16>,
    pub radius: Axes<Radius>,
    pub leading_boundary: u16,
    pub perpendicular_start: u16,
    pub cell_count: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactResponse {
    Blocks,
    Passes,
}
pub trait World {
    fn contact_cell(&mut self, contact: &Contact, cell: u16) -> ContactResponse;
    fn contact_point(&mut self, slot: ShotSlot, centre: Axes<u16>) -> ContactResponse;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    FireSound(ShotSlot),
    Protection(FrameWord),
    PendingAimConsumed,
    ImpactSound(ShotSlot),
    Trail {
        slot: ShotSlot,
        position: Axes<FixedPosition>,
        picture: Option<PictureId>,
        appearance: Option<TrailAppearanceId>,
    },
    MissileDebit,
    ClearSelection,
    PuffRequest {
        slot: ShotSlot,
        centre: Axes<u16>,
        appearance: Option<TrailAppearanceId>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileCandidate {
    pub slot: ShotSlot,
    pub whole_x: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroFightUpdate {
    pub events: Vec<Event>,
    pub candidates: Vec<MissileCandidate>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlickerPhase {
    Even,
    Odd,
}
#[derive(Clone, Debug)]
pub enum DrawView {
    Normal(ScreenOrigin),
    Rotating(EnumMap<ShotSlot, ScreenCentre>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureIntent {
    pub slot: ShotSlot,
    pub picture: PictureId,
    pub screen: ScreenCentre,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureIntents {
    pub flying: Vec<PictureIntent>,
    pub impact: Vec<PictureIntent>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExhaustIntent {
    pub position: usize,
    pub picture: PictureId,
    pub screen: ScreenCentre,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroPictures {
    pub missiles: Vec<PictureIntent>,
    pub exhaust: Vec<ExhaustIntent>,
}
