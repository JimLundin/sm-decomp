use super::platform::is_finished;
use super::word;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::source::{self, WramByte, WramWord};
use effects::quake::{
    ActorShake, Effects, Offset, QuakeDirection, QuakeDuration, QuakeKind, QuakePhase, QuakeReach,
    QuakeSize, Shake, State,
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
    if code < KINDS {
        known_kind(code)
    } else {
        Err(unsupported("played quake kind outside the 36"))
    }
}

fn known_kind(code: u16) -> Result<QuakeKind, Outcome> {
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

#[derive(Clone, Copy)]
pub(crate) enum FrontLayer {
    Quake,
    Flyby,
}

impl FrontLayer {
    pub(crate) const fn for_outputs(outputs: &played::Outputs) -> Self {
        if matches!(outputs.station.ridley.as_ref(), Some(run) if run.getaway.is_some()) {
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
    let shown = [
        Some(remaining_observation(remaining)),
        Some(phase_observation(word(wram, PHASE)?)),
        shaking_kind(wram, remaining)?,
    ];
    let state = word(&previous.wram, source::GAME_STATE)?;
    let played = if is_finished(previous)
        && is_finished(current)
        && matches!(state, PLAY_FADING_IN | PLAY)
    {
        played_fields(previous, current, front_layer)?
    } else {
        Vec::new()
    };
    Ok(shown.into_iter().flatten().chain(played).collect())
}

fn shaking_kind(wram: &[u8], remaining: u16) -> Result<Option<Observation>, Outcome> {
    if remaining == 0 {
        Ok(None)
    } else {
        kind_observation(Some(kind(word(wram, KIND)?)?)).map(Some)
    }
}

fn played_fields(
    previous: &FrameRecord,
    current: &FrameRecord,
    front_layer: FrontLayer,
) -> Result<Vec<Observation>, Outcome> {
    let wram = &current.wram;
    let remaining = word(wram, REMAINING)?;
    let front = match front_layer {
        FrontLayer::Quake => Some(offset_observation("quake.front", Some(front(wram)?))),
        FrontLayer::Flyby => None,
    };
    let back = offset_observation("quake.back", Some(back(&previous.wram, wram)?));
    let before = word(&previous.wram, REMAINING)?;
    let actors = if (remaining != 0 || before != 0) && word(wram, KIND)? >= REACHES_ACTORS {
        Some(actors_observation(Some(door_shake(wram)?))?)
    } else {
        None
    };
    Ok([front, Some(back), actors].into_iter().flatten().collect())
}

fn front(wram: &[u8]) -> Result<Offset, Outcome> {
    let [[scroll_x, scroll_y], ..] = source::REG_BG_SCROLL;
    Ok(Offset {
        x: past(wram, scroll_x, LAYER1_X, source::BG1_X_OFFSET)?,
        y: past(wram, scroll_y, LAYER1_Y, source::BG1_Y_OFFSET)?,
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
    let [_, [scroll_x, scroll_y], ..] = source::REG_BG_SCROLL;
    Ok(Offset {
        x: axis(
            scroll_x,
            source::LAYER2_SCROLL_X,
            source::LAYER2_X_POS,
            source::BG2_X_OFFSET,
        )?,
        y: axis(
            scroll_y,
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

fn door_shake(wram: &[u8]) -> Result<ActorShake, Outcome> {
    let unasked = crate::replay::ceres::doors(wram)?
        .into_iter()
        .map(|slot| shake_timer(wram, slot))
        .find(|timer| timer != &Ok(ASKED));
    match unasked {
        None => Ok(ActorShake::Asked),
        Some(Ok(_)) => Ok(ActorShake::Unasked),
        Some(Err(fault)) => Err(fault),
    }
}

fn shake_timer(wram: &[u8], slot: crate::replay::ceres::Slot) -> Result<u16, Outcome> {
    source::ENEMY_DATA
        .word(source::ENEMY_SHAKE_TIMER, slot.index())
        .and_then(|field| field.read(wram))
        .map_err(|_| crate::replay::data_failure(None, "played quake actors"))
}

pub(crate) fn actual(
    state: &played::State,
    update: Option<Effects>,
) -> Result<[Observation; 6], Outcome> {
    let quake = state.quake;
    let QuakeDuration(remaining) = quake.remaining();
    let QuakePhase(phase) = quake.phase;
    Ok([
        remaining_observation(remaining),
        phase_observation(phase),
        kind_observation(quake.shake.map(|shake| shake.kind))?,
        offset_observation("quake.front", update.map(|effects| effects.front)),
        offset_observation("quake.back", update.map(|effects| effects.back)),
        actors_observation(update.map(|effects| effects.actor_shake))?,
    ])
}

fn remaining_observation(remaining: u16) -> Observation {
    Observation::quantity("quake.remaining", i64::from(remaining))
}

fn phase_observation(phase: u16) -> Observation {
    Observation::quantity("quake.phase", i64::from(phase))
}

fn kind_observation(kind: Option<QuakeKind>) -> Result<Observation, Outcome> {
    Observation::encoded("quake.kind", &kind)
}

fn offset_observation(field: &str, offset: Option<Offset>) -> Observation {
    Observation {
        field: field.into(),
        bytes: offset
            .map(|point| [point.x.to_le_bytes(), point.y.to_le_bytes()].concat())
            .unwrap_or_default(),
    }
}

fn actors_observation(asked: Option<ActorShake>) -> Result<Observation, Outcome> {
    Observation::encoded("quake.actors", &asked)
}

#[cfg(test)]
mod tests;
