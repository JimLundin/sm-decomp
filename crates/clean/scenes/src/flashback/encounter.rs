use enum_map::EnumMap;
use types::Parity;
use types::program::clip::{self as picture_clip, Clip, START};
use types::program::{At, Cursor, Program, Row};

use crate::clip;

use crate::flashback::brain::{self, FightCue, MissileImpact, Toll};
use crate::flashback::bursts;
use crate::flashback::contacts::{EncounterTurn, RoomPlay, ShotId};
use crate::flashback::content::EncounterContent;
use crate::flashback::palette::FlashRow;
use crate::flashback::rings::{self, RingKnockback};
use crate::flashback::rules::{Rules, ShakeTravel};
use crate::flashback::state::{
    Brain, BrainPhase, EncounterState, FlashBeats, PendingStart, PriorHits, RoomBackgroundY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub missile_impact: Option<ShotId>,
    pub ring_knockback: Option<RingKnockback>,
    pub palette: Option<FlashRow>,
    pub intro: Option<FightCue>,
}

#[must_use]
pub fn admits(state: &EncounterState, content: &EncounterContent) -> bool {
    let mut occupied_bursts = state
        .bursts
        .iter()
        .filter_map(|(place, slot)| slot.map(|burst| (place, burst)));
    state
        .brain
        .iter()
        .all(|brain| admits_show(brain.breath, &content.brain))
        && state
            .rings
            .values()
            .flatten()
            .all(|ring| admits_show(ring.clip, &content.ring))
        && occupied_bursts.all(|(place, burst)| bursts::admits(place, burst.clip, content))
}

fn admits_show<T: Row>(cursor: Cursor, program: &Program<Clip<T>>) -> bool {
    matches!(cursor.at, At::On(_)) && picture_clip::admits(cursor, program)
}

pub const fn admit_start(state: &mut EncounterState, background_y: RoomBackgroundY) {
    state.start = PendingStart::Pending;
    state.background_y = background_y;
}

pub fn beat(
    state: &mut EncounterState,
    rules: Rules,
    turn: EncounterTurn<'_>,
    content: &EncounterContent,
) -> Effects {
    match state.start {
        PendingStart::Pending => first_beat(state, rules, turn.play, content),
        PendingStart::Clear => later_beat(state, rules, turn, content),
    }
}

fn first_beat(
    state: &mut EncounterState,
    rules: Rules,
    play: &RoomPlay,
    content: &EncounterContent,
) -> Effects {
    let mut brain = Brain {
        phase: BrainPhase::Endures {
            hits: PriorHits::NONE,
        },
        flash: FlashBeats::NONE,
        breath: clip::advanced(START, &content.brain),
    };
    let impact = brain::endure(&mut brain, PriorHits::NONE, rules, play);
    state.start = PendingStart::Clear;
    state.brain = Some(brain);
    state.next_pair = Some(rings::FIRST_PAIR_DUE);
    land(state, impact);
    Effects {
        missile_impact: impact.map(|hit| hit.shot),
        ring_knockback: None,
        palette: None,
        intro: None,
    }
}

fn later_beat(
    state: &mut EncounterState,
    rules: Rules,
    turn: EncounterTurn<'_>,
    content: &EncounterContent,
) -> Effects {
    let phase_at_start = state.brain.map(|brain| brain.phase);
    let brain_beat = brain::step(&mut state.brain, rules, turn, content);
    let ring_knockback = rings::advance(state, phase_at_start, turn.play, &content.ring);
    if brain_beat.intro == Some(FightCue::HideSamus) {
        state.bursts = EnumMap::default();
    } else {
        bursts::pulse(&mut state.bursts, content);
    }
    land(state, brain_beat.impact);
    if let Some(BrainPhase::Shaking { .. } | BrainPhase::Returning) = phase_at_start {
        state.background_y = bobbed(state.background_y, turn.parity, rules.shake_travel);
    }
    Effects {
        missile_impact: brain_beat.impact.map(|impact| impact.shot),
        ring_knockback,
        palette: brain_beat.palette,
        intro: brain_beat.intro,
    }
}

fn land(state: &mut EncounterState, impact: Option<MissileImpact>) {
    if let Some(MissileImpact {
        toll: Toll::Decisive,
        ..
    }) = impact
    {
        bursts::reserve(state);
    }
}

fn bobbed(y: RoomBackgroundY, parity: Parity, travel: ShakeTravel) -> RoomBackgroundY {
    let distance = i16::from(travel.get());
    RoomBackgroundY(match parity {
        Parity::Even => y.0.wrapping_add(distance),
        Parity::Odd => y.0.wrapping_sub(distance),
    })
}
