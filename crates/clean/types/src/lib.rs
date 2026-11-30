#![cfg(not(doctest))]

use core::num::Wrapping;

use enum_map::{Enum, EnumMap};

pub use serde;

pub mod arrival;
#[macro_use]
pub mod bounded;
pub mod brightness;
pub mod ceres_blackout;
pub mod ceres_fight;
pub mod ceres_getaway;
pub mod ceres_progress;
pub mod ceres_shaft;
pub mod ceres_warning;
pub mod colour_effects;
pub mod departure;
pub mod discovery;
pub mod explosion;
pub mod file_select;
pub mod flashback;
pub mod flight;
pub mod haze;
pub mod intro;
pub mod intro_entry;
pub mod intro_rooms;
pub mod item_controls;
pub mod landing_load;
pub mod light;
pub mod options;
pub mod passage_fade;
pub mod playback;
pub mod power_on;
pub mod program;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameFrames(pub u16);
pub mod quake;
pub mod room_cell;
pub mod save_files;
pub mod shaft_entry;
pub mod sprite_budget;
pub mod supplies;
pub mod weapons;
pub mod zebes;

pub mod title {
    use serde::{Deserialize, Serialize};

    use crate::light::ScreenLight;

    const LONGEST_DEMO_WAIT: u16 = 32_767;
    const SLOWEST_LEAVE_PACE: u8 = 128;
    const REFERENCE_DEMO_WAIT: u16 = 900;
    const REFERENCE_LEAVE_PACE: u8 = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DemoWait(u16);

    impl DemoWait {
        pub const REFERENCE: Self = Self(REFERENCE_DEMO_WAIT);

        #[must_use]
        pub const fn new(frames: u16) -> Option<Self> {
            if frames >= 1 && frames <= LONGEST_DEMO_WAIT {
                Some(Self(frames))
            } else {
                None
            }
        }

        #[must_use]
        pub const fn get(self) -> u16 {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct LeavePace(u8);

    impl LeavePace {
        pub const REFERENCE: Self = Self(REFERENCE_LEAVE_PACE);

        #[must_use]
        pub const fn new(frames: u8) -> Option<Self> {
            if frames >= 1 && frames <= SLOWEST_LEAVE_PACE {
                Some(Self(frames))
            } else {
                None
            }
        }

        #[must_use]
        pub const fn get(self) -> u8 {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(try_from = "u16", into = "u16")]
    pub struct DemoCountdown(u16);

    impl DemoCountdown {
        pub const RAN_OUT: Self = Self(0);

        #[must_use]
        pub const fn new(frames: u16) -> Option<Self> {
            if frames <= LONGEST_DEMO_WAIT {
                Some(Self(frames))
            } else {
                None
            }
        }

        #[must_use]
        pub const fn whole(wait: DemoWait) -> Self {
            Self(wait.0)
        }

        #[must_use]
        pub const fn counted_down(self) -> Self {
            Self(self.0.saturating_sub(1))
        }

        #[must_use]
        pub const fn get(self) -> u16 {
            self.0
        }
    }

    impl TryFrom<u16> for DemoCountdown {
        type Error = &'static str;

        fn try_from(frames: u16) -> Result<Self, Self::Error> {
            Self::new(frames).ok_or("a demo countdown must be 0 to 32,767")
        }
    }

    impl From<DemoCountdown> for u16 {
        fn from(countdown: DemoCountdown) -> Self {
            countdown.get()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(try_from = "u8", into = "u8")]
    pub struct DimDelay(u8);

    impl DimDelay {
        #[must_use]
        pub const fn new(frames: u8) -> Option<Self> {
            if frames >= 1 && frames <= SLOWEST_LEAVE_PACE {
                Some(Self(frames))
            } else {
                None
            }
        }

        #[must_use]
        pub const fn whole(pace: LeavePace) -> Self {
            Self(pace.0)
        }

        #[must_use]
        pub const fn counted_down(self) -> Option<Self> {
            Self::new(self.0.saturating_sub(1))
        }

        #[must_use]
        pub const fn get(self) -> u8 {
            self.0
        }
    }

    impl TryFrom<u8> for DimDelay {
        type Error = &'static str;

        fn try_from(frames: u8) -> Result<Self, Self::Error> {
            Self::new(frames).ok_or("a dim delay must be 1 to 128")
        }
    }

    impl From<DimDelay> for u8 {
        fn from(delay: DimDelay) -> Self {
            delay.get()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TitleStage {
        Begun,
        Loading,
        SkipDimming,
        Preparing,
        Brightening,
        TitleScreen {
            countdown: DemoCountdown,
        },
        Leaving {
            countdown: DemoCountdown,
            next_dim: DimDelay,
        },
        OpeningPlays,
        DemoBegins,
        FileSelectBegins,
    }

    impl TitleStage {
        #[must_use]
        pub const fn countdown(self) -> Option<DemoCountdown> {
            match self {
                Self::TitleScreen { countdown } | Self::Leaving { countdown, .. } => {
                    Some(countdown)
                }
                Self::DemoBegins => Some(DemoCountdown::RAN_OUT),
                Self::Begun
                | Self::Loading
                | Self::SkipDimming
                | Self::Preparing
                | Self::Brightening
                | Self::OpeningPlays
                | Self::FileSelectBegins => None,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct TitleState {
        pub stage: TitleStage,
        pub screen: ScreenLight,
    }

    impl TitleState {
        #[must_use]
        pub const fn begun(screen: ScreenLight) -> Self {
            Self {
                stage: TitleStage::Begun,
                screen,
            }
        }
    }
}

mod random;
pub use random::{RandomNumber, RandomSequence};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FiringDirection {
    Left,
    Right,
    DownLeft,
    DownRight,
    UpLeft,
    UpRight,
    DownFacingLeft,
    DownFacingRight,
    UpFacingLeft,
    UpFacingRight,
}

pub type Fixed = Wrapping<u32>;

pub type Px = Wrapping<u16>;

#[must_use]
pub fn fixed(pixel: Px, sub: u16) -> Fixed {
    Wrapping(u32::from(pixel.0) << PIXEL_BITS | u32::from(sub))
}

#[must_use]
pub fn px(pixel: Px) -> Fixed {
    fixed(pixel, 0)
}

const PIXEL_BITS: u32 = 16;
const BYTE: u32 = 8;

pub trait Parts {
    fn words(self) -> (u16, u16);
    fn pixel(self) -> Px;
    fn sub(self) -> u16;
    fn to_8_8(self) -> Px;
    fn with_sub(self, sub: u16) -> Fixed;
    fn negative(self) -> bool;
    fn size(self) -> Fixed;
}

impl Parts for Fixed {
    fn words(self) -> (u16, u16) {
        let [a, b, c, d] = self.0.to_be_bytes();
        (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]))
    }
    fn pixel(self) -> Px {
        Wrapping(self.words().0)
    }
    fn sub(self) -> u16 {
        self.words().1
    }
    fn to_8_8(self) -> Px {
        let (pixel, sub) = self.words();
        Wrapping(pixel << BYTE | sub >> BYTE)
    }
    fn with_sub(self, sub: u16) -> Fixed {
        fixed(self.pixel(), sub)
    }
    fn negative(self) -> bool {
        self.0.cast_signed() < 0
    }
    fn size(self) -> Fixed {
        if self.negative() { -self } else { self }
    }
}

pub const ZERO: Fixed = Wrapping(0);

pub const PIXEL: Fixed = Wrapping(1 << PIXEL_BITS);

#[must_use]
pub const fn part_below(a: u16, b: u16) -> bool {
    a.wrapping_sub(b).cast_signed() < 0
}

#[must_use]
pub const fn below(a: u16, b: u16) -> bool {
    part_below(a, b)
}

mod play_time;
pub use play_time::{PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime};

mod whole_energy;
pub use whole_energy::WholeEnergy;

mod palette;
pub use palette::{Colour, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pair<T> {
    pub x: T,
    pub y: T,
}

impl<T: Copy> Pair<T> {
    #[must_use]
    pub const fn along(self, h: Heading) -> (T, T) {
        if h.vertical() {
            (self.y, self.x)
        } else {
            (self.x, self.y)
        }
    }

    #[must_use]
    pub const fn from_along(h: Heading, along: T, across: T) -> Self {
        let (x, y) = if h.vertical() {
            (across, along)
        } else {
            (along, across)
        };
        Self { x, y }
    }
}

pub type Position = Pair<Fixed>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VerticalFraction(pub u16);

impl VerticalFraction {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlacementY(pub u16);

pub type Radius = Pair<Px>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Heading {
    Down,
    Left,
    Right,
    Up,
}

impl Heading {
    #[must_use]
    pub const fn vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }
}

pub type Direction = Heading;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TravelDistance(pub Fixed);

impl TravelDistance {
    pub const ZERO: Self = Self(ZERO);
}

pub type DirectionalTravels = EnumMap<Direction, TravelDistance>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    #[must_use]
    pub const fn of(facing: Facing) -> Self {
        if matches!(facing, Facing::Left) {
            Self::Left
        } else {
            Self::Right
        }
    }

    #[must_use]
    pub const fn heading(self) -> Heading {
        match self {
            Self::Left => Heading::Left,
            Self::Right => Heading::Right,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Facing {
    Left,
    Right,
    Screen,
}

impl Facing {
    #[must_use]
    pub const fn back(self) -> Self {
        if matches!(self, Self::Left) {
            Self::Right
        } else {
            Self::Left
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Body {
    Upright,
    Crouched,
    Ball,
    SpringBall,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Action {
    AgainstWall,
    Crouching,
    Falling,
    Jumping,
    Landing(LandedFrom),
    Leaping,
    Moonwalking,
    Morphing,
    Recoiling,
    Rolling,
    Running,
    Spinning,
    StandingUp,
    Still,
    TakingOff,
    Turning(Turn),
    Unmorphing,
    WallJumping,
}

impl Action {
    #[must_use]
    pub const fn spins(self) -> bool {
        matches!(self, Self::Spinning | Self::WallJumping)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Aim {
    Forward,
    Up,
    UpForward,
    DownForward,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    Fall,
    Ground,
    Jump,
    MoonwalkJump,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LandedFrom {
    Jump,
    Spin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Gun {
    Drawn,
    Stowed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Legs {
    Striding,
    Together,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub body: Body,
    pub action: Action,
    pub facing: Facing,
    pub aim: Aim,
    pub gun: Gun,
    pub legs: Legs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Sprite {
    Plain,
    ScrewAttack,
    SpaceJump,
    OtherSuit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ClipEnd {
    End,
    EndUnlessJump,
}

#[derive(
    Clone, Copy, PartialEq, Eq, Debug, Default, Enum, serde::Serialize, serde::Deserialize,
)]
pub enum BoostStage {
    #[default]
    Stage0,
    Stage1,
    Stage2,
    Stage3,
    Boosting,
}

impl BoostStage {
    pub const ALL: [Self; 5] = [
        Self::Stage0,
        Self::Stage1,
        Self::Stage2,
        Self::Stage3,
        Self::Boosting,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Bounces {
    None,
    Once,
    Twice,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct VerticalSpeed(pub Fixed);

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FloorResponseKind {
    UprightTouchdown,
    BallSettles,
    SpringHop,
    Rebound(Bounces),
    ChangingBodyStops,
    TurningStops,
    GroundedBallStops,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct FloorResponse {
    pub kind: FloorResponseKind,
    pub speed: VerticalSpeed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SoundIdentity {
    SpinEnded,
    ScrewAttackEnded,
    SamusLandedOrWallJumped,
    SamusLandedHard,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SoundLibrary {
    Samus,
    Library3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct QueueAllowance(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct SoundRequest {
    pub identity: SoundIdentity,
    pub library: SoundLibrary,
    pub queue_allowance: QueueAllowance,
}

const LONGEST_PUSH: u8 = 45;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PushFrames(u8);

impl PushFrames {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= LONGEST_PUSH {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn less_one(self) -> Self {
        Self(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for PushFrames {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a push lasts at most 45 frames")
    }
}

impl From<PushFrames> for u8 {
    fn from(time: PushFrames) -> Self {
        time.frames()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Hit {
    pub side: Side,
    pub push: PushFrames,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Buttons(pub u16);

pub mod button {
    use super::Buttons;
    pub const RUN: Buttons = Buttons(1);
    pub const JUMP: Buttons = Buttons(2);
    pub const SHOOT: Buttons = Buttons(4);
    pub const LEFT: Buttons = Buttons(8);
    pub const RIGHT: Buttons = Buttons(16);
    pub const UP: Buttons = Buttons(32);
    pub const DOWN: Buttons = Buttons(64);
    pub const AIM_UP: Buttons = Buttons(128);
    pub const AIM_DOWN: Buttons = Buttons(256);
    pub const SIDES: Buttons = Buttons(LEFT.0 | RIGHT.0);
    pub const PAD: Buttons = Buttons(
        RUN.0 | JUMP.0 | SHOOT.0 | LEFT.0 | RIGHT.0 | UP.0 | DOWN.0 | AIM_UP.0 | AIM_DOWN.0,
    );
}

impl Buttons {
    #[must_use]
    pub const fn any(self, these: Self) -> bool {
        self.0 & these.0 != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum ControllerButton {
    A,
    B,
    X,
    Y,
    L,
    R,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
}

impl ControllerButton {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "X" => Some(Self::X),
            "Y" => Some(Self::Y),
            "L" => Some(Self::L),
            "R" => Some(Self::R),
            "Start" => Some(Self::Start),
            "Select" => Some(Self::Select),
            "Up" => Some(Self::Up),
            "Down" => Some(Self::Down),
            "Left" => Some(Self::Left),
            "Right" => Some(Self::Right),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    NoneFinished,
    OneFinished(Set<ControllerButton>),
    TwoFinished([Set<ControllerButton>; 2]),
}

pub type Cell = Pair<u16>;

const CELL_BITS: u32 = 4;

const IN_CELL: u16 = 15;

const LAST_CELL: u16 = 4_095;

const MOST_CELLS: u16 = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Cell", into = "Cell")]
pub struct GridCell {
    x: u16,
    y: u16,
}

impl GridCell {
    #[must_use]
    pub const fn new(x: u16, y: u16) -> Option<Self> {
        if x <= LAST_CELL && y <= LAST_CELL {
            Some(Self { x, y })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn holding(at: Pair<Px>) -> Self {
        Self {
            x: at.x.0 >> CELL_BITS,
            y: at.y.0 >> CELL_BITS,
        }
    }

    #[must_use]
    pub const fn x(self) -> u16 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> u16 {
        self.y
    }
}

impl TryFrom<Cell> for GridCell {
    type Error = &'static str;

    fn try_from(cell: Cell) -> Result<Self, Self::Error> {
        Self::new(cell.x, cell.y).ok_or("a cell's column and row are each 0 to 4,095")
    }
}

impl From<GridCell> for Cell {
    fn from(cell: GridCell) -> Self {
        Self {
            x: cell.x,
            y: cell.y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SpanWay {
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct SpanLength(u16);

impl SpanLength {
    pub const ONE: Self = Self(1);

    #[must_use]
    pub const fn new(cells: u16) -> Option<Self> {
        if cells >= 1 && cells <= MOST_CELLS {
            Some(Self(cells))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn across(near: Px, far: Px) -> Self {
        let cells = far.0.wrapping_sub(near.0 & !IN_CELL) >> CELL_BITS;
        Self(cells.wrapping_add(1))
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for SpanLength {
    type Error = &'static str;

    fn try_from(cells: u16) -> Result<Self, Self::Error> {
        Self::new(cells).ok_or("a span holds 1 to 4,096 cells")
    }
}

impl From<SpanLength> for u16 {
    fn from(length: SpanLength) -> Self {
        length.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Span {
    pub first: GridCell,
    pub way: SpanWay,
    pub length: SpanLength,
}

impl Span {
    #[must_use]
    pub const fn one(cell: GridCell) -> Self {
        Self {
            first: cell,
            way: SpanWay::Right,
            length: SpanLength::ONE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    Move(Heading),
    Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Touch {
    pub cell: Cell,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Block {
    Air,
    Solid,
    Answered,
    Slope(Slope),
    Stepped([[bool; 2]; 2]),
    StandsFor(Option<GridCell>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Parity {
    Even,
    Odd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SlopeFaces {
    Ceiling,
    Floor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SlopeFactor(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Slope {
    pub faces: SlopeFaces,
    pub depth: [Px; 16],
    pub factor: SlopeFactor,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hitbox {
    pub centre: Pair<Px>,
    pub radius: Radius,
}

pub trait World {
    type Reason;
    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Self::Reason>;
    fn lets_through(&self, cell: Cell, way: Way) -> Result<bool, Self::Reason>;
    fn solid_enemies(&self) -> &[Hitbox];
}

pub type Set<K> = EnumMap<K, bool>;

#[must_use]
pub fn set_of<K: Enum, const N: usize>(members: [K; N]) -> Set<K> {
    members.into_iter().map(|member| (member, true)).collect()
}

pub trait Members {
    fn intersects(&self, other: &Self) -> bool;
    fn count(&self) -> Wrapping<u16>;
}

impl<K: Enum> Members for Set<K> {
    fn intersects(&self, other: &Self) -> bool {
        self.values().zip(other.values()).any(|(&a, &b)| a && b)
    }

    fn count(&self) -> Wrapping<u16> {
        self.values()
            .filter(|&&is_in| is_in)
            .map(|_| Wrapping(1))
            .sum()
    }
}

#[must_use]
pub fn by_member<K, R, const N: usize>(mut rows: [R; N], member: fn(&R) -> K) -> EnumMap<K, R>
where
    K: Enum<Array<R> = [R; N]>,
{
    rows.sort_unstable_by_key(|row| member(row).into_usize());
    EnumMap::from_array(rows)
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Area {
    Brinstar,
    Ceres,
    Crateria,
    Maridia,
    Norfair,
    Tourian,
    WreckedShip,
}

impl Area {
    pub const ALL: &[Self] = &[
        Self::Brinstar,
        Self::Ceres,
        Self::Crateria,
        Self::Maridia,
        Self::Norfair,
        Self::Tourian,
        Self::WreckedShip,
    ];
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Item {
    Bombs,
    GrappleBeam,
    GravitySuit,
    HiJumpBoots,
    MorphBall,
    ScrewAttack,
    SpaceJump,
    SpeedBooster,
    SpringBall,
    VariaSuit,
    XRayScope,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Beam {
    Charge,
    Ice,
    Plasma,
    Spazer,
    Wave,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Event {
    AcidReceded,
    AnimalsFreed,
    DraygonStatueGrey,
    GlassTunnelBroken,
    KraidStatueGrey,
    LavaQuakeOutrun,
    MetroidRoom1Empty,
    MetroidRoom2Empty,
    MetroidRoom3Empty,
    MetroidRoom4Empty,
    MotherBrainTankBroken,
    PhantoonStatueGrey,
    PlanetAwake,
    RidleyStatueGrey,
    ShaktoolPath,
    TimeBombSet,
    TourianOpen,
    TourianRoomsUnset,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum BossKind {
    MainBoss,
    MiniBoss,
    Torizo,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct LocationId(pub u16);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorId(pub u16);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorwayId(pub u16);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct StationId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entrance(pub u16);

pub const LAST_PICTURE: u16 = 0x3FF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Picture(u16);

impl TryFrom<u16> for Picture {
    type Error = &'static str;

    fn try_from(index: u16) -> Result<Self, Self::Error> {
        Self::new(index).ok_or("picture index must be 000 to 3FF")
    }
}

impl From<Picture> for u16 {
    fn from(picture: Picture) -> Self {
        picture.index()
    }
}

impl Picture {
    #[must_use]
    pub const fn new(index: u16) -> Option<Self> {
        if index <= LAST_PICTURE {
            Some(Self(index))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn index(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Flip {
    #[default]
    None,
    Across,
    Down,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub picture: Picture,
    pub flip: Flip,
}

impl Look {
    #[must_use]
    pub const fn unflipped(picture: Picture) -> Self {
        Self {
            picture,
            flip: Flip::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScreenKind {
    Closed,
    Open,
    Short,
}

pub type Screen = Pair<u16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Top,
    Centre,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum HitBy {
    Beam,
    Bomb,
    Grapple,
    Missile,
    PowerBomb,
    SuperMissile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Motion {
    Dashing,
    Shinesparking,
    ScrewAttacking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Family {
    Bomb,
    Crumble,
    PowerBomb,
    Shot,
    Speed,
    SuperMissile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum MetAs {
    Bomb,
    Crumble,
    Shot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Script {
    Broken,
    Revealed,
    Touched,
}

pub mod audio;
pub mod pitch;
