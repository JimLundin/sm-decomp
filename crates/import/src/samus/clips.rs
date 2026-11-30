use super::pose_fault;
use super::rom_tables::{animation as rom_animation, records::Poses};
use crate::reader::{Refused, Why};
use crate::rom::Lorom;
use crate::samus::rom_tables::records::animation::{
    self, AnimationDelays, AnimationFrame, DelayItem, DelayList, FAST_FALL_FRAME, FAST_FALLS,
    RISING_FRAME, RISINGS, RunPaces, wall_jump_frame,
};
use data::assets::samus::key::{Dress, SpinSprite, Suit};
use data::assets::samus::{map, motion::FigureClip};
use data::pose::PoseId;
use enum_map::EnumMap;
use samus_appearance::{Branch, Clip, Control, Figure, Hold, Instruction, Pace, Paces, Step};
use types::Sprite;

const BRANCH_SPIN: usize = 0x01;
const BRANCH_SPACE_JUMP: usize = 0x0B;
const BRANCH_SCREW_ATTACK: usize = 0x15;

const KICKS: [PoseId; 8] = [
    PoseId(0x19),
    PoseId(0x1A),
    PoseId(0x1B),
    PoseId(0x1C),
    PoseId(0x81),
    PoseId(0x82),
    PoseId(0x83),
    PoseId(0x84),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub id: PoseId,
    pub figure: Figure,
    pub clip: Clip,
    frames: Vec<AnimationFrame>,
}

impl Imported {
    #[must_use]
    pub fn step_of(&self, frame: AnimationFrame) -> Option<Step> {
        step_of(&self.frames, frame)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clips {
    poses: Vec<Imported>,
    paces: Paces,
}

#[derive(Debug)]
pub struct ClipPlace {
    pub figure: Figure,
    pub id: PoseId,
    frames: Vec<AnimationFrame>,
}

impl ClipPlace {
    #[must_use]
    pub fn step_of(&self, frame: AnimationFrame) -> Option<Step> {
        step_of(&self.frames, frame)
    }
}

fn step_of(frames: &[AnimationFrame], frame: AnimationFrame) -> Option<Step> {
    let at = frames.iter().position(|&each| each == frame)?;
    u8::try_from(at).ok().map(Step)
}

#[derive(Debug)]
pub struct ClipPlaces(Vec<ClipPlace>);

impl ClipPlaces {
    #[must_use]
    pub fn of(&self, id: PoseId) -> Option<&ClipPlace> {
        self.0.iter().find(|entry| entry.id == id)
    }

    #[must_use]
    pub fn poses(&self) -> &[ClipPlace] {
        &self.0
    }
}

impl Clips {
    pub fn import(rom: Lorom<'_>, poses: &Poses) -> Result<Self, Refused> {
        let delays = rom_animation::delays(rom, poses)?;
        let paces = rom_animation::paces(rom)?;
        Self::from_lists(&delays, &paces)
    }

    pub(crate) fn from_lists(delays: &AnimationDelays, paces: &RunPaces) -> Result<Self, Refused> {
        let poses = map::MAP
            .iter()
            .map(|entry| {
                let list = delays
                    .of(entry.id)
                    .ok_or_else(|| pose_fault(entry.id, "clip", Why::Unknown))?;
                imported(entry.id, list, delays.contacts())
            })
            .collect::<Result<_, _>>()?;
        let [first, second, third, fourth, boosting] =
            paces.boosted.each_ref().map(|holds| pace(holds));
        let clips = Self {
            poses,
            paces: Paces {
                plain: pace(&paces.plain)?,
                boosted: EnumMap::from_array([first?, second?, third?, fourth?, boosting?]),
            },
        };
        for imported in &clips.poses {
            if imported.figure.pose.action != types::Action::Running {
                continue;
            }
            for (index, instruction) in imported.clip.instructions.iter().enumerate() {
                if matches!(instruction, Instruction::Show(_))
                    && (clips.paces.plain.0.get(index).is_none()
                        || clips
                            .paces
                            .boosted
                            .values()
                            .any(|pace| pace.0.get(index).is_none()))
                {
                    return Err(Refused::new("Samus running pace", Why::Layout));
                }
            }
        }
        Ok(clips)
    }

    pub(crate) fn into_content(self) -> (Vec<FigureClip>, Paces, ClipPlaces) {
        let (figures, frames) = self
            .poses
            .into_iter()
            .map(
                |Imported {
                     id,
                     figure,
                     clip,
                     frames,
                 }| {
                    (
                        FigureClip { figure, clip },
                        ClipPlace { figure, id, frames },
                    )
                },
            )
            .unzip();
        (figures, self.paces, ClipPlaces(frames))
    }

    #[must_use]
    pub fn of(&self, id: PoseId) -> Option<&Imported> {
        self.poses.iter().find(|imported| imported.id == id)
    }

    #[must_use]
    pub fn poses(&self) -> &[Imported] {
        &self.poses
    }

    #[must_use]
    pub const fn paces(&self) -> &Paces {
        &self.paces
    }
}

const fn sprite(dress: Dress) -> Sprite {
    match (dress.spin, dress.suit) {
        (SpinSprite::ScrewAttack, _) => Sprite::ScrewAttack,
        (SpinSprite::SpaceJump, _) => Sprite::SpaceJump,
        (SpinSprite::Plain, Suit::VariaOrGravity) => Sprite::OtherSuit,
        (SpinSprite::Plain, Suit::First) => Sprite::Plain,
    }
}

#[must_use]
pub fn figure_of(id: PoseId) -> Option<Figure> {
    map::shown(id).map(|(pose, dress)| Figure {
        pose,
        sprite: sprite(dress),
    })
}

fn hold(id: PoseId, delay: u8) -> Result<Hold, Refused> {
    Hold::new(delay).ok_or_else(|| pose_fault(id, "clip step", Why::Layout))
}

fn imported(
    id: PoseId,
    list: &DelayList,
    contacts: &[AnimationFrame],
) -> Result<Imported, Refused> {
    use animation::Instruction as I;
    let (frames, items): (Vec<AnimationFrame>, Vec<DelayItem>) = list.steps().unzip();
    let step_at = |at: Option<usize>| -> Result<Step, Refused> {
        let frame = at.and_then(|at| u16::try_from(at).ok());
        let step = frames.iter().position(|each| Some(each.0) == frame);
        step.and_then(|step| u8::try_from(step).ok())
            .map(Step)
            .ok_or_else(|| pose_fault(id, "clip step", Why::Layout))
    };
    let instructions = frames
        .iter()
        .zip(&items)
        .map(|(&frame, &item)| {
            let at = usize::from(frame.0);
            let instruction = match item {
                DelayItem::Delay(delay) => return Ok(Instruction::Show(hold(id, delay)?)),
                DelayItem::Instruction(instruction) => instruction,
            };
            Ok(Instruction::Control(match instruction {
                I::NoOp(_) => Control::Rest,
                I::LoopIfHealthy => Control::Breathe,
                I::AutoJumpTransition(_) => Control::EndUnlessJump,
                I::Transition(_)
                | I::BySpeed(_)
                | I::ByItems { .. }
                | I::ByItemsAndSpeed { .. } => Control::End,
                I::WallJump => Control::Branch(Branch {
                    spin: step_at(at.checked_add(BRANCH_SPIN))?,
                    space_jump: step_at(at.checked_add(BRANCH_SPACE_JUMP))?,
                    screw_attack: step_at(at.checked_add(BRANCH_SCREW_ATTACK))?,
                }),
                I::GoBack(back) => Control::Again(step_at(at.checked_sub(usize::from(back)))?),
                I::Loop => Control::Again(Step::FIRST),
                I::DrainedFalling => return Err(pose_fault(id, "clip step", Why::Layout)),
            }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_instructions(id, &instructions)?;
    let [kick, fast_fall, rising] = marks(id);
    let mark = |frame: Option<AnimationFrame>| {
        frame
            .map(|frame| step_at(Some(usize::from(frame.0))))
            .transpose()
    };
    let figure = figure_of(id).ok_or_else(|| pose_fault(id, "clip", Why::Unknown))?;
    Ok(Imported {
        id,
        figure,
        clip: Clip {
            instructions,
            kick: mark(kick)?,
            fast_fall: mark(fast_fall)?,
            rising: mark(rising)?,
            contacts: if figure.pose.action == types::Action::Running {
                contacts
                    .iter()
                    .map(|frame| mark(Some(*frame)))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .flatten()
                    .collect()
            } else {
                std::collections::BTreeSet::new()
            },
        },
        frames,
    })
}

fn validate_instructions(id: PoseId, instructions: &[Instruction]) -> Result<(), Refused> {
    let shown = |step: Step| {
        matches!(
            instructions.get(usize::from(step.0)),
            Some(Instruction::Show(_))
        )
    };
    for (index, instruction) in instructions.iter().enumerate() {
        let valid = match instruction {
            Instruction::Show(_) => index.saturating_add(1) < instructions.len(),
            Instruction::Control(Control::Again(step)) => shown(*step),
            Instruction::Control(Control::Branch(branch)) => {
                [branch.spin, branch.space_jump, branch.screw_attack]
                    .into_iter()
                    .all(shown)
            }
            Instruction::Control(Control::Rest | Control::Breathe) => {
                matches!(
                    instructions.get(index.saturating_add(1)),
                    Some(Instruction::Show(_))
                )
            }
            Instruction::Control(Control::End | Control::EndUnlessJump) => true,
        };
        if !valid {
            return Err(pose_fault(id, "clip step", Why::Layout));
        }
    }
    Ok(())
}

fn marks(id: PoseId) -> [Option<AnimationFrame>; 3] {
    let at = |poses: &[PoseId], frame| poses.contains(&id).then_some(frame);
    [
        at(&KICKS, wall_jump_frame(id)),
        at(&FAST_FALLS, FAST_FALL_FRAME),
        at(&RISINGS, RISING_FRAME),
    ]
}

fn pace(delays: &[u8]) -> Result<Pace, Refused> {
    delays
        .iter()
        .map(|&delay| {
            Hold::new(delay).ok_or_else(|| Refused::new("Samus running pace", Why::Range))
        })
        .collect::<Result<_, _>>()
        .map(Pace)
}
