use enum_map::EnumMap;
use types::{BoostStage, ClipEnd};

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct Step(pub u8);

impl Step {
    pub const FIRST: Self = Self(0);
    pub const SECOND: Self = Self(1);

    #[must_use]
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    #[must_use]
    pub fn before(self) -> Option<Self> {
        self.0.checked_sub(1).map(Self)
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct Frames(pub u8);

impl Frames {
    pub const NONE: Self = Self(0);
    pub const LAST: Self = Self(1);

    #[must_use]
    pub const fn slowed(self, slowdown: Slowdown) -> Self {
        Self(self.0.saturating_add(slowdown.0))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct ShownFrames(pub(crate) u8);

impl TryFrom<u8> for ShownFrames {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("frames shown must be from 1 to 126")
    }
}

impl ShownFrames {
    pub const MOST: u8 = 126;

    #[must_use]
    pub fn new(frames: u8) -> Option<Self> {
        (1..=Self::MOST).contains(&frames).then_some(Self(frames))
    }

    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn before_the_run_down(self) -> Frames {
        Frames(self.0.saturating_add(1))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct Hold(pub(crate) u8);

impl TryFrom<u8> for Hold {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("hold must be from 1 to 127 frames")
    }
}

impl Hold {
    pub const LONGEST: u8 = 127;

    #[must_use]
    pub fn new(frames: u8) -> Option<Self> {
        (1..=Self::LONGEST)
            .contains(&frames)
            .then_some(Self(frames))
    }

    #[must_use]
    pub const fn frames(self) -> Frames {
        Frames(self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct Slowdown(u8);

impl TryFrom<u8> for Slowdown {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("slowdown must be from 0 to 3 frames")
    }
}

impl Slowdown {
    pub const MOST: u8 = 3;
    pub const NONE: Self = Self(0);

    #[must_use]
    pub fn new(frames: u8) -> Option<Self> {
        (frames <= Self::MOST).then_some(Self(frames))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Branch {
    pub spin: Step,
    pub space_jump: Step,
    pub screw_attack: Step,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Instruction {
    Show(Hold),
    Control(Control),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Control {
    Rest,
    Again(Step),
    Breathe,
    End,
    EndUnlessJump,
    Branch(Branch),
}

impl Control {
    #[must_use]
    pub const fn end(self) -> Option<ClipEnd> {
        match self {
            Self::End => Some(ClipEnd::End),
            Self::EndUnlessJump => Some(ClipEnd::EndUnlessJump),
            Self::Rest | Self::Again(_) | Self::Breathe | Self::Branch(_) => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Clip {
    pub instructions: Vec<Instruction>,
    pub kick: Option<Step>,
    pub fast_fall: Option<Step>,
    pub rising: Option<Step>,
    pub contacts: std::collections::BTreeSet<Step>,
}

impl Clip {
    #[must_use]
    pub fn at(&self, step: Step) -> Option<Instruction> {
        self.instructions.get(step.index()).copied()
    }

    #[must_use]
    pub fn hold(&self, step: Step) -> Option<Hold> {
        match self.at(step)? {
            Instruction::Show(hold) => Some(hold),
            Instruction::Control(_) => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pace(pub Vec<Hold>);

impl Pace {
    #[must_use]
    pub fn hold(&self, step: Step) -> Option<Hold> {
        self.0.get(step.index()).copied()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Paces {
    pub plain: Pace,
    pub boosted: EnumMap<BoostStage, Pace>,
}
