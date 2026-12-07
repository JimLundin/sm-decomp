use crate::pose::ClipEnd;
use enum_map::{Enum, EnumMap};
use types::bounded::Bounded;
use types::bounded_quantity;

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
    pub const fn slowed(self, slowdown: ClipSlowdown) -> Self {
        Self(self.0.saturating_add(slowdown.get()))
    }
}

const MOST_SHOWN: u16 = 126;
const LONGEST_HOLD: u16 = 127;
const MOST_SLOWDOWN: u16 = 3;

bounded_quantity! {
    pub struct ShownFrames(Bounded<u8, 1, MOST_SHOWN>) as u8;
}

impl ShownFrames {
    pub(crate) const fn constant<const N: u16>() -> Self {
        Self(Bounded::constant::<N>())
    }

    #[must_use]
    pub const fn count(self) -> u8 {
        self.get()
    }

    #[must_use]
    pub const fn before_the_run_down(self) -> Frames {
        Frames(self.get().saturating_add(1))
    }
}

bounded_quantity! {
    pub struct Hold(Bounded<u8, 1, LONGEST_HOLD>) as u8;
}

impl Hold {
    #[must_use]
    pub const fn frames(self) -> Frames {
        Frames(self.get())
    }
}

bounded_quantity! {
    pub struct ClipSlowdown(Bounded<u8, 0, MOST_SLOWDOWN>) as u8;
}

impl ClipSlowdown {
    pub const NONE: Self = Self(Bounded::LOWEST);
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
