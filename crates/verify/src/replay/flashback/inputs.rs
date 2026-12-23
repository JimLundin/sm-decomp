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

#[derive(Clone, Copy)]
enum Permission {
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
    pub(crate) const fn takes_turn(self) -> bool {
        matches!(self.permission, Permission::Actor)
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
        if super::super::played::platform::finished(current)
            || word(current, 0x1a57) == 0
            || word(current, 0x1f51) != 0xb250
        {
            return Err(data_failure(Some(cut), "flashback interrupted setup"));
        }
        return Ok(Timing {
            permission: Permission::Start,
            finished: CutEnd::Unfinished,
        });
    }
    let actor = word(current, CINEMATIC_FRAME) != word(previous, CINEMATIC_FRAME);
    let finished = super::super::played::platform::finished(current);
    if finished != (word(current, FRAME_COUNT) != word(previous, FRAME_COUNT))
        || (!finished && actor && word(current, 0x1b5d) == word(previous, 0x1b5d))
    {
        return Err(data_failure(Some(cut), "flashback actor phase alignment"));
    }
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

#[derive(Clone, Copy)]
pub(crate) struct ActorTurn<'a> {
    pub previous: &'a FrameRecord,
    pub current: &'a FrameRecord,
}

struct RecordedCut {
    input: Input,
    reached: Option<Reached>,
}

pub(crate) struct Inputs {
    background_y: RoomBackgroundY,
    tape: CutTape<RecordedCut>,
}

impl Inputs {
    pub(crate) fn new(handoff: &FrameRecord, first: u64) -> Result<Self, Outcome> {
        if handoff.wram.len() != 0x2_0000
            || super::super::played::intro::waiting_room(&handoff.wram)?
                != Some(game::production::played::intro_rooms::Start::Fight)
            || word(handoff, 0x008f) == 0
        {
            return Err(data_failure(Some(first), "flashback start press"));
        }
        Ok(Self {
            background_y: RoomBackgroundY(word(handoff, 0x1997).cast_signed()),
            tape: CutTape::new(first, Vec::new()),
        })
    }

    pub(super) fn read(
        &mut self,
        records: ActorTurn<'_>,
        timing: Timing,
        (cut, reached): (u64, Option<Reached>),
    ) -> Result<(), Outcome> {
        let ActorTurn { previous, current } = records;
        let work = match timing.permission {
            Permission::Start => Work::Start(self.background_y),
            Permission::Actor => Work::Turn {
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
                    shots: missiles(previous, current, cut)?,
                },
            },
            Permission::Held => Work::Held,
        };
        let camera = match timing.finished {
            CutEnd::Finished => Some(Pair {
                x: Wrapping(word(current, 0x0911)),
                y: Wrapping(word(current, 0x0915)),
            }),
            CutEnd::Unfinished => None,
        };
        self.tape.push(RecordedCut {
            input: Input { work, camera },
            reached,
        });
        Ok(())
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
            Work::Start(y) => Phase::Start(*y),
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

fn centre(record: &FrameRecord, slot: usize) -> u32 {
    (u32::from(word(record, SHOT_X.saturating_add(slot))) << 16)
        | u32::from(word(record, SHOT_SUB_X.saturating_add(slot)))
}

struct MissileMotion {
    x: u32,
    velocity: i32,
}

fn missiles(
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
) -> Result<Vec<ShotCandidate>, Outcome> {
    let bad = || data_failure(Some(cut), "flashback missile candidate alignment");
    let debit = word(previous, MISSILES)
        .checked_sub(word(current, MISSILES))
        .ok_or_else(bad)?;
    let born = match debit {
        0 => None,
        1 if word(previous, SAMUS_POSE) == 2 => Some(
            (0..5_u8)
                .find(|&slot| {
                    word(
                        previous,
                        SHOT_DAMAGE.saturating_add(usize::from(slot).saturating_mul(2)),
                    ) == 0
                })
                .ok_or_else(bad)?,
        ),
        _ => return Err(bad()),
    };
    let mut shots = Vec::new();
    for id in (0..5_u8).rev() {
        let slot = usize::from(id).saturating_mul(2);
        let candidate = if born == Some(id) {
            Some(MissileMotion {
                x: u32::from(word(previous, SAMUS_X).wrapping_sub(11)) << 16,
                velocity: -256,
            })
        } else {
            earlier_missile(previous, slot, cut)?
        };
        let Some(MissileMotion { x, velocity }) = candidate else {
            continue;
        };
        let next_x = x.wrapping_add_signed(velocity << 8);
        if next_x != centre(current, slot) {
            return Err(bad());
        }
        let [_, _, lo, hi] = next_x.to_le_bytes();
        shots.push(ShotCandidate {
            id: ShotId(id),
            kind: ShotKind::Missile,
            x: Wrapping(u16::from_le_bytes([lo, hi])),
        });
    }
    Ok(shots)
}

fn earlier_missile(
    record: &FrameRecord,
    slot: usize,
    cut: u64,
) -> Result<Option<MissileMotion>, Outcome> {
    if word(record, SHOT_TYPE.saturating_add(slot)) & SHOT_KIND != MISSILE {
        return Ok(None);
    }
    if word(record, SHOT_HEADING.saturating_add(slot)) & 15 != 7 {
        return Err(data_failure(
            Some(cut),
            "flashback missile candidate alignment",
        ));
    }
    let velocity = word(record, SHOT_VELOCITY.saturating_add(slot)).cast_signed();
    Ok(Some(MissileMotion {
        x: centre(record, slot),
        velocity: i32::from(velocity).wrapping_sub(80),
    }))
}
