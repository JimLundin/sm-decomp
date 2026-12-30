use enum_map::EnumMap;
use types::Parity;
use types::bounded::add_words;
use types::program::clip::Clip;
use types::program::{At, Cursor, Program, Row};

use crate::flashback::brain::{self, FightCue, MissileImpact, Toll};
use crate::flashback::bursts;
use crate::flashback::contacts::{EncounterTurn, RoomPlay, ShotId};
use crate::flashback::content::EncounterContent;
use crate::flashback::palette::FlashRow;
use crate::flashback::rings::{self, RingKnockback};
use crate::flashback::rules::{Rules, ShakeTravel};
use crate::flashback::state::{
    BrainPhase, BurstPlace, EncounterState, FlashbackBurst, PendingStart, RoomBackgroundY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub missile_impact: Option<ShotId>,
    pub ring_knockback: Option<RingKnockback>,
    pub palette: Option<FlashRow>,
    pub intro: Option<FightCue>,
}

#[must_use]
pub fn can_admit(state: &EncounterState, content: &EncounterContent) -> bool {
    state
        .brain
        .iter()
        .all(|brain| is_show_admitted(brain.breath, &content.brain))
        && state
            .rings
            .values()
            .flatten()
            .all(|ring| is_show_admitted(ring.clip, &content.ring))
        && state
            .bursts
            .iter()
            .all(|(place, &slot)| is_burst_admitted(place, slot, content))
}

fn is_burst_admitted(
    place: BurstPlace,
    slot: Option<FlashbackBurst>,
    content: &EncounterContent,
) -> bool {
    slot.iter()
        .all(|burst| bursts::is_valid(place, burst.clip, content))
}

fn is_show_admitted<T: Row>(cursor: Cursor, program: &Program<Clip<T>>) -> bool {
    matches!(cursor.at, At::On(_)) && types::program::clip::can_admit(cursor, program)
}

impl EncounterState {
    pub const fn admit_start(&mut self, background_y: RoomBackgroundY) {
        self.start = PendingStart::Pending;
        self.background_y = background_y;
    }
}

pub fn beat(
    state: &mut EncounterState,
    rules: Rules,
    turn: EncounterTurn<'_>,
    content: &EncounterContent,
) -> Effects {
    match state.start {
        PendingStart::Pending => state.first_beat(rules, turn.play, content),
        PendingStart::Clear => state.later_beat(rules, turn, content),
    }
}

impl EncounterState {
    fn first_beat(&mut self, rules: Rules, play: &RoomPlay, content: &EncounterContent) -> Effects {
        let opening = brain::first_beat(rules, play, content);
        let impact = opening.impact;
        self.start = PendingStart::Clear;
        self.brain = opening.brain;
        self.next_pair = Some(rings::FIRST_PAIR_DUE);
        self.land(impact);
        Effects {
            missile_impact: impact.map(|hit| hit.shot),
            ring_knockback: None,
            palette: None,
            intro: None,
        }
    }

    fn later_beat(
        &mut self,
        rules: Rules,
        turn: EncounterTurn<'_>,
        content: &EncounterContent,
    ) -> Effects {
        let phase_at_start = self.brain.map(|brain| brain.phase);
        let brain_beat = brain::step(self.brain, rules, turn, content);
        self.brain = brain_beat.brain;
        let ring_knockback = self.advance_rings(phase_at_start, turn.play, &content.ring);
        self.bursts = if brain_beat.intro == Some(FightCue::HideSamus) {
            EnumMap::default()
        } else {
            bursts::pulsed(self.bursts, content)
        };
        self.land(brain_beat.impact);
        if let Some(BrainPhase::Shaking { .. } | BrainPhase::Returning) = phase_at_start {
            self.background_y = bobbed(self.background_y, turn.parity, rules.shake_travel);
        }
        Effects {
            missile_impact: brain_beat.impact.map(|impact| impact.shot),
            ring_knockback,
            palette: brain_beat.palette,
            intro: brain_beat.intro,
        }
    }

    fn land(&mut self, impact: Option<MissileImpact>) {
        if let Some(MissileImpact {
            toll: Toll::Decisive,
            ..
        }) = impact
        {
            self.reserve_bursts();
        }
    }
}

fn bobbed(
    RoomBackgroundY(y): RoomBackgroundY,
    parity: Parity,
    travel: ShakeTravel,
) -> RoomBackgroundY {
    let distance = i16::from(travel.get());
    let offset = match parity {
        Parity::Even => distance,
        Parity::Odd => distance.strict_neg(),
    };
    let translated = add_words(y.cast_unsigned(), offset.cast_unsigned());
    RoomBackgroundY(translated.value.get().cast_signed())
}
