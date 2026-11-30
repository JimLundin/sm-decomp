use serde::{Deserialize, Serialize};

use crate::program::{self, At, Cursor, Frames, NoRow, StepIndex};
use crate::{Pair, Px};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FadingColour {
    pub levels: [u16; 3],
    pub steps: [u16; 3],
}

impl FadingColour {
    pub const STILL_BLACK: Self = Self {
        levels: [0; 3],
        steps: [0; 3],
    };
}

pub const SCENE_COLOURS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<FadingColour>", into = "Vec<FadingColour>")]
pub struct FadingColours(pub [FadingColour; SCENE_COLOURS]);

impl FadingColours {
    #[must_use]
    pub const fn still_black() -> Self {
        Self([FadingColour::STILL_BLACK; SCENE_COLOURS])
    }

    pub fn colour_mut(&mut self, index: u8) -> Option<&mut FadingColour> {
        self.0.get_mut(usize::from(index))
    }
}

impl TryFrom<Vec<FadingColour>> for FadingColours {
    type Error = &'static str;

    fn try_from(colours: Vec<FadingColour>) -> Result<Self, Self::Error> {
        colours
            .try_into()
            .map(Self)
            .map_err(|_| "the scene has 256 colours")
    }
}

impl From<FadingColours> for Vec<FadingColour> {
    fn from(colours: FadingColours) -> Self {
        Self::from(colours.0)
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
pub enum IntroPictures {}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Pan(u16);

impl Pan {
    pub const AT_REST: Self = Self(0);
    pub const WIDEST: Self = Self(WIDEST_PAN);

    #[must_use]
    pub const fn new(px: u16) -> Option<Self> {
        if px <= WIDEST_PAN {
            Some(Self(px))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn px(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn narrower(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(px) => Some(Self(px)),
            None => None,
        }
    }
}

impl TryFrom<u16> for Pan {
    type Error = &'static str;

    fn try_from(px: u16) -> Result<Self, Self::Error> {
        Self::new(px).ok_or("the picture's pan is 0 to 32 px")
    }
}

impl From<Pan> for u16 {
    fn from(pan: Pan) -> Self {
        pan.px()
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

const LAST_SET: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ColourSet(u8);

impl ColourSet {
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn new(set: u8) -> Option<Self> {
        if set <= LAST_SET {
            Some(Self(set))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn after(self) -> Option<Self> {
        if self.0 < LAST_SET {
            Some(Self(self.0.wrapping_add(1)))
        } else {
            None
        }
    }
}

impl TryFrom<u8> for ColourSet {
    type Error = &'static str;

    fn try_from(set: u8) -> Result<Self, Self::Error> {
        Self::new(set).ok_or("a colour set is 0 to 3")
    }
}

impl From<ColourSet> for u8 {
    fn from(set: ColourSet) -> Self {
        set.number()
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
#[serde(try_from = "Vec<Glow>", into = "Vec<Glow>")]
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

impl From<Glows> for Vec<Glow> {
    fn from(glows: Glows) -> Self {
        glows.0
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

const FULL_LEVEL: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct BrightnessLevel(u8);

impl BrightnessLevel {
    pub const BLACK: Self = Self(0);
    pub const FULL: Self = Self(FULL_LEVEL);

    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level <= FULL_LEVEL {
            Some(Self(level))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn darker(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    #[must_use]
    pub const fn brighter(self) -> Self {
        if self.0 < FULL_LEVEL {
            Self(self.0.wrapping_add(1))
        } else {
            self
        }
    }
}

impl TryFrom<u8> for BrightnessLevel {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("a brightness level is 0 to 15")
    }
}

impl From<BrightnessLevel> for u8 {
    fn from(level: BrightnessLevel) -> Self {
        level.number()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blanking {
    Blanked,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brightness {
    pub level: BrightnessLevel,
    pub blanking: Blanking,
}

impl Brightness {
    pub const FULL: Self = Self {
        level: BrightnessLevel::FULL,
        blanking: Blanking::Shown,
    };
    pub const BLANKED: Self = Self {
        level: BrightnessLevel::BLACK,
        blanking: Blanking::Blanked,
    };
}

const MOST_FADE_FRAMES: u16 = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FadeFrames(u16);

impl FadeFrames {
    pub const ZERO: Self = Self(0);
    pub const REFERENCE_RHYTHM: Self = Self(1);
    pub const SLOW_FADE_PACE: Self = Self(2);
    pub const AS_THE_INTRO_BEGINS: Self = Self(3);
    pub const SLOW_COUNT_BELOW_ZERO: Self = Self(255);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= MOST_FADE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn fewer(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(frames) => Some(Self(frames)),
            None => None,
        }
    }
}

impl TryFrom<u16> for FadeFrames {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("the fade's frames are 0 to 32,768")
    }
}

impl From<FadeFrames> for u16 {
    fn from(frames: FadeFrames) -> Self {
        frames.frames()
    }
}

const LONGEST_STAGE_HOLD: u16 = 32_768;
const WAIT_RAN_OUT_FROM_ZERO: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Holding,
    RanOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct StageWait(u16);

impl StageWait {
    pub const ZERO: Self = Self(0);
    pub const BEFORE_FIRST_TUNE: Self = Self(60);
    pub const FIRST_TUNE: Self = Self(200);
    pub const SECOND_TUNE: Self = Self(240);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= LONGEST_STAGE_HOLD || frames == WAIT_RAN_OUT_FROM_ZERO {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> (Self, Hold) {
        match self.0 {
            0 => (Self(WAIT_RAN_OUT_FROM_ZERO), Hold::RanOut),
            1 => (Self::ZERO, Hold::RanOut),
            WAIT_RAN_OUT_FROM_ZERO => (self, Hold::RanOut),
            frames => (Self(frames.wrapping_sub(1)), Hold::Holding),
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
    pub brightness: Brightness,
    pub fade: FadeFrames,
}
