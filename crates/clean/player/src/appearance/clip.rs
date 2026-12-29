use std::collections::{BTreeMap, BTreeSet};

use crate::appearance::art::MountedFrame;
use crate::equipment::Spin;
use crate::pose::ClipEnd;
use enum_map::{Enum, EnumMap};
use types::bounded::Bounded;
use types::bounded_quantity;
use types::program::{self, NoRow, Program, StepIndex};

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
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, serde::Serialize, serde::Deserialize,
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

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

impl From<Step> for StepIndex {
    fn from(step: Step) -> Self {
        Self(step.index())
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
    pub const fn count(self) -> u8 {
        self.0
    }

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
    pub const fn before_run_down(self) -> Frames {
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

impl Branch {
    pub(crate) const fn start(self, spin: Spin) -> Step {
        match spin {
            Spin::Plain => self.spin,
            Spin::SpaceJump => self.space_jump,
            Spin::ScrewAttack => self.screw_attack,
        }
    }

    pub(crate) fn is_shown_in(self, clip: &Clip) -> bool {
        [self.spin, self.space_jump, self.screw_attack]
            .into_iter()
            .all(|step| clip.hold(step).is_some())
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceProgram;

impl program::Family for AppearanceProgram {
    type Shows = Option<MountedFrame>;
    type Hold = Hold;
    type Signal = NoRow;
    type Spawn = NoRow;
    type Own = Control;
}

impl AppearanceProgram {
    #[must_use]
    pub const fn show(hold: Hold, frame: Option<MountedFrame>) -> program::Step<Self> {
        program::Step::Show { shows: frame, hold }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClipMarks {
    pub kick: Option<Step>,
    pub fast_fall: Option<Step>,
    pub rising: Option<Step>,
    pub contacts: BTreeSet<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "ClipRows")]
pub struct Clip {
    program: Program<AppearanceProgram>,
    pub marks: ClipMarks,
    control_frames: BTreeMap<Step, MountedFrame>,
}

#[derive(serde::Deserialize)]
#[serde(rename = "Clip")]
struct ClipRows {
    program: Program<AppearanceProgram>,
    marks: ClipMarks,
    control_frames: BTreeMap<Step, MountedFrame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClipRefusal {
    StrayControlFrame,
}

impl core::fmt::Display for ClipRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::StrayControlFrame => {
                f.write_str("mounted control frame must name an appearance control")
            }
        }
    }
}

impl TryFrom<ClipRows> for Clip {
    type Error = ClipRefusal;

    fn try_from(rows: ClipRows) -> Result<Self, Self::Error> {
        let clip = Self {
            program: rows.program,
            marks: rows.marks,
            control_frames: rows.control_frames,
        };
        if clip
            .control_frames
            .keys()
            .all(|&step| clip.is_control(step))
        {
            Ok(clip)
        } else {
            Err(ClipRefusal::StrayControlFrame)
        }
    }
}

impl Clip {
    #[must_use]
    pub const fn new(program: Program<AppearanceProgram>, marks: ClipMarks) -> Self {
        Self {
            program,
            marks,
            control_frames: BTreeMap::new(),
        }
    }

    #[must_use]
    pub const fn program(&self) -> &Program<AppearanceProgram> {
        &self.program
    }

    #[must_use]
    pub fn at(&self, step: Step) -> Option<&program::Step<AppearanceProgram>> {
        self.program.step(step.into())
    }

    #[must_use]
    pub fn hold(&self, step: Step) -> Option<Hold> {
        let &program::Step::Show { hold, .. } = self.at(step)? else {
            return None;
        };
        Some(hold)
    }

    fn is_control(&self, step: Step) -> bool {
        matches!(self.at(step), Some(program::Step::Family(_)))
    }

    pub fn mount_frame(&mut self, step: Step, frame: MountedFrame) -> Result<(), Step> {
        match self.program.step_mut(step.into()) {
            Some(program::Step::Family(_)) => {
                let _ = self.control_frames.insert(step, frame);
                Ok(())
            }
            Some(program::Step::Show { shows, .. }) => {
                let _ = shows.insert(frame);
                Ok(())
            }
            Some(
                program::Step::Goto(_)
                | program::Step::Repeat { .. }
                | program::Step::Signal(_)
                | program::Step::Spawn(_)
                | program::Step::End,
            )
            | None => Err(step),
        }
    }

    #[must_use]
    pub fn frame(&self, step: Step) -> Option<&MountedFrame> {
        match self.at(step)? {
            program::Step::Show { shows, .. } => shows.as_ref(),
            program::Step::Family(_) => self.control_frames.get(&step),
            program::Step::Goto(_)
            | program::Step::Repeat { .. }
            | program::Step::Signal(_)
            | program::Step::Spawn(_)
            | program::Step::End => None,
        }
    }

    pub fn replace_frame(&mut self, step: Step, frame: MountedFrame) -> Option<MountedFrame> {
        let mounted = match self.program.step_mut(step.into())? {
            program::Step::Show { shows, .. } => shows.as_mut(),
            program::Step::Family(_) => self.control_frames.get_mut(&step),
            program::Step::Goto(_)
            | program::Step::Repeat { .. }
            | program::Step::Signal(_)
            | program::Step::Spawn(_)
            | program::Step::End => None,
        }?;
        Some(std::mem::replace(mounted, frame))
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
