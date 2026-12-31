pub use collision::ShotConsumption;
pub use collision::ShotCount;
use core::num;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use std::collections::BTreeMap;
use types::Pair;
use types::bounded::subtract_words;
pub use types::supplies::MissileSelection;
use types::weapons::{FiringDirection, UpdateMode};

pub const EXHAUST_POSITIONS: usize = 18;
const BURST_COOLDOWN_CAP: u16 = 20;
const BURST_COOLDOWN_LIMIT: u16 = BURST_COOLDOWN_CAP + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Enum, Serialize, Deserialize)]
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
    pub const fn is_even(self) -> bool {
        matches!(self, Self::Slot0 | Self::Slot2 | Self::Slot4)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappingTimer(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Countdown {
    Running,
    Elapsed,
}

impl WrappingTimer {
    pub(crate) const fn tick(&mut self) -> Countdown {
        self.0 = subtract_words(self.0, 1);
        if self.0 == 0 {
            Countdown::Elapsed
        } else {
            Countdown::Running
        }
    }

    #[must_use]
    pub const fn counter_word(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotCooldown(pub u16);
impl ShotCooldown {
    pub(crate) fn run_down_cooldown(&mut self) {
        self.0 = self
            .0
            .cast_signed()
            .saturating_sub(1)
            .max(0)
            .cast_unsigned();
    }

    pub(crate) const fn hold(&mut self, frames: u16) {
        self.0 = frames;
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }

    pub(crate) const fn is_ready(self) -> bool {
        let [low, _] = self.0.to_le_bytes();
        low == 0
    }

    pub(crate) const fn cap_burst_cooldown(&mut self) {
        if !types::is_below(self.0, BURST_COOLDOWN_LIMIT) {
            self.0 = BURST_COOLDOWN_CAP;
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
const MAX_NONNEGATIVE: u16 = 32767;

types::bounded_quantity! {
    pub struct Damage(Bounded<u16, 0, MAX_NONNEGATIVE>) as u16;
}

types::bounded_quantity! {
    pub struct FrameHold(Bounded<u16, 0, MAX_NONNEGATIVE>) as u16;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PowerClipId {
    Flight(FiringDirection),
    Impact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ClipId {
    PowerBeam(PowerClipId),
    CinematicMissileFlight,
    CinematicMissileImpact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PowerTrailId(pub u16);

impl PowerTrailId {
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TrailAppearanceId {
    PowerBeam(PowerTrailId),
    CinematicMissileExhaust,
}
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum ClipEnding {
    Remove,
    RepeatFrom(ClipFrame),
}

impl ClipEnding {
    #[must_use]
    pub const fn can_fit(self, frame_count: usize) -> bool {
        match self {
            Self::Remove => true,
            Self::RepeatFrom(target) => target.index() < frame_count,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub ending: ClipEnding,
}
pub type ClipLibrary = BTreeMap<ClipId, Clip>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerBeam {
    pub damage: Damage,
    pub flying_clips: EnumMap<FiringDirection, ClipId>,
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissileContent {
    pub damage: Damage,
    pub flight_clip: ClipId,
    pub impact_clip: ClipId,
    pub clips: ClipLibrary,
    pub exhaust: BTreeMap<TrailAppearanceId, ExhaustAppearance>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum MuzzleAim {
    Forbidden,
    PreviousAim,
    Aimed(FiringDirection),
}
#[derive(Clone, Debug)]
pub struct Muzzle {
    pub aim: MuzzleAim,
    pub lift: u64,
    pub stationary: EnumMap<FiringDirection, Offset>,
    pub moving: EnumMap<FiringDirection, Offset>,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ShootButton {
    Up,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ShootPress {
    None,
    New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum MuzzleMotion {
    Stationary,
    Moving,
}

#[derive(Clone, Debug)]
pub struct CannonInput {
    pub shoot: ShootButton,
    pub new_press: ShootPress,
    pub previous_new_press: ShootPress,
    pub muzzle: Muzzle,
    pub previous_muzzle: MuzzleAim,
    pub muzzle_motion: MuzzleMotion,
    pub pending_aim: Option<FiringDirection>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum MissileRelease {
    Allowed,
    Held,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileSupply {
    pub release: MissileRelease,
    pub selection: MissileSelection,
    pub ammo: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CannonClock {
    Running,
    Stopped,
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
    pub heading: FiringDirection,
    pub speed: Pair<BeamSpeed>,
    pub radius: Pair<Radius>,
    pub damage: Damage,
    pub trail: WrappingTimer,
    pub clip: ClipId,
    pub next_frame: ClipFrame,
    pub remaining_hold: WrappingTimer,
    pub picture: Option<PictureId>,
    pub trail_appearance: Option<TrailAppearanceId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotState {
    Free {
        trail: WrappingTimer,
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
    const fn free_from_fraction(_: ShotSlot, retained_fraction: Pair<PixelFraction>) -> Self {
        Self::Free {
            trail: WrappingTimer(0),
            retained_fraction,
        }
    }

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
                    centre: {
                        let Pair { x, y } = body.centre();
                        Pair {
                            x: num::Wrapping(x),
                            y: num::Wrapping(y),
                        }
                    },
                    radius: Pair {
                        x: body.radius.x.pixels(),
                        y: body.radius.y.pixels(),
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
    pub position: Pair<u16>,
    pub appearance: TrailAppearanceId,
    pub picture: Option<PictureId>,
    pub next_frame: ClipFrame,
    pub remaining_hold: WrappingTimer,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExhaustSlot {
    Free,
    Puff(ExhaustPuff),
}
impl ExhaustSlot {
    pub(crate) const fn hold(&mut self, puff: ExhaustPuff) {
        *self = Self::Puff(puff);
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub cooldown: ShotCooldown,
    pub count: ShotCount,
    pub slots: EnumMap<ShotSlot, ShotState>,
    pub exhaust: [ExhaustSlot; EXHAUST_POSITIONS],
}
impl State {
    pub fn hold_shot(&mut self, slot: ShotSlot, state: ShotState, count: ShotCount) {
        self.slots[slot] = state;
        self.count = count;
    }

    #[must_use]
    pub fn newly_created() -> Self {
        Self::reset(EnumMap::from_array(std::array::repeat(Pair {
            x: PixelFraction(0),
            y: PixelFraction(0),
        })))
    }
    #[must_use]
    pub fn reset(fractions: EnumMap<ShotSlot, Pair<PixelFraction>>) -> Self {
        Self {
            cooldown: ShotCooldown(0),
            count: ShotCount(0),
            slots: fractions.map(ShotState::free_from_fraction),
            exhaust: std::array::repeat(ExhaustSlot::Free),
        }
    }
    pub const fn commit(&mut self, next: Self) {
        *self = next;
    }
    pub fn consume(&mut self, slot: ShotSlot) {
        if let ShotState::Flying { consumed, .. } = &mut self.slots[slot] {
            consumed.consume();
        }
    }
    fn door_meeting(&self, slot: ShotSlot, door_box: types::Hitbox) -> collision::DoorMeeting {
        collision::door_meeting(self.slots[slot].contact_shot(), door_box)
    }

    pub fn contact_door(
        &mut self,
        conditions: collision::ContactConditions,
        door: collision::DoorContact,
    ) -> Option<ShotSlot> {
        let door_box = conditions.allowed_box(door, self.count)?;
        let slot = ShotSlot::DESCENDING
            .into_iter()
            .rev()
            .find(|&slot| self.door_meeting(slot, door_box) == collision::DoorMeeting::Consumed)?;
        self.consume(slot);
        Some(slot)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Axis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub slot: ShotSlot,
    pub heading: FiringDirection,
    pub axis: Axis,
    pub centre: Pair<u16>,
    pub radius: Pair<Radius>,
    pub leading_boundary: u16,
    pub perpendicular_start: u16,
    pub cell_count: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ContactResponse {
    Blocks,
    Passes,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContactRefusal<R> {
    Launch {
        slot: ShotSlot,
        centre: Pair<u16>,
        reason: R,
    },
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
            Self::Launch { reason, .. }
            | Self::Cell { reason, .. }
            | Self::Point { reason, .. } => reason,
        }
    }
}

pub trait World: Clone {
    type Refusal;

    /// A bounded world can refuse a prepared beam before the first terrain query.
    fn check_launch(
        &self,
        _centre: Pair<u16>,
        _velocity: Pair<BeamSpeed>,
    ) -> Result<(), Self::Refusal> {
        Ok(())
    }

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
    fn commit(&mut self, next: Self) {
        *self = next;
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    FireSound {
        slot: ShotSlot,
        offer: EffectOffer,
    },
    Protection(collision::ProtectionFrames),
    PendingAimConsumed,
    ImpactSound {
        slot: ShotSlot,
        offer: EffectOffer,
    },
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

impl MissileCandidate {
    const fn reaches(self, left_of: i16) -> Option<ShotSlot> {
        if self.whole_x.cast_signed() < left_of {
            Some(self.slot)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncounterContact {
    Enduring { left_of: i16 },
    Inactive,
}

impl EncounterContact {
    #[must_use]
    pub fn slot(self, candidates: &[MissileCandidate]) -> Option<ShotSlot> {
        let &shot = candidates.first()?;
        match self {
            Self::Enduring { left_of } => shot.reaches(left_of),
            Self::Inactive => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroFightUpdate {
    pub events: Vec<Event>,
    pub candidates: Vec<MissileCandidate>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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
