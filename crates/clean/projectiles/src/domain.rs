pub use collision::ShotCount;
use core::num;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use types::Pair;
use types::supplies::{Ammo, Selectable};
use types::weapons::UpdateMode;

pub const EXHAUST_POSITIONS: usize = 18;
const BURST_COOLDOWN_CAP: u16 = 20;
const BURST_COOLDOWN_LIMIT: u16 = BURST_COOLDOWN_CAP + 1;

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
    pub const fn axes(self) -> Pair<i16> {
        match self {
            Self::DownLeft => Pair { x: -1, y: 1 },
            Self::DownRight => Pair { x: 1, y: 1 },
            Self::DownFacingLeft | Self::DownFacingRight => Pair { x: 0, y: 1 },
            Self::Left => Pair { x: -1, y: 0 },
            Self::Right => Pair { x: 1, y: 0 },
            Self::UpLeft => Pair { x: -1, y: -1 },
            Self::UpRight => Pair { x: 1, y: -1 },
            Self::UpFacingLeft | Self::UpFacingRight => Pair { x: 0, y: -1 },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameWord(pub u16);
impl FrameWord {
    pub(crate) const fn tick_to_zero(&mut self) -> bool {
        self.0 = self.0.wrapping_sub(1);
        self.0 == 0
    }

    pub(crate) fn run_down_cooldown(&mut self) {
        self.0 = self
            .0
            .cast_signed()
            .saturating_sub(1)
            .max(0)
            .cast_unsigned();
    }

    pub(crate) const fn cooldown_ready(self) -> bool {
        let [low, _] = self.0.to_le_bytes();
        low == 0
    }

    pub(crate) const fn cap_after_missile_burst(&mut self) {
        if !types::below(self.0, BURST_COOLDOWN_LIMIT) {
            *self = Self(BURST_COOLDOWN_CAP);
        }
    }
}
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

    pub(crate) const fn following(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: FrameHold,
    pub picture: PictureId,
    pub radius: Pair<Radius>,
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
pub struct SamusCentre(pub Pair<u16>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenOrigin(pub Pair<u16>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenCentre(pub Pair<u16>);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShootButton {
    Up,
    Held,
}
types::stored_choice!(ShootButton, false => Up, true => Held);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShootPress {
    None,
    New,
}
types::stored_choice!(ShootPress, false => None, true => New);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuzzleMotion {
    Stationary,
    Moving,
}
types::stored_choice!(MuzzleMotion, false => Stationary, true => Moving);

#[derive(Clone, Debug)]
pub struct CannonInput {
    pub shoot: ShootButton,
    pub new_press: ShootPress,
    pub previous_new_press: ShootPress,
    pub muzzle: Muzzle,
    pub previous_muzzle: MuzzleAim,
    pub muzzle_motion: MuzzleMotion,
    pub pending_aim: Option<Heading>,
    pub centre: SamusCentre,
}
impl CannonInput {
    #[must_use]
    pub const fn is_firing(&self) -> bool {
        matches!(self.shoot, ShootButton::Held)
    }

    #[must_use]
    pub const fn has_new_press(&self) -> bool {
        matches!(self.new_press, ShootPress::New)
            || matches!(self.previous_new_press, ShootPress::New)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissileRelease {
    Allowed,
    Held,
}
impl From<bool> for MissileRelease {
    fn from(eligible: bool) -> Self {
        if eligible { Self::Allowed } else { Self::Held }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissileSelection {
    Unselected,
    Selected,
    OneShot,
}
impl MissileSelection {
    #[must_use]
    pub const fn from_selection(item: Option<Selectable>, one_shot: Option<Selectable>) -> Self {
        match item {
            Some(Selectable::Ammo(Ammo::Missiles)) if one_shot.is_some() => Self::OneShot,
            Some(Selectable::Ammo(Ammo::Missiles)) => Self::Selected,
            _ => Self::Unselected,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileSupply {
    pub release: MissileRelease,
    pub selection: MissileSelection,
    pub ammo: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(Deserialize), serde(from = "bool"))]
pub enum CannonClock {
    #[default]
    Running,
    Stopped,
}
impl CannonClock {
    #[must_use]
    pub const fn running(self) -> bool {
        matches!(self, Self::Running)
    }
}
impl From<bool> for CannonClock {
    fn from(stopped: bool) -> Self {
        if stopped {
            Self::Stopped
        } else {
            Self::Running
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomScreens(pub Pair<u16>);
#[derive(Clone, Debug)]
pub struct UpdateInput {
    pub mode: UpdateMode,
    pub clock: CannonClock,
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
    pub position: Pair<FixedPosition>,
    pub heading: Heading,
    pub speed: Pair<BeamSpeed>,
    pub radius: Pair<Radius>,
    pub damage: Damage,
    pub trail: FrameWord,
    pub clip: ClipId,
    pub next_frame: ClipFrame,
    pub remaining_hold: FrameWord,
    pub picture: Option<PictureId>,
    pub trail_appearance: Option<TrailAppearanceId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ShotConsumption {
    Available,
    Consumed,
}
types::stored_choice!(ShotConsumption, false => Available, true => Consumed);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotState {
    Free {
        trail: FrameWord,
        retained_fraction: Pair<PixelFraction>,
    },
    Flying {
        body: ShotBody,
        consumed: ShotConsumption,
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
    fn contact_shot(&self) -> collision::ContactShot {
        match self {
            Self::Free { .. } => collision::ContactShot::Free,
            Self::Impact { .. } => collision::ContactShot::Impact,
            Self::Flying { body, consumed } => collision::ContactShot::Power {
                figure: types::Hitbox {
                    centre: Pair {
                        x: num::Wrapping(body.position.x.integer()),
                        y: num::Wrapping(body.position.y.integer()),
                    },
                    radius: Pair {
                        x: num::Wrapping(u16::from(body.radius.x.0)),
                        y: num::Wrapping(u16::from(body.radius.y.0)),
                    },
                },
                consumed: bool::from(*consumed),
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
    pub position: Pair<u16>,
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
        Self::reset(EnumMap::from_fn(|_| Pair {
            x: PixelFraction(0),
            y: PixelFraction(0),
        }))
    }
    #[must_use]
    pub fn reset(fractions: EnumMap<ShotSlot, Pair<PixelFraction>>) -> Self {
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
            *consumed = ShotConsumption::Consumed;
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
            .map(|slot| (slot, self.slots[slot].contact_shot()));
        let slot = collision::consumption(conditions, door, self.count, shots)?;
        self.consume(slot);
        Some(slot)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub slot: ShotSlot,
    pub heading: Heading,
    pub axis: Axis,
    pub centre: Pair<u16>,
    pub radius: Pair<Radius>,
    pub leading_boundary: u16,
    pub perpendicular_start: u16,
    pub cell_count: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(Deserialize), serde(from = "bool"))]
pub enum ContactResponse {
    Blocks,
    Passes,
}
#[cfg(test)]
impl From<bool> for ContactResponse {
    fn from(blocked: bool) -> Self {
        if blocked { Self::Blocks } else { Self::Passes }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContactRefusal<R> {
    Cell {
        contact: Contact,
        ordinal: u16,
        reason: R,
    },
    Point {
        slot: ShotSlot,
        centre: Pair<u16>,
        reason: R,
    },
}

impl<R> ContactRefusal<R> {
    pub fn into_reason(self) -> R {
        match self {
            Self::Cell { reason, .. } | Self::Point { reason, .. } => reason,
        }
    }
}

/// Queries run on a clone whose mutable reaction state is independent of the original.
pub trait World: Clone {
    type Refusal;

    fn contact_cell(
        &mut self,
        contact: &Contact,
        cell: u16,
    ) -> Result<ContactResponse, Self::Refusal>;
    fn contact_point(
        &mut self,
        slot: ShotSlot,
        centre: Pair<u16>,
    ) -> Result<ContactResponse, Self::Refusal>;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    FireSound(ShotSlot),
    Protection(collision::ProtectionFrames),
    PendingAimConsumed,
    ImpactSound(ShotSlot),
    Trail {
        slot: ShotSlot,
        position: Pair<FixedPosition>,
        picture: Option<PictureId>,
        appearance: Option<TrailAppearanceId>,
    },
    MissileDebit,
    ClearSelection,
    PuffRequest {
        slot: ShotSlot,
        centre: Pair<u16>,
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
pub const INTRO_PRESENTATIONS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroPresentation {
    pub first: IntroPictures,
    pub second: IntroPictures,
}
