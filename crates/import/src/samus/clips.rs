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
use player::appearance::{
    AppearanceProgram, BoostStage, Branch, Clip, ClipMarks, Control, Figure, Hold, MountedFrame,
    Pace, Paces, Step,
};
use std::collections::BTreeSet;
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
    let Projection { figures, poses } = map::MAP.into_iter().try_fold(
        Projection {
            figures: Vec::with_capacity(map::MAP.len()),
            poses: Vec::with_capacity(map::MAP.len()),
        },
        |done, entry| project_pose(tables, &authored, raw, entry).map(|pose| done.with(pose)),
    )?;
    let clips = data::assets::samus::body::Clips::new(figures, authored)
        .map_err(|_| Refused::new("duplicate Samus figure", Why::Layout))?;
    Ok(ProjectedClips {
        clips,
        positions: Clips { poses },
    })
}

struct Projection {
    figures: Vec<FigureClip>,
    poses: Vec<Imported>,
}

struct ProjectedPose {
    figure: FigureClip,
    imported: Imported,
}

impl Projection {
    fn with(mut self, pose: ProjectedPose) -> Self {
        self.figures.push(pose.figure);
        self.poses.push(pose.imported);
        self
    }
}

fn missing_clip(id: PoseId) -> Refused {
    pose_fault(id, "clip", Why::Unknown)
}

fn project_pose(
    tables: &Tables,
    authored: &Paces,
    raw: &SamusAssets,
    entry: map::Entry,
) -> Result<ProjectedPose, Refused> {
    let id = entry.id;
    let figure = entry.figure();
    let list = tables.delays.of(id).ok_or_else(|| missing_clip(id))?;
    let ClipFrames { mut clip, frames } = imported(entry, list, tables.delays.contacts())?;
    clip.admission(figure, authored)
        .map_err(|_| pose_fault(id, "clip program", Why::Layout))?;
    let art = raw.clip(figure).ok_or_else(|| missing_clip(id))?;
    for (step, frame) in (0..=u8::MAX).zip(&frames) {
        let picture = art
            .frames
            .get(frame.index())
            .ok_or_else(|| missing_clip(id))?;
        let mounted = MountedFrame {
            picture: Some(
                body::step_picture(&raw.sheet, raw.chest, picture)
                    .ok_or_else(|| pose_fault(id, "body art", Why::Range))?,
            ),
            tiles: picture.tiles,
        };
        clip.mount_frame(Step(step), mounted)
            .map_err(|_| missing_clip(id))?;
    }
    Ok(ProjectedPose {
        figure: FigureClip { figure, clip },
        imported: Imported { id, figure, frames },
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
    let id = entry.id;
    let frames: Vec<AnimationFrame> = list.steps().map(|step| step.frame).collect();
    let rows = list
        .steps()
        .map(|step| clip_row(id, &frames, step.frame, step.item))
        .collect::<Result<Vec<program::Step<AppearanceProgram>>, Refused>>()?;
    let FrameMarks {
        kick,
        fast_fall,
        rising,
    } = marks(id);
    let active_contacts = if entry.key.action == player::pose::Action::Running {
        contacts
            .iter()
            .map(|&frame| step_at(&frames, id, Some(frame)))
            .collect::<Result<BTreeSet<Step>, Refused>>()?
    } else {
        BTreeSet::new()
    };
    let marks = ClipMarks {
        kick: mark_step(&frames, id, kick)?,
        fast_fall: mark_step(&frames, id, fast_fall)?,
        rising: mark_step(&frames, id, rising)?,
        contacts: active_contacts,
    };
    let clip = Clip::new(Program(rows), marks);
    Ok(ClipFrames { clip, frames })
}

fn step_at(
    frames: &[AnimationFrame],
    id: PoseId,
    requested: Option<AnimationFrame>,
) -> Result<Step, Refused> {
    requested
        .and_then(|frame| step_in(frames, frame))
        .ok_or_else(|| pose_fault(id, "clip step", Why::Layout))
}

fn mark_step(
    frames: &[AnimationFrame],
    id: PoseId,
    frame: Option<AnimationFrame>,
) -> Result<Option<Step>, Refused> {
    frame
        .map(|current| step_at(frames, id, Some(current)))
        .transpose()
}

fn clip_row(
    id: PoseId,
    frames: &[AnimationFrame],
    frame: AnimationFrame,
    item: DelayItem,
) -> Result<program::Step<AppearanceProgram>, Refused> {
    match item {
        DelayItem::Delay(delay) => Ok(AppearanceProgram::show(hold(id, delay)?, None)),
        DelayItem::Instruction(instruction) => {
            control(id, frames, frame, instruction).map(program::Step::Family)
        }
    }
}

fn control(
    id: PoseId,
    frames: &[AnimationFrame],
    frame: AnimationFrame,
    instruction: animation::Instruction,
) -> Result<Control, Refused> {
    use animation::Instruction;
    match instruction {
        Instruction::NoOp(_) => Ok(Control::Rest),
        Instruction::LoopIfHealthy => Ok(Control::Breathe),
        Instruction::AutoJumpTransition(_) => Ok(Control::EndUnlessJump),
        Instruction::Transition(_)
        | Instruction::BySpeed(_)
        | Instruction::ByItems { .. }
        | Instruction::ItemsThenSpeed { .. } => Ok(Control::End),
        Instruction::WallJump => Ok(Control::Branch(Branch {
            spin: step_at(frames, id, frame.following(BRANCH_SPIN))?,
            space_jump: step_at(frames, id, frame.following(BRANCH_SPACE_JUMP))?,
            screw_attack: step_at(frames, id, frame.following(BRANCH_SCREW_ATTACK))?,
        })),
        Instruction::GoBack(back) => Ok(Control::Again(step_at(
            frames,
            id,
            frame.preceding(usize::from(back)),
        )?)),
        Instruction::Loop => Ok(Control::Again(Step::FIRST)),
        Instruction::DrainedFalling => Err(pose_fault(id, "clip step", Why::Layout)),
    }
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
    let boosted: enum_map::EnumMap<BoostStage, Pace> =
        enum_map::EnumMap::from_array([first?, second?, third?, fourth?, boosting?]);
    Ok(Paces { plain, boosted })
}

fn pace_hold(delay: u8) -> Result<Hold, Refused> {
    Hold::new(delay).ok_or_else(|| Refused::new("Samus running pace", Why::Range))
}

fn pace(delays: &[u8]) -> Result<Pace, Refused> {
    Result::from_iter(delays.iter().map(|&delay| pace_hold(delay))).map(Pace)
}
