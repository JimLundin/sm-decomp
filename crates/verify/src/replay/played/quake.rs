use super::platform::finished;
use super::word;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::source::{self, WramByte, WramWord};
use effects::quake::{
    Effects, Offset, QuakeDirection, QuakeKind, QuakeReach, QuakeSize, Shake, State,
};
use game::production::played;
use oracle_record::FrameRecord;

const KIND: WramWord = WramWord {
    name: "earthquake_type",
    offset: 0x183E,
};
const REMAINING: WramWord = WramWord {
    name: "earthquake_timer",
    offset: 0x1840,
};
const PHASE: WramWord = WramWord {
    name: "earthquake_phase",
    offset: 0x1842,
};

const REACH_STEP: u16 = 9;
const SIZE_STEP: u16 = 3;
const KINDS: u16 = 36;
const REACHES_ACTORS: u16 = 0x12;

const PLAY_FADING_IN: u16 = 7;
const PLAY: u16 = 8;

const ASKED: u16 = 2;

const HELD: u8 = 1;

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.into(),
    }
}

fn signed(wram: &[u8], at: WramWord) -> Result<i16, Outcome> {
    Ok(word(wram, at)?.cast_signed())
}

fn byte(wram: &[u8], at: WramByte) -> Result<u8, Outcome> {
    at.read(wram)
        .map_err(|_| crate::replay::data_failure(None, at.name))
}

pub(crate) fn seed(wram: &[u8]) -> Result<State, Outcome> {
    let phase = effects::quake::QuakePhase(word(wram, PHASE)?);
    let shake = match core::num::NonZeroU16::new(word(wram, REMAINING)?) {
        None => None,
        Some(remaining) => Some(Shake {
            kind: kind(word(wram, KIND)?)?,
            remaining,
        }),
    };
    Ok(State { phase, shake })
}

fn kind(code: u16) -> Result<QuakeKind, Outcome> {
    if code >= KINDS {
        return Err(unsupported("played quake kind outside the 36"));
    }
    let reach = match code / REACH_STEP {
        0 => QuakeReach::Front,
        1 => QuakeReach::Scenery,
        2 => QuakeReach::Whole,
        _ => QuakeReach::Back,
    };
    let direction = match code % SIZE_STEP {
        0 => QuakeDirection::Sideways,
        1 => QuakeDirection::UpAndDown,
        _ => QuakeDirection::Diagonal,
    };
    let pixels = match code % REACH_STEP / SIZE_STEP {
        0 => 1,
        1 => 2,
        _ => 3,
    };
    let size = QuakeSize::new(pixels)
        .ok_or_else(|| crate::replay::data_failure(None, "played quake size"))?;
    Ok(QuakeKind {
        reach,
        size,
        direction,
    })
}

fn updated(previous: &FrameRecord, current: &FrameRecord) -> Result<bool, Outcome> {
    let state = word(&previous.wram, source::GAME_STATE)?;
    Ok(finished(previous) && finished(current) && matches!(state, PLAY_FADING_IN | PLAY))
}

#[derive(Clone, Copy)]
pub(crate) enum FrontLayer {
    Quake,
    Flyby,
}

impl FrontLayer {
    pub(crate) const fn for_outputs(outputs: &played::Outputs) -> Self {
        if matches!(&outputs.station.ridley, Some(run) if run.getaway.is_some()) {
            Self::Flyby
        } else {
            Self::Quake
        }
    }
}

pub(crate) fn expected(
    previous: &FrameRecord,
    current: &FrameRecord,
    front_layer: FrontLayer,
) -> Result<Vec<Observation>, Outcome> {
    let wram = &current.wram;
    let remaining = word(wram, REMAINING)?;
    let mut fields = Vec::from([
        remaining_observation(remaining),
        phase_observation(word(wram, PHASE)?),
    ]);
    if remaining != 0 {
        fields.push(kind_observation(Some(kind(word(wram, KIND)?)?)));
    }
    if !updated(previous, current)? {
        return Ok(fields);
    }
    if matches!(front_layer, FrontLayer::Quake) {
        fields.push(offset_observation("quake.front", Some(front(wram)?)));
    }
    fields.push(offset_observation(
        "quake.back",
        Some(back(&previous.wram, wram)?),
    ));
    let before = word(&previous.wram, REMAINING)?;
    if (remaining != 0 || before != 0) && word(wram, KIND)? >= REACHES_ACTORS {
        fields.push(actors_observation(Some(every_door_asked(wram)?)));
    }
    Ok(fields)
}

fn front(wram: &[u8]) -> Result<Offset, Outcome> {
    Ok(Offset {
        x: past(
            wram,
            source::REG_BG_SCROLL[0][0],
            LAYER1_X,
            source::BG1_X_OFFSET,
        )?,
        y: past(
            wram,
            source::REG_BG_SCROLL[0][1],
            LAYER1_Y,
            source::BG1_Y_OFFSET,
        )?,
    })
}

fn back(previous: &[u8], wram: &[u8]) -> Result<Offset, Outcome> {
    let axis = |scroll: WramWord, rate: WramByte, place: WramWord, offset: WramWord| {
        if byte(wram, rate)? == HELD {
            Ok(signed(wram, scroll)?.wrapping_sub(signed(previous, scroll)?))
        } else {
            past(wram, scroll, place, offset)
        }
    };
    Ok(Offset {
        x: axis(
            source::REG_BG_SCROLL[1][0],
            source::LAYER2_SCROLL_X,
            source::LAYER2_X_POS,
            source::BG2_X_OFFSET,
        )?,
        y: axis(
            source::REG_BG_SCROLL[1][1],
            source::LAYER2_SCROLL_Y,
            source::LAYER2_Y_POS,
            source::BG2_Y_OFFSET,
        )?,
    })
}

const LAYER1_X: WramWord = WramWord {
    name: "layer1_x_pos",
    offset: 0x0911,
};
const LAYER1_Y: WramWord = WramWord {
    name: "layer1_y_pos",
    offset: 0x0915,
};

fn past(wram: &[u8], scroll: WramWord, place: WramWord, offset: WramWord) -> Result<i16, Outcome> {
    let placed = word(wram, place)?.wrapping_add(word(wram, offset)?);
    Ok(word(wram, scroll)?.wrapping_sub(placed).cast_signed())
}

fn every_door_asked(wram: &[u8]) -> Result<bool, Outcome> {
    for slot in crate::replay::ceres::doors(wram)? {
        let timer = source::ENEMY_DATA
            .word(source::ENEMY_SHAKE_TIMER, slot.index())
            .and_then(|field| field.read(wram))
            .map_err(|_| crate::replay::data_failure(None, "played quake actors"))?;
        if timer != ASKED {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn actual(state: &played::State, update: Option<Effects>) -> Vec<Observation> {
    let quake = state.quake;
    Vec::from([
        remaining_observation(quake.remaining().0),
        phase_observation(quake.phase.0),
        kind_observation(quake.shake.map(|shake| shake.kind)),
        offset_observation("quake.front", update.map(|effects| effects.front)),
        offset_observation("quake.back", update.map(|effects| effects.back)),
        actors_observation(update.map(|effects| effects.actor_shake.asked())),
    ])
}

fn remaining_observation(remaining: u16) -> Observation {
    Observation::quantity("quake.remaining", i64::from(remaining))
}

fn phase_observation(phase: u16) -> Observation {
    Observation::quantity("quake.phase", i64::from(phase))
}

fn kind_observation(kind: Option<QuakeKind>) -> Observation {
    let bytes = kind
        .map(|kind| {
            let reach = match kind.reach {
                QuakeReach::Whole => 0,
                QuakeReach::Back => 1,
                QuakeReach::Front => 2,
                QuakeReach::Scenery => 3,
            };
            let direction = match kind.direction {
                QuakeDirection::Diagonal => 0,
                QuakeDirection::Sideways => 1,
                QuakeDirection::UpAndDown => 2,
            };
            Vec::from([reach, kind.size.pixels(), direction])
        })
        .unwrap_or_default();
    Observation {
        field: "quake.kind".into(),
        bytes,
    }
}

fn offset_observation(field: &str, offset: Option<Offset>) -> Observation {
    Observation {
        field: field.into(),
        bytes: offset
            .map(|offset| [offset.x.to_le_bytes(), offset.y.to_le_bytes()].concat())
            .unwrap_or_default(),
    }
}

fn actors_observation(asked: Option<bool>) -> Observation {
    Observation {
        field: "quake.actors".into(),
        bytes: asked.into_iter().map(u8::from).collect(),
    }
}

#[cfg(test)]
mod tests;
