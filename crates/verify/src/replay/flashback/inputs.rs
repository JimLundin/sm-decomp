use super::{colours::Reached, data_failure, word};
use crate::replay::{readers::CutTape, result::Outcome};
use core::num::Wrapping;
use game::production::{
    Production, ProductionOutputs, SceneFrame,
    played::flashback::{
        Cut, EncounterTurn, Phase, ReturnDissolve, RoomBackgroundY, RoomPlay, ShotCandidate,
        ShotId, ShotKind,
    },
};
use oracle_record::FrameRecord;
use scenes::cut::CutEnd;
use types::{Pair, Parity, Px};

pub(crate) const CINEMATIC_FRAME: usize = 0x1a51;
const FRAME_COUNT: usize = 0x05b6;
const RETURN_DISSOLVE: usize = 0x1a4b;
const MISSILES: usize = 0x09c6;
const SAMUS_X: usize = 0x0af6;
const SAMUS_POSE: usize = 0x0a1c;
const SHOT_TYPE: usize = 0x0c18;
const SHOT_KIND: u16 = 0x0fff;
const SHOT_X: usize = 0x0b64;
const SHOT_SUB_X: usize = 0x0b8c;
const SHOT_VELOCITY: usize = 0x0bdc;
const SHOT_HEADING: usize = 0x0c04;
const SHOT_DAMAGE: usize = 0x0c2c;
const MISSILE: u16 = 0x0100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Permission {
    Start,
    Actor,
    Held,
}

#[derive(Clone, Copy)]
pub(crate) struct Timing {
    permission: Permission,
    finished: CutEnd,
}

impl Timing {
    pub(crate) const fn permission(self) -> Permission {
        self.permission
    }

    pub(crate) const fn is_actor_turn(self) -> bool {
        matches!(self.permission(), Permission::Actor)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutPhase {
    Setup,
    Ongoing,
}

pub(crate) fn timing(
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
    phase: CutPhase,
) -> Result<Timing, Outcome> {
    if phase == CutPhase::Setup {
        setup_timing(current, cut)
    } else {
        running_timing(previous, current, cut)
    }
}

fn setup_timing(current: &FrameRecord, cut: u64) -> Result<Timing, Outcome> {
    if super::super::played::platform::is_finished(current)
        || word(current, 0x1a57) == 0
        || word(current, 0x1f51) != 0xb250
    {
        Err(data_failure(Some(cut), "flashback interrupted setup"))
    } else {
        Ok(Timing {
            permission: Permission::Start,
            finished: CutEnd::Unfinished,
        })
    }
}

fn running_timing(
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
) -> Result<Timing, Outcome> {
    let actor = word(current, CINEMATIC_FRAME) != word(previous, CINEMATIC_FRAME);
    let finished = super::super::played::platform::is_finished(current);
    if finished != (word(current, FRAME_COUNT) != word(previous, FRAME_COUNT))
        || (!finished && actor && word(current, 0x1b5d) == word(previous, 0x1b5d))
    {
        Err(data_failure(Some(cut), "flashback actor phase alignment"))
    } else {
        Ok(Timing {
            permission: if actor {
                Permission::Actor
            } else {
                Permission::Held
            },
            finished: if finished {
                CutEnd::Finished
            } else {
                CutEnd::Unfinished
            },
        })
    }
}

enum Work {
    Start(RoomBackgroundY),
    Turn {
        parity: Parity,
        dissolve: ReturnDissolve,
        play: RoomPlay,
    },
    Held,
}

struct Input {
    work: Work,
    camera: Option<Pair<Px>>,
}

pub(super) struct CutReading {
    pub cut: u64,
    pub timing: Timing,
    pub reached: Option<Reached>,
}

struct RecordedCut {
    input: Input,
    reached: Option<Reached>,
}

pub(crate) struct Inputs {
    background_y: RoomBackgroundY,
    last_actor: Option<MissileHistory>,
    tape: CutTape<RecordedCut>,
}

impl Inputs {
    pub(crate) fn new(handoff: &FrameRecord, first: u64) -> Result<Self, Outcome> {
        if handoff.wram.len() != 0x2_0000
            || super::super::played::intro::waiting_room(&handoff.wram)?
                != Some(game::production::played::intro_rooms::Start::Fight)
            || word(handoff, 0x008f) == 0
        {
            Err(data_failure(Some(first), "flashback start press"))
        } else {
            Ok(Self {
                background_y: RoomBackgroundY(word(handoff, 0x1997).cast_signed()),
                last_actor: None,
                tape: CutTape::new(first, Vec::new()),
            })
        }
    }

    pub(super) fn read(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
        CutReading {
            cut,
            timing,
            reached,
        }: CutReading,
    ) -> Result<(), Outcome> {
        let work = match timing.permission {
            Permission::Start => Work::Start(self.background_y),
            Permission::Actor => self.turn(previous, current, cut)?,
            Permission::Held => Work::Held,
        };
        let camera = finished_camera(timing.finished, current);
        self.tape.push(RecordedCut {
            input: Input { work, camera },
            reached,
        });
        if timing.is_actor_turn() {
            self.last_actor = Some(MissileHistory::read(current));
        }
        Ok(())
    }

    fn turn(
        &self,
        previous: &FrameRecord,
        current: &FrameRecord,
        cut: u64,
    ) -> Result<Work, Outcome> {
        Ok(Work::Turn {
            parity: if word(current, CINEMATIC_FRAME) & 1 == 0 {
                Parity::Even
            } else {
                Parity::Odd
            },
            dissolve: if word(current, RETURN_DISSOLVE) == 0 {
                ReturnDissolve::ReachesZero
            } else {
                ReturnDissolve::Continuing
            },
            play: RoomPlay {
                samus_x: Wrapping(word(current, SAMUS_X)),
                shots: match &self.last_actor {
                    Some(history) => missiles(history, current, cut)?,
                    None => missiles(&MissileHistory::read(previous), current, cut)?,
                },
            },
        })
    }

    pub(super) fn reached_colours(&self, cut: u64) -> Result<Option<Reached>, Outcome> {
        Ok(self.tape.at(cut)?.reached)
    }

    pub(crate) fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        let input = &self.tape.at(cut)?.input;
        let phase = match &input.work {
            &Work::Start(y) => Phase::Start(y),
            Work::Held => Phase::Held,
            Work::Turn {
                parity,
                dissolve,
                play,
            } => Phase::Turn(EncounterTurn {
                parity: *parity,
                dissolve: *dissolve,
                play,
            }),
        };
        production
            .advance(
                SceneFrame::Flashback(Cut {
                    phase,
                    drawing: input.camera,
                })
                .into(),
            )
            .map_err(|fault| super::super::production_failure(cut, fault))
    }
}

fn finished_camera(finished: CutEnd, current: &FrameRecord) -> Option<Pair<Px>> {
    match finished {
        CutEnd::Finished => Some(Pair {
            x: Wrapping(word(current, 0x0911)),
            y: Wrapping(word(current, 0x0915)),
        }),
        CutEnd::Unfinished => None,
    }
}

fn centre(record: &FrameRecord, slot: usize) -> u32 {
    (u32::from(word(record, SHOT_X.saturating_add(slot))) << 16)
        | u32::from(word(record, SHOT_SUB_X.saturating_add(slot)))
}

struct MissileMotion {
    id: ShotId,
    x: u32,
    velocity: i32,
}

enum RecordedMotion {
    Other,
    Misaligned,
    Flight { x: u32, velocity: i32 },
}

struct RecordedMissile {
    id: ShotId,
    damage: u16,
    motion: RecordedMotion,
}

impl RecordedMissile {
    fn read(record: &FrameRecord, id: ShotId) -> Self {
        let ShotId(number) = id;
        let slot = usize::from(number).saturating_mul(2);
        let damage = word(record, SHOT_DAMAGE.saturating_add(slot));
        let kind = word(record, SHOT_TYPE.saturating_add(slot)) & SHOT_KIND;
        let motion = match kind {
            MISSILE => missile_motion(record, slot),
            _ => RecordedMotion::Other,
        };
        Self { id, damage, motion }
    }

    fn motion(&self, cut: u64) -> Result<Option<MissileMotion>, Outcome> {
        match self.motion {
            RecordedMotion::Other => Ok(None),
            RecordedMotion::Misaligned => Err(data_failure(
                Some(cut),
                "flashback missile candidate alignment",
            )),
            RecordedMotion::Flight { x, velocity } => Ok(Some(MissileMotion {
                id: self.id,
                x,
                velocity,
            })),
        }
    }
}

fn missile_motion(record: &FrameRecord, slot: usize) -> RecordedMotion {
    match word(record, SHOT_HEADING.saturating_add(slot)) & 15 {
        7 => {
            let velocity = word(record, SHOT_VELOCITY.saturating_add(slot)).cast_signed();
            RecordedMotion::Flight {
                x: centre(record, slot),
                velocity: i32::from(velocity).wrapping_sub(80),
            }
        }
        _ => RecordedMotion::Misaligned,
    }
}

const SHOTS: [ShotId; 5] = [ShotId(0), ShotId(1), ShotId(2), ShotId(3), ShotId(4)];

struct MissileHistory {
    stock: u16,
    pose: u16,
    x: u16,
    shots: [RecordedMissile; 5],
}

impl MissileHistory {
    fn read(record: &FrameRecord) -> Self {
        Self {
            stock: word(record, MISSILES),
            pose: word(record, SAMUS_POSE),
            x: word(record, SAMUS_X),
            shots: SHOTS.map(|id| RecordedMissile::read(record, id)),
        }
    }
}

fn missiles(
    history: &MissileHistory,
    current: &FrameRecord,
    cut: u64,
) -> Result<Vec<ShotCandidate>, Outcome> {
    let bad = || data_failure(Some(cut), "flashback missile candidate alignment");
    let debit = history
        .stock
        .checked_sub(word(current, MISSILES))
        .ok_or_else(bad)?;
    let born = match (debit, history.pose) {
        (0, _) => Ok(None),
        (1, 2) => history
            .shots
            .iter()
            .find(|shot| shot.damage == 0)
            .map(|shot| Some(shot.id))
            .ok_or_else(bad),
        _ => Err(bad()),
    }?;
    history
        .shots
        .iter()
        .rev()
        .filter_map(|prior| prior_motion(prior, born, history.x, cut).transpose())
        .map(|motion| motion.and_then(|flight| advanced_shot(flight, current, cut)))
        .collect()
}

fn prior_motion(
    prior: &RecordedMissile,
    born: Option<ShotId>,
    launch_x: u16,
    cut: u64,
) -> Result<Option<MissileMotion>, Outcome> {
    if born == Some(prior.id) {
        Ok(Some(MissileMotion {
            id: prior.id,
            x: u32::from(launch_x.wrapping_sub(11)) << 16,
            velocity: -256,
        }))
    } else {
        prior.motion(cut)
    }
}

fn advanced_shot(
    MissileMotion { id, x, velocity }: MissileMotion,
    current: &FrameRecord,
    cut: u64,
) -> Result<ShotCandidate, Outcome> {
    let next_x = x.wrapping_add_signed(velocity << 8);
    let ShotId(number) = id;
    let slot = usize::from(number).saturating_mul(2);
    if next_x == centre(current, slot) {
        let [_, _, lo, hi] = next_x.to_le_bytes();
        Ok(ShotCandidate {
            id,
            kind: ShotKind::Missile,
            x: Wrapping(u16::from_le_bytes([lo, hi])),
        })
    } else {
        Err(data_failure(
            Some(cut),
            "flashback missile candidate alignment",
        ))
    }
}
