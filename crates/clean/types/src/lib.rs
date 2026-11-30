#![cfg(not(doctest))]
//! The domain types the clean models share: quantities, poses and the world, in player terms.

use core::num::Wrapping;

use enum_map::{Enum, EnumMap};

/// The serde the shared types save and load with, for the models whose saved content holds them.
pub use serde;

pub mod arrival;
pub mod brightness;
pub mod ceres_blackout;
pub mod ceres_fight;
pub mod ceres_getaway;
pub mod ceres_progress;
pub mod ceres_shaft;
pub mod ceres_warning;
pub mod colour_effects;
pub mod cut;
pub mod departure;
pub mod discovery;
pub mod explosion;
pub mod file_select;
pub mod flashback;
pub mod flight;
pub mod haze;
pub mod hud;
pub mod intro;
pub mod intro_entry;
pub mod intro_rooms;
pub mod item_controls;
pub mod landing_load;
pub mod options;
pub mod passage_fade;
pub mod playback;
pub mod power_on;

/// The game clock's wrapping count of finished gameplay frames, read at the start of a frame.
/// It does not reset on room transitions and does not count lag frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameFrames(pub u16);
pub mod quake;
pub mod room_cell;
pub mod save_files;
pub mod shaft_entry;
pub mod sprite;
pub mod sprite_budget;
pub mod wait;
pub mod weapons;
pub mod zebes;

pub use cut::{Cut, FinishedFrames, NextCut};
pub use wait::Frames;

/// The title sequence's State: its stage and the screen, from the power-on's hand-over until
/// file select begins. The game carries it from one frame end to the next and may save and
/// restore it.
pub mod title {
    use serde::{Deserialize, Serialize};

    use crate::power_on::ScreenLight;

    /// Spec: `TitleWaits`. The longest demo wait, 32,767 finished frames.
    const LONGEST_DEMO_WAIT: u16 = 32_767;
    /// Spec: `TitleLeaves`. The slowest leaving pace, 128 finished frames per level.
    const SLOWEST_LEAVE_PACE: u8 = 128;
    /// Spec: `TitleWaits`. The reference demo wait, 900 finished frames.
    const REFERENCE_DEMO_WAIT: u16 = 900;
    /// Spec: `TitleLeaves`. The reference leaving pace, 2 finished frames per level.
    const REFERENCE_LEAVE_PACE: u8 = 2;

    /// Spec: `TitleWaits`. How many finished frames the title screen shows before the demos
    /// begin: 1 to 32,767.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DemoWait(u16);

    impl DemoWait {
        /// The reference game's wait, 900 frames.
        pub const REFERENCE: Self = Self(REFERENCE_DEMO_WAIT);

        /// The wait of this many frames, if it is one (1 to 32,767).
        #[must_use]
        pub const fn new(frames: u16) -> Option<Self> {
            if frames >= 1 && frames <= LONGEST_DEMO_WAIT {
                Some(Self(frames))
            } else {
                None
            }
        }

        /// Its frames.
        #[must_use]
        pub const fn get(self) -> u16 {
            self.0
        }
    }

    /// Spec: `TitleLeaves`. How many finished frames each level of the leaving dim lasts: 1 to
    /// 128.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct LeavePace(u8);

    impl LeavePace {
        /// The reference game's pace, 2 frames per level.
        pub const REFERENCE: Self = Self(REFERENCE_LEAVE_PACE);

        /// The pace of this many frames per level, if it is one (1 to 128).
        #[must_use]
        pub const fn new(frames: u8) -> Option<Self> {
            if frames >= 1 && frames <= SLOWEST_LEAVE_PACE {
                Some(Self(frames))
            } else {
                None
            }
        }

        /// Its frames per level.
        #[must_use]
        pub const fn get(self) -> u8 {
            self.0
        }
    }

    /// Spec: `TitleWaits`. Finished frames left before the demos begin: 0 to 32,767.
    ///
    /// It is 1 to the demo wait while the title screen shows, and stays where it was, 0 to the
    /// demo wait less one, while the title screen is left.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(try_from = "u16", into = "u16")]
    pub struct DemoCountdown(u16);

    impl DemoCountdown {
        /// The countdown run out: the demos begin.
        pub const RAN_OUT: Self = Self(0);

        /// The countdown of this many frames, if it is one (0 to 32,767).
        #[must_use]
        pub const fn new(frames: u16) -> Option<Self> {
            if frames <= LONGEST_DEMO_WAIT {
                Some(Self(frames))
            } else {
                None
            }
        }

        /// The whole wait: the countdown as the title screen reaches full.
        #[must_use]
        pub const fn whole(wait: DemoWait) -> Self {
            Self(wait.0)
        }

        /// One finished frame off the countdown. A countdown already run out stays so.
        #[must_use]
        pub const fn counted_down(self) -> Self {
            Self(self.0.saturating_sub(1))
        }

        /// Its frames.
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

    /// Spec: `TitleLeaves`. Finished frames until the leaving title screen next dims: 1 to 128.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(try_from = "u8", into = "u8")]
    pub struct DimDelay(u8);

    impl DimDelay {
        /// The delay of this many frames, if it is one (1 to 128).
        #[must_use]
        pub const fn new(frames: u8) -> Option<Self> {
            if frames >= 1 && frames <= SLOWEST_LEAVE_PACE {
                Some(Self(frames))
            } else {
                None
            }
        }

        /// A whole level's delay: the leaving pace.
        #[must_use]
        pub const fn whole(pace: LeavePace) -> Self {
            Self(pace.0)
        }

        /// One finished frame off the delay: the frames still to wait, or none when the screen
        /// dims now.
        #[must_use]
        pub const fn counted_down(self) -> Option<Self> {
            Self::new(self.0.saturating_sub(1))
        }

        /// Its frames.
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

    /// Where the title sequence stands. The last three are its ways out, which belong to the
    /// piece that follows.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TitleStage {
        /// The game settled; the title's first frame not yet finished.
        Begun,
        /// Black while the title's pictures load.
        Loading,
        /// The skipped opening fading out.
        SkipDimming,
        /// Black while the title screen is prepared and its tune loads.
        Preparing,
        /// The title screen fading in.
        Brightening,
        /// The title screen at full, counting down to the demos.
        TitleScreen {
            /// Frames left before the demos.
            countdown: DemoCountdown,
        },
        /// The title screen slowly dimming on the way to file select.
        Leaving {
            /// The countdown as the title screen was left, kept as it was.
            countdown: DemoCountdown,
            /// Frames until the next dim.
            next_dim: DimDelay,
        },
        /// Way out: nothing was pressed and the opening plays on.
        OpeningPlays,
        /// Way out: the countdown ran out and the demos begin.
        DemoBegins,
        /// Way out: the title screen reached dark and file select begins.
        FileSelectBegins,
    }

    impl TitleStage {
        /// The countdown to the demos, where the title screen has one: while it shows, while
        /// it is left, and run out as the demos begin.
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

    /// The title sequence's complete State. A caller may set any stage and screen the spec
    /// allows, read them back, carry them forward and restore them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct TitleState {
        /// Where the sequence stands, with its countdown and dim delay.
        pub stage: TitleStage,
        /// The screen at the last frame end.
        pub screen: ScreenLight,
    }

    impl TitleState {
        /// Spec: `TitleBegins`. The State as the game settles: begun, with the power-on's
        /// screen as it hands over.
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

/// Spec: `TransitionFiringAim`. Named cannon directions from pose content, independent of
/// motion's `Heading`. Vertical shots retain the body's facing; no supplied choice is rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FiringDirection {
    /// Horizontal shot left.
    Left,
    /// Horizontal shot right.
    Right,
    /// Diagonal shot down and left.
    DownLeft,
    /// Diagonal shot down and right.
    DownRight,
    /// Diagonal shot up and left.
    UpLeft,
    /// Diagonal shot up and right.
    UpRight,
    /// Straight down on the left-facing body.
    DownFacingLeft,
    /// Straight down on the right-facing body.
    DownFacingRight,
    /// Straight up on the left-facing body.
    UpFacingLeft,
    /// Straight up on the right-facing body.
    UpFacingRight,
}

/// A `P.S` quantity: the pixel part in the high 16 bits, the subpixel part in the low 16.
///
/// A signed one is held in two's complement: `-4.E000` is `FFFB.2000`. A sum carries the
/// subpixel into the pixel part, mod 2^16 on the pixel part, so `+`, `-` and negation are
/// `Wrapping`'s.
///
/// Its comparisons (`<`, `<=`, `min`, `max`) are unsigned: they read the 32 bits as they stand,
/// so a signed quantity below zero compares as a large one. Compare a signed quantity by its
/// `Parts::size` and `Parts::negative`.
pub type Fixed = Wrapping<u32>;

/// A pixel part, or a whole number of pixels.
///
/// A pixel of a position along one axis, a distance, a body's half-size. Its arithmetic wraps
/// mod 2^16, as the pixel part of a position does. Its comparisons are unsigned, as
/// `Fixed`'s are; read a signed difference by its `.0`'s `cast_signed`.
pub type Px = Wrapping<u16>;

/// The specs' `P.S` notation: a quantity from its pixel part and its subpixel part.
#[must_use]
pub fn fixed(pixel: Px, sub: u16) -> Fixed {
    Wrapping(u32::from(pixel.0) << PIXEL_BITS | u32::from(sub))
}

/// A whole number of pixels, as a `P.S` quantity.
#[must_use]
pub fn px(pixel: Px) -> Fixed {
    fixed(pixel, 0)
}

/// The pixel part is a quantity's high 16 bits.
const PIXEL_BITS: u32 = 16;
/// `Jumping`, `SlopesSlowTheWalk`: an 8.8 reading takes a byte from each part.
const BYTE: u32 = 8;

/// The parts of a `P.S` quantity, and its sign read signed.
pub trait Parts {
    /// The pixel part and the subpixel part.
    fn words(self) -> (u16, u16);
    /// The pixel part.
    fn pixel(self) -> Px;
    /// The subpixel part.
    fn sub(self) -> u16;
    /// The value read as 8.8: the pixel part's low byte and the subpixel part's high byte
    /// (`Jumping`'s space jump window, `SlopesSlowTheWalk`'s cut).
    fn to_8_8(self) -> Px;
    /// The same pixel part with another subpixel part.
    fn with_sub(self, sub: u16) -> Fixed;
    /// Read signed: whether this points upward or leftward (below zero).
    fn negative(self) -> bool;
    /// Read signed, its size.
    fn size(self) -> Fixed;
}

impl Parts for Fixed {
    /// `WordwiseTopSpeed`, `Dash`: the two 16-bit parts, which their tests read apart.
    fn words(self) -> (u16, u16) {
        let [a, b, c, d] = self.0.to_be_bytes();
        (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]))
    }
    /// The pixel part, which `BlocksStopFlush` reads of a position.
    fn pixel(self) -> Px {
        Wrapping(self.words().0)
    }
    /// The subpixel part, which `BlocksStopFlush` writes FFFF or 0.
    fn sub(self) -> u16 {
        self.words().1
    }
    /// `Jumping`, `SlopesSlowTheWalk`: the 8.8 reading.
    fn to_8_8(self) -> Px {
        let (pixel, sub) = self.words();
        Wrapping(pixel << BYTE | sub >> BYTE)
    }
    /// `BlocksStopFlush`: a stop's subpixel written into a position.
    fn with_sub(self, sub: u16) -> Fixed {
        fixed(self.pixel(), sub)
    }
    /// A signed speed or move pointing upward or leftward.
    fn negative(self) -> bool {
        self.0.cast_signed() < 0
    }
    /// `WordwiseTopSpeed`: the test is on the speed's size.
    fn size(self) -> Fixed {
        if self.negative() { -self } else { self }
    }
}

/// No speed, no distance: `0.0000`.
pub const ZERO: Fixed = Wrapping(0);

/// One whole pixel: `1.0000`.
pub const PIXEL: Fixed = Wrapping(1 << PIXEL_BITS);

/// `WordwiseTopSpeed`, `Dash`: the spec's `below(a, b)` on two 16-bit parts of `P.S` quantities.
///
/// It compares two pixel parts, or two subpixel parts: bit 15 of `(a − b) mod 2^16` is set. It
/// is not an unsigned `a < b`: 1000 is not below C000, and C000 is below 4000 and below 0.
#[must_use]
pub const fn part_below(a: u16, b: u16) -> bool {
    a.wrapping_sub(b).cast_signed() < 0
}

/// `part_below` by the spec's own name, kept for the domains that call it so.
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

/// A value for each axis: x rightward, y downward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pair<T> {
    /// Rightward.
    pub x: T,
    /// Downward.
    pub y: T,
}

impl<T: Copy> Pair<T> {
    /// `BlocksStopFlush`: a move tests one axis at a time: the part along a move heading `h`,
    /// and the part across it.
    #[must_use]
    pub const fn along(self, h: Heading) -> (T, T) {
        if h.vertical() {
            (self.y, self.x)
        } else {
            (self.x, self.y)
        }
    }

    /// `BlocksStopFlush`: the pair whose part along a move heading `h` is `along`, and whose part
    /// across it is `across`: `along`'s inverse.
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

/// Her position: the centre of her body.
pub type Position = Pair<Fixed>;

/// Spec: `RememberedHeightFraction`. Retained height difference in subpixels, 65536 per pixel.
/// Every u16 value is valid, including a restored receipt unrelated to current positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VerticalFraction(pub u16);

impl VerticalFraction {
    /// Spec: `RememberedHeightFraction`. The receipt at fresh Samus initialization.
    pub const ZERO: Self = Self(0);
}

/// Spec: Remembering. The pixel y supplied by a placement; it carries no fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlacementY(pub u16);

/// A body's half-width and half-height, in pixels.
pub type Radius = Pair<Px>;

/// A direction: the way a move goes (`TouchedCells`), or the way a speed points. Listed
/// alphabetically, as the spec lists them; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Heading {
    /// Downward.
    Down,
    /// Leftward.
    Left,
    /// Rightward.
    Right,
    /// Upward.
    Up,
}

impl Heading {
    /// `BlocksStopFlush`: whether a move heading this way is vertical.
    #[must_use]
    pub const fn vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }
}

/// Spec: `TravelledDistances`. Named directions use the movement headings; their order means nothing.
pub type Direction = Heading;

/// Spec: `TravelledDistances`. Signed accepted travel in wrapping P.S, not a length or a position.
///
/// Every wrapping value is permitted, including restored values unrelated to the current pose.
/// Its default is zero, the value at the start of a fresh movement interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TravelDistance(pub Fixed);

impl TravelDistance {
    /// Spec: `TravelledDistances`. No accepted travel, including a completely blocked move.
    pub const ZERO: Self = Self(ZERO);
}

/// Spec: `TravelledDistances`. The complete set of latest signed travels, indexed by named direction.
pub type DirectionalTravels = EnumMap<Direction, TravelDistance>;

/// One of her two sides along x: the way she faces, or the way her horizontal speed points. Listed
/// alphabetically; the order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// Leftward.
    Left,
    /// Rightward.
    Right,
}

impl Side {
    /// The side she faces; facing the screen counts as `Right`.
    #[must_use]
    pub const fn of(facing: Facing) -> Self {
        if matches!(facing, Facing::Left) {
            Self::Left
        } else {
            Self::Right
        }
    }

    /// `BlocksStopFlush`: the way a horizontal move to this side goes.
    #[must_use]
    pub const fn heading(self) -> Heading {
        match self {
            Self::Left => Heading::Left,
            Self::Right => Heading::Right,
        }
    }
}

/// Which way she faces: a part of her pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Facing {
    /// Facing left.
    Left,
    /// Facing right.
    Right,
    /// Facing the player; counts as `Right` wherever a side is needed.
    Screen,
}

/// Forward is the side she faces (`Side::of`), back the other side.
impl Facing {
    /// `PadChart`, `TurningRound`: the other side, back, as she faces.
    #[must_use]
    pub const fn back(self) -> Self {
        if matches!(self, Self::Left) {
            Self::Right
        } else {
            Self::Left
        }
    }
}

/// Her body: a part of her pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Body {
    /// Standing height.
    Upright,
    /// Crouched.
    Crouched,
    /// The morph ball.
    Ball,
    /// The spring ball.
    SpringBall,
}

/// What she is doing: a part of her pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// Pressed to the wall she ran into.
    AgainstWall,
    /// Crouching down.
    Crouching,
    /// Falling.
    Falling,
    /// A straight jump, or the spring ball's hop.
    Jumping,
    /// The moment she touches down, before she stands still, with what she landed from.
    Landing(LandedFrom),
    /// The backward leap: a long jump backward she makes of a hit's push (samus-movement §12).
    Leaping,
    /// Moonwalking.
    Moonwalking,
    /// Curling into the ball.
    Morphing,
    /// Thrown back by a hit's push (samus-movement §12).
    Recoiling,
    /// Rolling as a ball.
    Rolling,
    /// Running.
    Running,
    /// A spin jump.
    Spinning,
    /// Standing up from a crouch.
    StandingUp,
    /// At rest.
    Still,
    /// The first poses of a straight jump.
    TakingOff,
    /// Turning round, on the ground or in the air, with the turn she is in.
    Turning(Turn),
    /// Uncurling from the ball.
    Unmorphing,
    /// A wall jump.
    WallJumping,
}

impl Action {
    /// Whether this is a spin: a spin jump (`Spinning`), or a wall jump (`WallJumping`), a spin
    /// of its own.
    #[must_use]
    pub const fn spins(self) -> bool {
        matches!(self, Self::Spinning | Self::WallJumping)
    }
}

/// Her aim, the arm's direction: a part of her pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Aim {
    /// Unaimed.
    Forward,
    /// Up.
    Up,
    /// Up and forward.
    UpForward,
    /// Down and forward.
    DownForward,
    /// Down.
    Down,
}

/// The turn she is in, for `Turning` only. Its order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    /// In a fall.
    Fall,
    /// On the ground, upright or crouched.
    Ground,
    /// In a take-off or a straight jump.
    Jump,
    /// The moonwalk's jump, still on the ground.
    MoonwalkJump,
}

/// What she landed from, for `Landing` only. Its order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LandedFrom {
    /// A straight jump or a fall, upright.
    Jump,
    /// A spin or a wall jump.
    Spin,
}

/// Her gun: a part of her pose. Its order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Gun {
    /// Held out in front, a sprite of its own.
    Drawn,
    /// Not shown.
    Stowed,
}

/// Her legs: a part of her pose. Their order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Legs {
    /// Drawn moving forward.
    Striding,
    /// Together.
    Together,
}

/// Her pose as the player sees it, every part samus-movement lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    /// Her body: while it changes shape, the body she changes into.
    pub body: Body,
    /// What she is doing, with the turn she is in or what she landed from.
    pub action: Action,
    /// Which way she faces.
    pub facing: Facing,
    /// The arm's direction.
    pub aim: Aim,
    /// Her gun.
    pub gun: Gun,
    /// Her legs.
    pub legs: Legs,
}

/// The sprite her pose is drawn in, as samus-movement's `HowSheIsDrawn` chooses it: in
/// samus-appearance each pose has a clip for each sprite. Its order means nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Sprite {
    /// Her plain sprite.
    Plain,
    /// The screw attack's.
    ScrewAttack,
    /// The space jump's.
    SpaceJump,
    /// The other suit's.
    OtherSuit,
}

/// The end her clip reaches this frame (samus-appearance `ClipEnds`), which samus-movement's
/// `AnimationEnds` reads; no end is `None` where it is held as an `Option`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ClipEnd {
    /// The clip ends: samus-movement hands over her next pose.
    End,
    /// The clip ends unless the pad asks for a jump, which then takes its place.
    EndUnlessJump,
}

/// Her run's speed booster stage (samus-appearance `BoostStages`): 0 to 4, where 4 is boosting. The
/// shinespark, the echoes, her glow, the blocks a boost breaks and the enemies she touches read it.
#[derive(
    Clone, Copy, PartialEq, Eq, Debug, Default, Enum, serde::Serialize, serde::Deserialize,
)]
pub enum BoostStage {
    /// Stage 0: where every dash begins.
    #[default]
    Stage0,
    /// Stage 1.
    Stage1,
    /// Stage 2.
    Stage2,
    /// Stage 3.
    Stage3,
    /// Stage 4: boosting.
    Boosting,
}

impl BoostStage {
    /// Every stage, numbered 0 to 4 by its place here.
    pub const ALL: [Self; 5] = [
        Self::Stage0,
        Self::Stage1,
        Self::Stage2,
        Self::Stage3,
        Self::Boosting,
    ];
}

/// Spec: `Landing`. Ball bounces since it last rested, exactly 0 through 2.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Bounces {
    /// No bounce since rest.
    None,
    /// One bounce; the next contact rebounds at any speed.
    Once,
    /// Two bounces; the next contact settles.
    Twice,
}

/// Spec: `AcceptedFloorResponse`. Signed downward-positive speed immediately before the
/// response, in 1/65536 pixel per frame. Not move distance or final vertical speed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct VerticalSpeed(pub Fixed);

/// Spec: `AcceptedFloorResponse`. What the floor actually did, not the selected pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FloorResponseKind {
    /// Upright landing accepted by pose fitting.
    UprightTouchdown,
    /// Airborne ball comes to rest.
    BallSettles,
    /// Spring ball hops again.
    SpringHop,
    /// Ball rebounds, with the updated bounce count.
    Rebound(Bounces),
    /// Body-changing move ends its vertical motion within the move.
    ChangingBodyStops,
    /// Turn stops flush but retains vertical speed.
    TurningStops,
    /// Grounded ball stops flush but retains vertical speed.
    GroundedBallStops,
}

/// Spec: `AcceptedFloorResponse`. Fresh actual response and its pre-response pulled speed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct FloorResponse {
    /// Response accepted this frame.
    pub kind: FloorResponseKind,
    /// Speed after pull, before response (retained speed for turns and grounded balls).
    pub speed: VerticalSpeed,
}

/// Spec: `TouchdownRequests`. Named sound identity, independent of library and allowance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SoundIdentity {
    /// Plain spin or any wall jump ends.
    SpinEnded,
    /// Prior screw-attack spinning figure ends.
    ScrewAttackEnded,
    /// Fractional soft landing or a wall kick.
    SamusLandedOrWallJumped,
    /// Landing with whole downward speed at least five.
    SamusLandedHard,
}

/// Spec: `TouchdownRequests`. Sound transport library, not a sound identity.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SoundLibrary {
    /// Samus sounds, library 1.
    Samus,
    /// Landing and wall-jump sounds, library 3.
    Library3,
}

/// Spec: `TouchdownRequests`. Number of queued requests transport may admit for this
/// opportunity. Distinct from library or playback duration; transport decides admission.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct QueueAllowance(pub u16);

/// Spec: `TouchdownRequests`. One opportunity, not a claim of playback. Keep ordered lists,
/// never a set: subsequent appearance requests may repeat an identity with another allowance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct SoundRequest {
    /// Named cue.
    pub identity: SoundIdentity,
    /// Transport library.
    pub library: SoundLibrary,
    /// Transport's queue admission allowance.
    pub queue_allowance: QueueAllowance,
}

/// The longest push a hit gives, in frames (samus-movement §12): a push up to it rises to its
/// end; a longer one is out of scope.
const LONGEST_PUSH: u8 = 45;

/// Spec: samus-movement `PushTime`. A push's time, in frames, 0 to 45: the time a hit's push lasts
/// (1 to 45, the hitter's to give), or the push time she has left (0 to 45).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PushFrames(u8);

impl PushFrames {
    /// No push time.
    pub const NONE: Self = Self(0);

    /// A push of `frames` frames, if it is within the longest push (45 frames).
    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= LONGEST_PUSH {
            Some(Self(frames))
        } else {
            None
        }
    }

    /// Its frames.
    #[must_use]
    pub const fn frames(self) -> u8 {
        self.0
    }

    /// Spec: samus-movement `PushTime`. One frame less, to no lower than 0.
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

/// The frame's hit on Samus: the side it pushes her to and how long its push lasts.
///
/// The hitter judges it (samus-movement §12, `PushTime`): in Ceres, Ridley's tail
/// (boss-ceres-ridley `TailHits`) and the escape's steam (`PuffTouches`); samus-health reads the
/// same hit as its `Impact` input, with the worth its hitter states, for damage and protection.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Hit {
    /// The way it pushes her.
    pub side: Side,
    /// How long its push lasts.
    pub push: PushFrames,
}

/// The pad: a set of its buttons, the ones held or the ones just pressed, each a bit of
/// `button`'s.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Buttons(pub u16);

/// The pad's buttons, each a set of one; sets join by their bits, `Buttons(a.0 | b.0)`.
pub mod button {
    use super::Buttons;
    /// Run.
    pub const RUN: Buttons = Buttons(1);
    /// Jump.
    pub const JUMP: Buttons = Buttons(2);
    /// Shoot.
    pub const SHOOT: Buttons = Buttons(4);
    /// Left.
    pub const LEFT: Buttons = Buttons(8);
    /// Right.
    pub const RIGHT: Buttons = Buttons(16);
    /// Up.
    pub const UP: Buttons = Buttons(32);
    /// Down.
    pub const DOWN: Buttons = Buttons(64);
    /// Aim up.
    pub const AIM_UP: Buttons = Buttons(128);
    /// Aim down.
    pub const AIM_DOWN: Buttons = Buttons(256);
    /// Left or right.
    pub const SIDES: Buttons = Buttons(LEFT.0 | RIGHT.0);
    /// Every button of the pad, each of the above.
    pub const PAD: Buttons = Buttons(
        RUN.0 | JUMP.0 | SHOOT.0 | LEFT.0 | RIGHT.0 | UP.0 | DOWN.0 | AIM_UP.0 | AIM_DOWN.0,
    );
}

impl Buttons {
    /// `PadChart`: whether any of `these` is in the set, held or just pressed.
    #[must_use]
    pub const fn any(self, these: Self) -> bool {
        self.0 & these.0 != 0
    }
}

/// A button of the controller itself, as the screens read it; [`Buttons`] are the game's
/// actions. The buttons just pressed as a frame of work began are a [`Set`] of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum ControllerButton {
    /// A.
    A,
    /// B.
    B,
    /// X.
    X,
    /// Y.
    Y,
    /// The left shoulder.
    L,
    /// The right shoulder.
    R,
    /// Start.
    Start,
    /// Select.
    Select,
    /// Up on the pad.
    Up,
    /// Down on the pad.
    Down,
    /// Left on the pad.
    Left,
    /// Right on the pad.
    Right,
}

impl ControllerButton {
    /// The button of this name, as the vector files write it (`"A"`, `"L"`, `"Start"`,
    /// `"Up"`), if it names one.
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

/// How a frame end comes in for the screens: how many frames of work finished since the last
/// frame end, each with the buttons just pressed as it began, oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    /// No frame of work finished: the work runs on through the frame end.
    NoneFinished,
    /// One frame of work finished.
    OneFinished(Set<ControllerButton>),
    /// Two frames of work finished, the first before the second.
    TwoFinished([Set<ControllerButton>; 2]),
}

impl FrameEnd {
    /// The passes that finished, oldest first, each with its buttons just pressed: none, one or
    /// two.
    #[must_use]
    pub const fn passes(&self) -> &[Set<ControllerButton>] {
        match self {
            Self::NoneFinished => &[],
            Self::OneFinished(pressed) => core::slice::from_ref(pressed),
            Self::TwoFinished(pressed) => pressed,
        }
    }
}

/// A 16 px cell of the room: x its column, y its row.
pub type Cell = Pair<u16>;

/// `HerMotionAsksSpans`: a cell is 16 px, so a pixel's cell is `p >> CELL_BITS`.
const CELL_BITS: u32 = 4;

/// `HerMotionAsksSpans`: a pixel's place within its cell, `p & IN_CELL`.
const IN_CELL: u16 = 15;

/// `HerMotionAsksSpans`: the last cell along a side of the room's grid: a pixel position's cell is its pixel divided
/// by 16, and a position is 0 to 65,535 px, so a cell is 0 to 4,095.
const LAST_CELL: u16 = 4_095;

/// `HerMotionAsksSpans`: the most cells a span holds: every cell along a side of the grid, 4,096.
const MOST_CELLS: u16 = 4_096;

/// Spec: `HerMotionAsksSpans`. A cell of the room's grid as her motion asks about it: its
/// column `x` and its row `y`, each 0 to 4,095.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Cell", into = "Cell")]
pub struct GridCell {
    /// Its column.
    x: u16,
    /// Its row.
    y: u16,
}

impl GridCell {
    /// The cell at column `x` and row `y`, if each is 0 to 4,095.
    #[must_use]
    pub const fn new(x: u16, y: u16) -> Option<Self> {
        if x <= LAST_CELL && y <= LAST_CELL {
            Some(Self { x, y })
        } else {
            None
        }
    }

    /// Spec: `HerMotionAsksSpans`. The cell holding the pixel `at`: each part divided by 16.
    #[must_use]
    pub const fn holding(at: Pair<Px>) -> Self {
        Self {
            x: at.x.0 >> CELL_BITS,
            y: at.y.0 >> CELL_BITS,
        }
    }

    /// Its column, 0 to 4,095.
    #[must_use]
    pub const fn x(self) -> u16 {
        self.x
    }

    /// Its row, 0 to 4,095.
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

/// Spec: `HerMotionAsksSpans`. The way a span steps from its first cell. Listed alphabetically;
/// the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SpanWay {
    /// Down a column.
    Down,
    /// Leftward along a row.
    Left,
    /// Rightward along a row.
    Right,
}

/// Spec: `HerMotionAsksSpans`. How many cells a span holds: 1 to 4,096.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct SpanLength(u16);

impl SpanLength {
    /// One cell: the span of a stand-in she follows, of a cell she is inside, and of a floor or
    /// ceiling check after a horizontal move.
    pub const ONE: Self = Self(1);

    /// A span of `cells` cells, if it is 1 to 4,096.
    #[must_use]
    pub const fn new(cells: u16) -> Option<Self> {
        if cells >= 1 && cells <= MOST_CELLS {
            Some(Self(cells))
        } else {
            None
        }
    }

    /// Spec: `HerMotionAsksSpans`. The span across her body from its near edge's pixel `near` to
    /// its far edge's `far` (top to bottom, or left to right): `((far − 16 × (near div 16)) mod
    /// 65,536) div 16 + 1` cells, so a body crossing the room's top or left edge spans the cells
    /// the count reaches across it.
    #[must_use]
    pub const fn across(near: Px, far: Px) -> Self {
        let cells = far.0.wrapping_sub(near.0 & !IN_CELL) >> CELL_BITS;
        Self(cells.wrapping_add(1))
    }

    /// How many cells, 1 to 4,096.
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

/// Spec: `HerMotionAsksSpans`. A span of her body her motion asks the room about.
///
/// Its first cell, the way it steps and how many cells it holds. The room answers its cells in
/// its order, from the first (`World::span`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Span {
    /// Its first cell.
    pub first: GridCell,
    /// The way it steps from there.
    pub way: SpanWay,
    /// How many cells it holds.
    pub length: SpanLength,
}

impl Span {
    /// Spec: `HerMotionAsksSpans`. The span of the one cell `cell`, way `Right`.
    #[must_use]
    pub const fn one(cell: GridCell) -> Self {
        Self {
            first: cell,
            way: SpanWay::Right,
            length: SpanLength::ONE,
        }
    }
}

/// `TouchedCells`: the way a cell is reached: a move's direction, or a look (the near-wall test,
/// pose fit's block looks, the shrink's look), which doesn't move her.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    /// A move, heading this way.
    Move(Heading),
    /// A look.
    Look,
}

/// `TouchedCells`: a cell a move or a look reached, and the way it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Touch {
    /// The cell, as the cell it stands for where it stands for another.
    pub cell: Cell,
    /// The way it was reached.
    pub way: Way,
}

/// What her motion meets at one cell of a span (`HerMotionAsksSpans`, world-blocks' §1.4).
/// `OtherBlockKinds`: the world answers each kind of cell as one of these; what the kind then
/// does is its own domain's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Block {
    /// Air to her motion: air, a door to a room, air with spikes, air her shots or bombs act on,
    /// reacting air.
    Air,
    /// Solid to her motion: a solid block, a door that leads nowhere, spikes, a block her shots
    /// break or her grapple holds.
    Solid,
    /// Solid or air, as its reaction answers each touch (`World::lets_through`): a block her
    /// bombs break, a reacting block.
    Answered,
    /// A sloped surface, with its shape.
    Slope(Slope),
    /// A stepped block: its 8 px quarters, upper row then lower, each left then right, `true`
    /// where solid.
    Stepped([[bool; 2]; 2]),
    /// A stand-in: a cell that stands for the cell it names; one that names nothing is air. A
    /// chain of them ends at a cell of another kind or one naming nothing: a world whose chain
    /// loops is the caller's to refuse.
    StandsFor(Option<GridCell>),
}

/// `BlocksStopFlush`: the game's frame count's parity, alternating every frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Parity {
    /// An even frame.
    Even,
    /// An odd frame.
    Odd,
}

/// Which way a sloped surface's solid part lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SlopeFaces {
    /// A sloped ceiling: solid above its surface.
    Ceiling,
    /// A sloped floor: solid below its surface.
    Floor,
}

/// Spec: `SlopesSlowTheWalk`. A dimensionless factor in 1/256ths, not travel or speed.
/// Imported shapes use the specified factors; typed values remain total for adjusted content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SlopeFactor(pub u16);

/// A sloped surface's shape: world data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Slope {
    /// Floor or ceiling.
    pub faces: SlopeFaces,
    /// `SlopesCarry`: the surface at each of the block's pixel columns, from the left, held as
    /// its depth from the block's open side: a floor's top row as it is (counted from the top),
    /// a ceiling's bottom row counted up from the block's bottom row (15 less it); 16 is an empty
    /// column (the surface just past the block's far edge) and 17 a column far past, for a floor
    /// and a ceiling alike.
    pub depth: [Px; 16],
    /// `SlopesSlowTheWalk`: a floor's walk factor, in 1/256ths (`0x100` is 1.00).
    pub factor: SlopeFactor,
}

/// A solid enemy's box: its centre and half-sizes, in pixels.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hitbox {
    /// Its centre.
    pub centre: Pair<Px>,
    /// Its half-sizes.
    pub radius: Radius,
}

/// The room as Samus meets it.
///
/// It answers the spans of her body her motion asks (`HerMotionAsksSpans`) and the touches of cells answered per touch (`OtherBlockKinds`), each
/// of which it may refuse (`TheRoomRefuses`), and gives the solid enemies (`SolidEnemies`).
pub trait World {
    /// Spec: `TheRoomRefuses`. Why the room refuses a cell or a touch, in the room's own terms:
    /// a refused frame hands it back to the caller as the room gave it.
    type Reason;
    /// Spec: `HerMotionAsksSpans`. The room's answers to `span`, one cell at a time: each call
    /// answers the span's next cell in its order, from its first, with what her motion meets
    /// there, or refuses that cell with its reason. She reads at most the span's length and
    /// stops at the cell that stops her, so a cell she doesn't read is never answered.
    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Self::Reason>;
    /// Spec: `OtherBlockKinds`. Whether a cell answered per touch lets her through on this
    /// touch, a move's or a look's, or the touch refused with its reason; the answer may change
    /// from one touch to the next.
    ///
    /// # Errors
    ///
    /// The room's reason, where it refuses the touch (`TheRoomRefuses`).
    fn lets_through(&self, cell: Cell, way: Way) -> Result<bool, Self::Reason>;
    /// Spec: `SolidEnemies`. The solid enemies in the room's order, never refused. The first
    /// qualifying enemy in this order decides a move or look; enemies she already overlaps are
    /// skipped.
    fn solid_enemies(&self) -> &[Hitbox];
}

/// What kind of behaviour a catalogue entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A deliberate game rule.
    Mechanic,
    /// Unintended behaviour the game has and the model reproduces.
    Quirk,
    /// When a rule acts: the order of the steps within a frame and which state each step reads,
    /// slowdown and loading time.
    Timing,
    /// Something the step reports for the caller to show or act on (which sprite, which cells she
    /// reached), not a rule of her motion.
    Output,
    /// A quirk of an output: what is reported departs from what the game means to show.
    Encoding,
}

/// How a catalogue entry can be adjusted: its spec entry's `switch:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// `none`: always as the spec gives it, its numbers included.
    Fixed,
    /// A named rule of its own may stand in for it.
    Toggle,
    /// The numbers its `params` give come from `Rules`, and may be set to other values.
    Parameter,
}

/// How the spec checks a catalogue entry: its `checked:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// By vectors: the oracle's records, constructed vectors, or both.
    ByVectors,
    /// On the original alone: no vector exercises it.
    OriginalOnly,
}

/// A set of members of the enum `K`: a table of whether each member is in it, read and changed
/// as `set[member]`. Its default is the empty set.
pub type Set<K> = EnumMap<K, bool>;

/// The set of the members listed, none if the list is empty: `set_of([Beam::Spazer])`. A table
/// whose cells are sets writes each cell this way.
#[must_use]
pub fn set_of<K: Enum, const N: usize>(members: [K; N]) -> Set<K> {
    members.into_iter().map(|member| (member, true)).collect()
}

/// What a set tells of its members, read from the set itself.
pub trait Members {
    /// Whether any member is in both sets.
    fn intersects(&self, other: &Self) -> bool;
    /// How many members are in it, a count of 16 bits as the specs' counts are.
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

/// A table keyed by the enum `K`, built from its rows, one row for each member, each naming its
/// member (read by `member`), in any order: a reordered enum changes nothing.
#[must_use]
pub fn by_member<K, R, const N: usize>(mut rows: [R; N], member: fn(&R) -> K) -> EnumMap<K, R>
where
    K: Enum<Array<R> = [R; N]>,
{
    rows.sort_unstable_by_key(|row| member(row).into_usize());
    EnumMap::from_array(rows)
}

/// A region of the planet. The area of the room she is in is the frame's area.
///
/// Listed alphabetically; the order means nothing beyond keeping areas in sorted sets.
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
    /// Brinstar.
    Brinstar,
    /// The Ceres space station.
    Ceres,
    /// Crateria, where the gunship lands.
    Crateria,
    /// Maridia.
    Maridia,
    /// Norfair.
    Norfair,
    /// Tourian.
    Tourian,
    /// The wrecked ship.
    WreckedShip,
}

impl Area {
    /// Every area, in the order listed.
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

/// A piece of equipment she can take that is not a beam or a tank.
///
/// Listed alphabetically; the order means nothing beyond keeping items in sorted sets.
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
    /// Bombs, laid from the morph ball.
    Bombs,
    /// The grapple beam.
    GrappleBeam,
    /// The gravity suit.
    GravitySuit,
    /// The hi-jump boots: she jumps higher.
    HiJumpBoots,
    /// The morph ball: she rolls.
    MorphBall,
    /// The screw attack: she spins through enemies.
    ScrewAttack,
    /// The space jump.
    SpaceJump,
    /// The speed booster.
    SpeedBooster,
    /// The spring ball.
    SpringBall,
    /// The varia suit.
    VariaSuit,
    /// The x-ray scope.
    XRayScope,
}

/// A beam she can take.
///
/// Listed alphabetically; the order means nothing beyond keeping beams in sorted sets.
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
    /// The charge beam.
    Charge,
    /// The ice beam.
    Ice,
    /// The plasma beam.
    Plasma,
    /// The spazer.
    Spazer,
    /// The wave beam.
    Wave,
}

/// Something that, once it happens, changes the world for the rest of the run.
///
/// Listed alphabetically; the order means nothing beyond keeping events in sorted sets.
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
    /// The chozo statue deep in Norfair has let the acid out of its room.
    AcidReceded,
    /// The animals she saved have escaped the planet.
    AnimalsFreed,
    /// Draygon's statue at Tourian's door has gone grey.
    DraygonStatueGrey,
    /// Maridia's glass tunnel is broken.
    GlassTunnelBroken,
    /// Kraid's statue at Tourian's door has gone grey.
    KraidStatueGrey,
    /// She outran the rising lava in Norfair's speed booster hall.
    LavaQuakeOutrun,
    /// The first of Tourian's four metroid rooms she meets is cleared.
    MetroidRoom1Empty,
    /// The second of Tourian's metroid rooms is cleared.
    MetroidRoom2Empty,
    /// The third of Tourian's metroid rooms is cleared.
    MetroidRoom3Empty,
    /// The fourth of Tourian's metroid rooms is cleared.
    MetroidRoom4Empty,
    /// The glass of Mother Brain's tank is broken.
    MotherBrainTankBroken,
    /// Phantoon's statue at Tourian's door has gone grey.
    PhantoonStatueGrey,
    /// The planet is awake: Crateria's creatures and its rain are out.
    PlanetAwake,
    /// Ridley's statue at Tourian's door has gone grey.
    RidleyStatueGrey,
    /// Shaktool has dug its path through Maridia's sand.
    ShaktoolPath,
    /// The planet's self-destruct is running: the escape.
    TimeBombSet,
    /// The way into Tourian is open.
    TourianOpen,
    /// Three of Tourian's rooms past the metroids have a version for this event, which nothing in
    /// the game makes happen.
    TourianRoomsUnset,
}

/// The kind of a boss, as the boss itself reports it when defeated. The same kind is a different
/// boss in each area.
///
/// Listed alphabetically; the order means nothing beyond keeping kinds in sorted sets.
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
    /// The area's main boss, such as Kraid in Brinstar or Ridley in Norfair.
    MainBoss,
    /// The area's lesser boss, such as Spore Spawn in Brinstar or Mother Brain in Tourian.
    MiniBoss,
    /// A torizo: Bomb Torizo in Crateria, Golden Torizo in Norfair.
    Torizo,
}

/// The id a room's population gives a place where an item lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocationId(pub u16);

/// The id a room's population gives a door that stays open once opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DoorId(pub u16);

/// The id our `World` records give a doorway: where a door to another room leads, with its
/// arrival and the next room. A doorway is never a `DoorId`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorwayId(pub u16);

/// A save station's id within its area.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct StationId(pub u16);

/// The way she came into a room. Entrances are numbered in a space of their own: an entrance is
/// never a `DoorId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entrance(pub u16);

/// The last picture of a room's tileset: pictures are numbered `000` to `3FF` (blocks' notation).
pub const LAST_PICTURE: u16 = 0x3FF;

/// One of the room's tileset's pictures, by its index, `000` to `3FF`. Which picture a number is
/// belongs to the tileset; the models only set the number.
///
/// The HUD's pictures and her map's are numbered the same way, by the importer.
///
/// Its default, picture `000`, stands in for content not yet imported.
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
    /// The picture of this index, if the tileset has one (`000` to `3FF`).
    #[must_use]
    pub const fn new(index: u16) -> Option<Self> {
        if index <= LAST_PICTURE {
            Some(Self(index))
        } else {
            None
        }
    }

    /// Its index in the tileset.
    #[must_use]
    pub const fn index(self) -> u16 {
        self.0
    }
}

/// How a picture is flipped as a cell shows it. Its default is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Flip {
    /// As it is.
    #[default]
    None,
    /// Flipped across: left for right.
    Across,
    /// Flipped down: top for bottom.
    Down,
    /// Flipped across and down.
    Both,
}

/// A look: the picture a cell shows, and how it is flipped (blocks' notation, `312:x`): a block
/// of the room, a cell of the HUD or of her map alike.
///
/// Its default, picture `000` unflipped, stands in for content not yet imported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Look {
    /// The tileset's picture.
    pub picture: Picture,
    /// How it is flipped.
    pub flip: Flip,
}

impl Look {
    /// The look that shows `picture` as it is, not flipped.
    #[must_use]
    pub const fn unflipped(picture: Picture) -> Self {
        Self {
            picture,
            flip: Flip::None,
        }
    }
}

/// The kind of one screen of the room, which decides what the camera's view may show of it; what
/// each kind lets the view show is the camera's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScreenKind {
    /// A closed screen.
    Closed,
    /// An open screen.
    Open,
    /// A short screen.
    Short,
}

/// A screen of the room: x its column, y its row, counted from the room's top-left.
pub type Screen = Pair<u16>;

/// A point of her body whose cell samus-movement reports as one she is inside (`TouchedCells`):
/// her top edge, her centre, her bottom edge. (The report itself goes bottom edge first.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// Her top edge.
    Top,
    /// Her centre.
    Centre,
    /// Her bottom edge.
    Bottom,
}

/// What reaches a cell when her weapons or her grapple meet the room. Listed alphabetically;
/// the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum HitBy {
    /// A beam.
    Beam,
    /// A bomb's blast.
    Bomb,
    /// The grapple beam.
    Grapple,
    /// A missile.
    Missile,
    /// A power bomb's blast.
    PowerBomb,
    /// A super missile.
    SuperMissile,
}

/// How she moves, as the blocks she touches tell (her other domains decide it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Motion {
    /// At the speed booster's full speed.
    Dashing,
    /// Shinesparking.
    Shinesparking,
    /// Spinning in a screw attack (not every pose in which the screw attack hurts).
    ScrewAttacking,
}

/// A reaction's family: which rules start it. Listed alphabetically; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Family {
    /// A bomb block.
    Bomb,
    /// A crumble block.
    Crumble,
    /// A power bomb block.
    PowerBomb,
    /// A shot block.
    Shot,
    /// A speed block.
    Speed,
    /// A super missile block.
    SuperMissile,
}

/// The family whose blocks a cell marked `Nothing` is met as. Listed alphabetically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum MetAs {
    /// Met as bomb blocks.
    Bomb,
    /// Met as crumble blocks.
    Crumble,
    /// Met as shot blocks.
    Shot,
}

/// One of a reaction's scripts. Listed alphabetically; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Script {
    /// What it does when it breaks.
    Broken,
    /// What a bomb that doesn't break it does: it shows itself.
    Revealed,
    /// What a bomb block does when her touch breaks it.
    Touched,
}

/// Shared audio content and retained transport state.
pub mod audio;
/// Admitted musical and effect pitch quantities.
pub mod pitch;
