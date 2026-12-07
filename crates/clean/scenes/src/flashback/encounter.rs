use enum_map::EnumMap;
use types::{Parity, RowColours};

use crate::flashback::brain::{self, IntroRequest, MissileImpact, Toll};
use crate::flashback::bursts;
use crate::flashback::contacts::{ReturnDissolve, RoomPlay, ShotId};
use crate::flashback::palette::FlashRow;
use crate::flashback::rings::{self, RingKnockback};
use crate::flashback::rules::{Rules, ShakeTravel};
use crate::flashback::state::{
    BrainPhase, BurstPlace, EncounterState, PendingStart, PriorHits, RoomBackgroundY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub missile_impact: Option<ShotId>,
    pub ring_knockback: Option<RingKnockback>,
    pub palette: Option<FlashRow>,
    pub intro: Option<IntroRequest>,
}

pub const fn admit_start(state: &mut EncounterState, background_y: RoomBackgroundY) {
    state.start = PendingStart::Pending;
    state.background_y = background_y;
}

pub fn beat(
    state: &mut EncounterState,
    rules: Rules,
    parity: Parity,
    dissolve: ReturnDissolve,
    play: &RoomPlay,
    normal_palette: RowColours,
) -> Effects {
    match state.start {
        PendingStart::Pending => first_beat(state, rules, play),
        PendingStart::Clear => later_beat(state, rules, parity, dissolve, play, normal_palette),
    }
}

fn first_beat(state: &mut EncounterState, rules: Rules, play: &RoomPlay) -> Effects {
    let mut brain = brain::AT_START;
    let impact = brain::endure(&mut brain, PriorHits::NONE, rules, play);
    state.start = PendingStart::Clear;
    state.brain = Some(brain);
    state.next_pair = Some(rings::FIRST_PAIR_DUE);
    land(state, impact);
    Effects {
        missile_impact: impact.map(|impact| impact.shot),
        ring_knockback: None,
        palette: None,
        intro: None,
    }
}

fn later_beat(
    state: &mut EncounterState,
    rules: Rules,
    parity: Parity,
    dissolve: ReturnDissolve,
    play: &RoomPlay,
    normal_palette: RowColours,
) -> Effects {
    let phase_at_start = state.brain.map(|brain| brain.phase);
    let brain_beat = brain::step(&mut state.brain, rules, dissolve, play, normal_palette);
    let shaking_at_start = matches!(phase_at_start, Some(BrainPhase::Shaking { .. }));
    let ring_knockback = rings::advance(state, shaking_at_start, play.samus_x);
    bursts::pulse(&mut state.bursts);
    if brain_beat.intro == Some(IntroRequest::HideSamus) {
        state.bursts = EnumMap::<BurstPlace, _>::default();
    }
    land(state, brain_beat.impact);
    if let Some(BrainPhase::Shaking { .. } | BrainPhase::Returning) = phase_at_start {
        state.background_y = bobbed(state.background_y, parity, rules.shake_travel);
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
    let travel = i16::from(travel.get());
    RoomBackgroundY(match parity {
        Parity::Even => y.0.wrapping_add(travel),
        Parity::Odd => y.0.wrapping_sub(travel),
    })
}
