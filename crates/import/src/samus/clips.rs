use super::pose_fault;
use super::{ProjectedClips, Tables, body};
use crate::reader::{Refused, Why};
use crate::samus::rom_tables::records::animation::{
    self, AnimationFrame, DelayItem, DelayList, FAST_FALL_FRAME, FAST_FALLS, RISING_FRAME, RISINGS,
    RunPaces, wall_jump_frame,
};
use data::assets::samus::body::FigureClip;
use data::assets::samus::{SamusAssets, map};
use data::pose::PoseId;
use enum_map::enum_map;
use player::appearance::{
    AppearanceProgram, BoostStage, Branch, Clip, ClipMarks, Control, Figure, Hold, MountedFrame,
    Pace, Paces, Step,
};
use types::program::{self, Program};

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
    frames: Vec<AnimationFrame>,
}

impl Imported {
    #[must_use]
    pub fn step_of(&self, frame: AnimationFrame) -> Option<Step> {
        step_in(&self.frames, frame)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clips {
    poses: Vec<Imported>,
}

impl Clips {
    #[must_use]
    pub fn of(&self, id: PoseId) -> Option<&Imported> {
        self.poses.iter().find(|imported| imported.id == id)
    }

    #[must_use]
    pub fn poses(&self) -> &[Imported] {
        &self.poses
    }
}

pub(super) fn project(
    tables: &Tables,
    paces: &RunPaces,
    raw: &SamusAssets,
) -> Result<ProjectedClips, Refused> {
    let authored = imported_paces(paces)?;
    let mut poses = Vec::with_capacity(map::MAP.len());
    let mut figures = Vec::with_capacity(map::MAP.len());
    for entry in map::MAP {
        let id = entry.id;
        let figure = entry.figure();
        let missing = || pose_fault(id, "clip", Why::Unknown);
        let list = tables.delays.of(id).ok_or_else(missing)?;
        let ClipFrames { mut clip, frames } = imported(entry, list, tables.delays.contacts())?;
        if !clip.admits(figure, &authored) {
            return Err(pose_fault(id, "clip program", Why::Layout));
        }
        let art = raw.clip(figure).ok_or_else(missing)?;
        for (step, frame) in (0..=u8::MAX).zip(&frames) {
            let picture = art.frames.get(frame.index()).ok_or_else(missing)?;
            let mounted = MountedFrame {
                picture: body::step_picture(&raw.sheet, raw.chest, picture),
                tiles: picture.tiles,
            };
            clip.mount_frame(Step(step), mounted)
                .map_err(|_| missing())?;
        }
        figures.push(FigureClip { figure, clip });
        poses.push(Imported { id, figure, frames });
    }
    let clips = data::assets::samus::body::Clips::new(figures, authored)
        .map_err(|_| Refused::new("duplicate Samus figure", Why::Layout))?;
    Ok(ProjectedClips {
        clips,
        positions: Clips { poses },
    })
}

fn hold(id: PoseId, delay: u8) -> Result<Hold, Refused> {
    Hold::new(delay).ok_or_else(|| pose_fault(id, "clip step", Why::Layout))
}

struct ClipFrames {
    clip: Clip,
    frames: Vec<AnimationFrame>,
}

impl AnimationFrame {
    fn index(self) -> usize {
        let Self(index) = self;
        usize::from(index)
    }

    fn following(self, offset: usize) -> Option<Self> {
        let index = self.index().checked_add(offset)?;
        u16::try_from(index).ok().map(Self)
    }

    fn preceding(self, offset: usize) -> Option<Self> {
        let index = self.index().checked_sub(offset)?;
        u16::try_from(index).ok().map(Self)
    }
}

fn step_in(frames: &[AnimationFrame], frame: AnimationFrame) -> Option<Step> {
    let at = frames.iter().position(|&each| each == frame)?;
    u8::try_from(at).ok().map(Step)
}

fn imported(
    entry: map::Entry,
    list: &DelayList,
    contacts: &[AnimationFrame],
) -> Result<ClipFrames, Refused> {
    use animation::Instruction;
    let id = entry.id;
    let frames: Vec<AnimationFrame> = list.steps().map(|(frame, _)| frame).collect();
    let step_at = |requested: Option<AnimationFrame>| -> Result<Step, Refused> {
        requested
            .and_then(|frame| step_in(&frames, frame))
            .ok_or_else(|| pose_fault(id, "clip step", Why::Layout))
    };

    let rows = list
        .steps()
        .map(|(frame, item)| {
            let instruction = match item {
                DelayItem::Delay(delay) => {
                    return Ok(AppearanceProgram::show(hold(id, delay)?, None));
                }
                DelayItem::Instruction(instruction) => instruction,
            };
            Ok(program::Step::Family(match instruction {
                Instruction::NoOp(_) => Control::Rest,
                Instruction::LoopIfHealthy => Control::Breathe,
                Instruction::AutoJumpTransition(_) => Control::EndUnlessJump,
                Instruction::Transition(_)
                | Instruction::BySpeed(_)
                | Instruction::ByItems { .. }
                | Instruction::ByItemsAndSpeed { .. } => Control::End,
                Instruction::WallJump => Control::Branch(Branch {
                    spin: step_at(frame.following(BRANCH_SPIN))?,
                    space_jump: step_at(frame.following(BRANCH_SPACE_JUMP))?,
                    screw_attack: step_at(frame.following(BRANCH_SCREW_ATTACK))?,
                }),
                Instruction::GoBack(back) => {
                    Control::Again(step_at(frame.preceding(usize::from(back)))?)
                }
                Instruction::Loop => Control::Again(Step::FIRST),
                Instruction::DrainedFalling => {
                    return Err(pose_fault(id, "clip step", Why::Layout));
                }
            }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let FrameMarks {
        kick,
        fast_fall,
        rising,
    } = marks(id);
    let mark =
        |frame: Option<AnimationFrame>| frame.map(|current| step_at(Some(current))).transpose();
    let active_contacts = if entry.key.action == player::pose::Action::Running {
        contacts
            .iter()
            .map(|&frame| step_at(Some(frame)))
            .collect::<Result<_, _>>()?
    } else {
        std::collections::BTreeSet::new()
    };
    let marks = ClipMarks {
        kick: mark(kick)?,
        fast_fall: mark(fast_fall)?,
        rising: mark(rising)?,
        contacts: active_contacts,
    };
    let clip = Clip::new(Program(rows), marks);
    Ok(ClipFrames { clip, frames })
}

struct FrameMarks {
    kick: Option<AnimationFrame>,
    fast_fall: Option<AnimationFrame>,
    rising: Option<AnimationFrame>,
}

fn marks(id: PoseId) -> FrameMarks {
    let at = |poses: &[PoseId], frame| {
        if poses.contains(&id) {
            Some(frame)
        } else {
            None
        }
    };
    FrameMarks {
        kick: at(&KICKS, wall_jump_frame(id)),
        fast_fall: at(&FAST_FALLS, FAST_FALL_FRAME),
        rising: at(&RISINGS, RISING_FRAME),
    }
}

fn imported_paces(paces: &RunPaces) -> Result<Paces, Refused> {
    let [first, second, third, fourth, boosting] =
        paces.boosted.each_ref().map(|holds| pace(holds));
    let plain = pace(&paces.plain)?;
    let Pace(mut stage_zero) = first?;
    let Pace(mut stage_one) = second?;
    let Pace(mut stage_two) = third?;
    let Pace(mut stage_three) = fourth?;
    let Pace(mut full_boost) = boosting?;
    let boosted = enum_map! {
        BoostStage::Stage0 => Pace(core::mem::take(&mut stage_zero)),
        BoostStage::Stage1 => Pace(core::mem::take(&mut stage_one)),
        BoostStage::Stage2 => Pace(core::mem::take(&mut stage_two)),
        BoostStage::Stage3 => Pace(core::mem::take(&mut stage_three)),
        BoostStage::Boosting => Pace(core::mem::take(&mut full_boost)),
    };
    Ok(Paces { plain, boosted })
}

fn pace(delays: &[u8]) -> Result<Pace, Refused> {
    Result::from_iter(delays.iter().map(|&delay| {
        Hold::new(delay).ok_or_else(|| Refused::new("Samus running pace", Why::Range))
    }))
    .map(Pace)
}
