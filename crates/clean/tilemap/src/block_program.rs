use std::collections::BTreeSet;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use sound::EffectOffer;

use types::program::{self, Frames, Program, Step, StepIndex};
use types::room_cell::{ReactsTo, StandInWay};
use types::{Cell, Look, Pair, Picture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Family {
    Bomb,
    Crumble,
    PowerBomb,
    Shot,
    Speed,
    SuperMissile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Script {
    Broken,
    Revealed,
    Touched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocks;

impl program::Family for Blocks {
    type Shows = Vec<PatternLine>;
    type Hold = Frames;
    type Signal = EffectOffer;
    type Spawn = NoSpawn;
    type Own = OwnStep;
}

pub use types::program::NoRow as NoSpawn;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnStep {
    Regrow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub family: Family,
    pub whole_look: Option<Picture>,
    pub first_wait: Frames,
    pub scripts: EnumMap<Script, Program<Blocks>>,
}

const MOST_CONTENT_FRAMES: u16 = 32_767;

#[must_use]
pub fn content_frames(count: u16) -> Option<Frames> {
    Frames::new(count).filter(|_| count <= MOST_CONTENT_FRAMES)
}

impl Reaction {
    pub fn admit(
        mut self,
        replacements: impl IntoIterator<Item = LookReplacement>,
    ) -> Result<Self, ContentRefusal> {
        self.check_timing()?;
        let mut seen = EnumMap::<Script, BTreeSet<ScriptCell>>::default();
        for replacement in replacements {
            self.replace_look(&mut seen, replacement)?;
        }
        Ok(self)
    }

    fn replace_look(
        &mut self,
        seen: &mut EnumMap<Script, BTreeSet<ScriptCell>>,
        LookReplacement { slot, look }: LookReplacement,
    ) -> Result<(), ContentRefusal> {
        let addressed = ScriptCell {
            step: slot.step,
            line: slot.line,
            cell: slot.cell,
        };
        let first_use = seen[slot.script].insert(addressed);
        let cell = self
            .pattern_cell_mut(slot)
            .ok_or(ContentRefusal::MissingSlot(slot))?;
        if first_use {
            cell.relook(look);
            Ok(())
        } else {
            Err(ContentRefusal::DuplicateSlot(slot))
        }
    }

    fn check_timing(&self) -> Result<(), ContentRefusal> {
        let _ = content_frames(self.first_wait.get())
            .ok_or(ContentRefusal::FirstWait(self.first_wait))?;
        for (script, program) in &self.scripts {
            check_show_holds(script, program)?;
        }
        Ok(())
    }

    fn pattern_cell_mut(&mut self, slot: LookSlot) -> Option<&mut PatternCell> {
        let Step::Show { shows, .. } = self.scripts[slot.script].step_mut(slot.step)? else {
            return None;
        };
        shows.get_mut(slot.line)?.cells.get_mut(slot.cell)
    }

    #[must_use]
    pub const fn first_wait_of(&self, script: Script) -> Frames {
        match script {
            Script::Revealed => Frames::ONE,
            Script::Broken | Script::Touched => self.first_wait,
        }
    }

    #[must_use]
    pub fn has_regrow_step(&self, script: Script) -> bool {
        self.scripts[script]
            .steps()
            .contains(&Step::Family(OwnStep::Regrow))
    }
}

fn check_show_holds(script: Script, program: &Program<Blocks>) -> Result<(), ContentRefusal> {
    let refusal = program
        .steps()
        .iter()
        .enumerate()
        .find_map(|(index, step)| show_hold_refusal(script, index, step));
    match refusal {
        Some(too_long) => Err(too_long),
        None => Ok(()),
    }
}

fn show_hold_refusal(script: Script, index: usize, step: &Step<Blocks>) -> Option<ContentRefusal> {
    let &Step::Show { hold, .. } = step else {
        return None;
    };
    match content_frames(hold.get()) {
        Some(_) => None,
        None => Some(ContentRefusal::ShowHold {
            script,
            show: StepIndex(index),
            hold,
        }),
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ScriptCell {
    step: StepIndex,
    line: usize,
    cell: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookSlot {
    pub script: Script,
    pub step: StepIndex,
    pub line: usize,
    pub cell: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookReplacement {
    pub slot: LookSlot,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentRefusal {
    FirstWait(Frames),
    ShowHold {
        script: Script,
        show: StepIndex,
        hold: Frames,
    },
    MissingSlot(LookSlot),
    DuplicateSlot(LookSlot),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternLine {
    pub offset: Pair<i16>,
    pub direction: Direction,
    pub cells: Vec<PatternCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternCell {
    pub becomes: Becomes,
    pub look: Look,
}

impl PatternCell {
    const fn relook(&mut self, look: Look) {
        self.look = look;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Becomes {
    Air,
    Block(ReactsTo),
    StandIn(StandInWay),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Across,
    Down,
}

impl Direction {
    #[must_use]
    pub fn advance(self, first: Cell, by: usize) -> Option<Cell> {
        let distance = u16::try_from(by).ok()?;
        Some(match self {
            Self::Across => Pair {
                x: first.x.checked_add(distance)?,
                y: first.y,
            },
            Self::Down => Pair {
                x: first.x,
                y: first.y.checked_add(distance)?,
            },
        })
    }
}
