use core::fmt;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use render::light::{FadeCount, ScreenLight};
use types::bounded::Bounded;
use types::program::{self, At, Cursor, Frames, NoRow, StepIndex};
use types::{Pair, Px, bounded_quantity};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroStage {
    Begins,
    OpeningLoads,
    OpeningBrightens,
    OpeningPause,
    FirstTune,
    SecondTuneLoads,
    SecondTune,
    OpeningDarkens,
    PageOneMadeReady,
    PageOneLoads,
    PageOneBrightens,
    PageOneWaits,
    IntoFight,
    Fight,
    PageTwoPending,
    OutOfFight,
    PageTwoWaits,
    IntoDiscovery,
    Discovery,
    PageThreePending,
    OutOfDiscovery,
    PageThreeWaits,
    IntoDelivery,
    Delivery,
    PageFourPending,
    OutOfDelivery,
    PageFourWaits,
    ToScene,
    Scene,
    ToPageFive,
    ToText,
    Text,
    WaitingForPress,
    FadingOut,
    Done,
}

impl IntroStage {
    #[must_use]
    pub const fn awaits_page_one(self) -> bool {
        matches!(self, Self::PageOneWaits)
    }

    #[must_use]
    pub const fn is_beginning(self) -> bool {
        matches!(self, Self::Begins)
    }

    #[must_use]
    pub const fn room(self) -> Option<IntroRoom> {
        match self {
            Self::IntoFight | Self::Fight | Self::PageTwoPending | Self::OutOfFight => {
                Some(IntroRoom::Fight)
            }
            Self::IntoDiscovery
            | Self::Discovery
            | Self::PageThreePending
            | Self::OutOfDiscovery => Some(IntroRoom::Discovery),
            Self::Begins
            | Self::OpeningLoads
            | Self::OpeningBrightens
            | Self::OpeningPause
            | Self::FirstTune
            | Self::SecondTuneLoads
            | Self::SecondTune
            | Self::OpeningDarkens
            | Self::PageOneMadeReady
            | Self::PageOneLoads
            | Self::PageOneBrightens
            | Self::PageOneWaits
            | Self::PageTwoWaits
            | Self::PageThreeWaits
            | Self::IntoDelivery
            | Self::Delivery
            | Self::PageFourPending
            | Self::OutOfDelivery
            | Self::PageFourWaits
            | Self::ToScene
            | Self::Scene
            | Self::ToPageFive
            | Self::ToText
            | Self::Text
            | Self::WaitingForPress
            | Self::FadingOut
            | Self::Done => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroRoom {
    Fight,
    Discovery,
}

const CHANNEL_WORD_MAX: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChannelLevel(Bounded<u16, 0, CHANNEL_WORD_MAX>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChannelStep(Bounded<u16, 0, CHANNEL_WORD_MAX>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeChannel {
    level: ChannelLevel,
    step: ChannelStep,
}

impl FadeChannel {
    const BLACK: Self = Self::from_words(0, 0);

    #[must_use]
    pub const fn from_words(level: u16, step: u16) -> Self {
        Self {
            level: ChannelLevel(Bounded::clamped(level)),
            step: ChannelStep(Bounded::clamped(step)),
        }
    }

    #[must_use]
    pub const fn level(self) -> u16 {
        let ChannelLevel(level) = self.level;
        level.get()
    }

    pub(super) const fn step(self) -> u16 {
        let ChannelStep(step) = self.step;
        step.get()
    }

    #[must_use]
    pub const fn with_level(self, level: u16) -> Self {
        Self {
            level: ChannelLevel(Bounded::clamped(level)),
            step: self.step,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedFadingColour", into = "SavedFadingColour")]
pub struct FadingColour {
    pub red: FadeChannel,
    pub green: FadeChannel,
    pub blue: FadeChannel,
}

impl FadingColour {
    pub const STILL_BLACK: Self = Self {
        red: FadeChannel::BLACK,
        green: FadeChannel::BLACK,
        blue: FadeChannel::BLACK,
    };

    #[must_use]
    pub const fn levels(self) -> [u16; 3] {
        [self.red.level(), self.green.level(), self.blue.level()]
    }

    #[must_use]
    pub const fn steps(self) -> [u16; 3] {
        [self.red.step(), self.green.step(), self.blue.step()]
    }
}

impl fmt::Debug for FadingColour {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("FadingColour")
            .field("levels", &self.levels())
            .field("steps", &self.steps())
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "FadingColour")]
struct SavedFadingColour {
    levels: [u16; 3],
    steps: [u16; 3],
}

impl From<SavedFadingColour> for FadingColour {
    fn from(saved: SavedFadingColour) -> Self {
        let [red, green, blue] = saved.levels;
        let [red_step, green_step, blue_step] = saved.steps;
        Self {
            red: FadeChannel::from_words(red, red_step),
            green: FadeChannel::from_words(green, green_step),
            blue: FadeChannel::from_words(blue, blue_step),
        }
    }
}

impl From<FadingColour> for SavedFadingColour {
    fn from(colour: FadingColour) -> Self {
        Self {
            levels: colour.levels(),
            steps: colour.steps(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
#[repr(transparent)]
pub struct IntroPaletteSlot(pub u8);

impl fmt::Debug for IntroPaletteSlot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(index) = self;
        fmt::Debug::fmt(index, out)
    }
}

pub const SCENE_COLOURS: usize = render::PALETTE_SLOTS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<FadingColour>", into = "Vec<FadingColour>")]
pub struct FadingColours(pub EnumMap<u8, FadingColour>);

impl FadingColours {
    #[must_use]
    pub const fn still_black() -> Self {
        Self(EnumMap::from_array(
            [FadingColour::STILL_BLACK; SCENE_COLOURS],
        ))
    }

    pub fn colour_mut(&mut self, index: u8) -> &mut FadingColour {
        &mut self.0[index]
    }
}

impl TryFrom<Vec<FadingColour>> for FadingColours {
    type Error = &'static str;

    fn try_from(colours: Vec<FadingColour>) -> Result<Self, Self::Error> {
        colours
            .try_into()
            .map(|entries| Self(EnumMap::from_array(entries)))
            .map_err(|_| "the scene has 256 colours")
    }
}

impl From<FadingColours> for Vec<FadingColour> {
    fn from(colours: FadingColours) -> Self {
        Self::from(colours.0.into_array())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptPlace<S> {
    pub script: S,
    pub cursor: Cursor,
}

impl<S> ScriptPlace<S> {
    pub const fn start(script: S) -> Self {
        Self {
            script,
            cursor: Cursor {
                at: At::Before(StepIndex(0)),
                hold: Frames::ONE,
                counter: None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntroPictures(core::convert::Infallible);

impl program::Family for IntroPictures {
    type Shows = Shows;
    type Hold = Frames;
    type Signal = Signal;
    type Spawn = NoRow;
    type Own = NoRow;
}

pub type Script = program::Program<IntroPictures>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureName(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    pub glyph: char,
    pub at: TextPlace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shows {
    Nothing,
    Image(PictureName),
    Text(Letter),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    PageFive,
    PageFour,
    WaitForDelivery,
    WaitForExamination,
    WaitForPress,
    WaitForPressThenFight,
    WaitForDiscovery,
    CaretBlinks,
    Finish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, Serialize, Deserialize)]
pub enum PageScript {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, Serialize, Deserialize)]
pub enum EyesScript {
    Blinking,
    Staring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, Serialize, Deserialize)]
pub enum CaretScript {
    Steady,
    Blinking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, Serialize, Deserialize)]
pub enum BabyScript {
    Delivery,
    Examination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baby {
    pub place: Pair<Px>,
    pub script: ScriptPlace<BabyScript>,
}

const WIDEST_PAN: u16 = 32;

bounded_quantity! {
    pub struct Pan(Bounded<u16, 0, WIDEST_PAN>) as u16;
}

impl Pan {
    pub const AT_REST: Self = Self(Bounded::LOWEST);
    pub const WIDEST: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn px(self) -> u16 {
        self.get()
    }

    #[must_use]
    pub const fn narrower(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caret {
    pub place: Pair<Px>,
    pub script: ScriptPlace<CaretScript>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPlace {
    pub column: u16,
    pub row: u16,
}

bounded_quantity! {
    pub struct ColourSet(Bounded<u8, 0, 3>) as u8;
}

impl ColourSet {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn number(self) -> u8 {
        self.get()
    }

    #[must_use]
    pub const fn after(self) -> Option<Self> {
        Self::admitted(self.0.successor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glow {
    pub at: TextPlace,
    pub next: ColourSet,
    pub left: u16,
}

pub const MOST_GLOWS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Glow>")]
pub struct Glows(Vec<Glow>);

impl Glows {
    #[must_use]
    pub const fn none() -> Self {
        Self(Vec::new())
    }

    #[must_use]
    pub fn new(glows: Vec<Glow>) -> Option<Self> {
        if glows.len() <= MOST_GLOWS {
            Some(Self(glows))
        } else {
            None
        }
    }

    #[must_use]
    pub fn as_slice(&self) -> &[Glow] {
        &self.0
    }

    pub fn place(&mut self, glow: Glow) {
        if self.0.len() < MOST_GLOWS {
            self.0.push(glow);
        }
    }

    pub fn update(&mut self, next: impl FnMut(Glow) -> Option<Glow>) {
        self.0 = self.0.drain(..).filter_map(next).collect();
    }
}

impl TryFrom<Vec<Glow>> for Glows {
    type Error = &'static str;

    fn try_from(glows: Vec<Glow>) -> Result<Self, Self::Error> {
        Self::new(glows).ok_or("at most 8 letters glow")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClickTurn {
    Off,
    On,
}

impl ClickTurn {
    #[must_use]
    pub const fn turned(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }
}

const BEFORE_FIRST_TUNE_FRAMES: u16 = 60;
const FIRST_TUNE_FRAMES: u16 = 200;
const SECOND_TUNE_FRAMES: u16 = 240;
const LONGEST_STAGE_HOLD: u16 = 32_768;
const EXPIRED_FROM_ZERO: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Holding,
    RanOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub enum StageWait {
    Counting(Bounded<u16, 0, LONGEST_STAGE_HOLD>),
    ExpiredFromZero,
}

pub struct WaitAdvance {
    pub wait: StageWait,
    pub hold: Hold,
}

impl StageWait {
    pub const ZERO: Self = Self::Counting(Bounded::LOWEST);
    pub const BEFORE_FIRST_TUNE: Self =
        Self::Counting(Bounded::constant::<BEFORE_FIRST_TUNE_FRAMES>());
    pub const FIRST_TUNE: Self = Self::Counting(Bounded::constant::<FIRST_TUNE_FRAMES>());
    pub const SECOND_TUNE: Self = Self::Counting(Bounded::constant::<SECOND_TUNE_FRAMES>());

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        match Bounded::<u16, 0, LONGEST_STAGE_HOLD>::new(frames) {
            Some(remaining) => Some(Self::Counting(remaining)),
            None => match frames {
                EXPIRED_FROM_ZERO => Some(Self::ExpiredFromZero),
                _ => None,
            },
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        match self {
            Self::Counting(frames) => frames.get(),
            Self::ExpiredFromZero => EXPIRED_FROM_ZERO,
        }
    }

    #[must_use]
    pub const fn counted_down(self) -> WaitAdvance {
        match self {
            Self::ExpiredFromZero => WaitAdvance {
                wait: self,
                hold: Hold::RanOut,
            },
            Self::Counting(frames) => match frames.predecessor() {
                None => WaitAdvance {
                    wait: Self::ExpiredFromZero,
                    hold: Hold::RanOut,
                },
                Some(left) if left.get() == 0 => WaitAdvance {
                    wait: Self::ZERO,
                    hold: Hold::RanOut,
                },
                Some(left) => WaitAdvance {
                    wait: Self::Counting(left),
                    hold: Hold::Holding,
                },
            },
        }
    }
}

impl TryFrom<u16> for StageWait {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("the stage's wait is 0 to 32,768, or 65,535")
    }
}

impl From<StageWait> for u16 {
    fn from(wait: StageWait) -> Self {
        wait.frames()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightVisibility {
    Hidden,
    InFront,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightHide {
    NotAsked,
    Asked,
}

impl FightHide {
    pub const fn takes_effect(self, state: &mut IntroState) {
        if matches!(self, Self::Asked) {
            state.fight = FightVisibility::Hidden;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTurnCheckpoint {
    pub hide: FightHide,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroState {
    pub stage: IntroStage,
    pub wait: StageWait,
    pub colours: FadingColours,
    pub dissolve: u16,
    pub pan: Pan,
    pub height: i16,
    pub fight: FightVisibility,
    pub baby: Option<Baby>,
    pub page: Option<ScriptPlace<PageScript>>,
    pub eyes: Option<ScriptPlace<EyesScript>>,
    pub caret: Option<Caret>,
    pub glows: Glows,
    pub click: ClickTurn,
    pub brightness: ScreenLight,
    pub fade: FadeCount,
}
