use core::num;

use render::{Colour, RowColours};
use types::{Pair, Parity, Px};

use crate::clip;
use crate::flashback::contacts::{EncounterTurn, ReturnDissolve, RoomPlay, ShotCandidate, ShotId};
use crate::flashback::content::EncounterContent;
use crate::flashback::palette::{BOSS_PALETTE, FlashContents, FlashRow};
use crate::flashback::rules::Rules;
use crate::flashback::state::{Brain, BrainPhase, FlashBeats, PriorHits, ShakeBeats};
use types::program::clip::START;

pub(crate) const BRAIN_ORIGIN: Pair<Px> = Pair {
    x: num::Wrapping(56),
    y: num::Wrapping(111),
};

const WHITE: Colour = Colour::from_channels([31, 31, 31]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum FightCue {
    CuePageTwo,
    HideSamus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toll {
    Endured,
    Decisive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MissileImpact {
    pub shot: ShotId,
    pub toll: Toll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BrainBeat {
    pub palette: Option<FlashRow>,
    pub impact: Option<MissileImpact>,
    pub intro: Option<FightCue>,
}

impl BrainBeat {
    const QUIET: Self = Self {
        palette: None,
        impact: None,
        intro: None,
    };
}

pub(crate) fn step(
    slot: &mut Option<Brain>,
    rules: Rules,
    turn: EncounterTurn<'_>,
    content: &EncounterContent,
) -> BrainBeat {
    let Some(brain) = slot else {
        return BrainBeat::QUIET;
    };
    match brain.phase {
        BrainPhase::Endures { hits } => {
            let palette = flash(brain, content.normal_palette);
            brain.breath = clip::advanced(brain.breath, &content.brain);
            BrainBeat {
                palette,
                impact: endure(brain, hits, rules, turn.play),
                intro: None,
            }
        }
        BrainPhase::Shaking { elapsed } => BrainBeat {
            palette: flash(brain, content.normal_palette),
            impact: None,
            intro: shake(brain, elapsed, rules, content),
        },
        BrainPhase::Returning => match turn.dissolve {
            ReturnDissolve::Continuing => {
                brain.breath = clip::advanced(brain.breath, &content.brain);
                BrainBeat::QUIET
            }
            ReturnDissolve::ReachesZero => {
                *slot = None;
                BrainBeat {
                    intro: Some(FightCue::HideSamus),
                    ..BrainBeat::QUIET
                }
            }
        },
    }
}

fn flash(brain: &mut Brain, normal_palette: RowColours) -> Option<FlashRow> {
    if brain.flash == FlashBeats::NONE {
        return None;
    }
    let colours = match brain.flash.parity() {
        Parity::Even => FlashContents::Fill(WHITE),
        Parity::Odd => FlashContents::Normal(normal_palette),
    };
    brain.flash = brain.flash.spent();
    Some(FlashRow {
        sprite: BOSS_PALETTE,
        colours,
    })
}

fn crosses(shot: ShotCandidate, rules: Rules) -> bool {
    shot.x < num::Wrapping(u16::from(rules.contact.limit.0))
}

pub(crate) fn endure(
    brain: &mut Brain,
    hits: PriorHits,
    rules: Rules,
    play: &RoomPlay,
) -> Option<MissileImpact> {
    let shot = play.first_missile().filter(|&&shot| crosses(shot, rules))?;
    let counted = PriorHits(hits.0.saturating_add(1));
    brain.flash = FlashBeats::FULL;
    let toll = if counted.0 >= rules.contact.hits.get() {
        brain.phase = BrainPhase::Shaking {
            elapsed: ShakeBeats::NONE,
        };
        Toll::Decisive
    } else {
        brain.phase = BrainPhase::Endures { hits: counted };
        Toll::Endured
    };
    Some(MissileImpact {
        shot: shot.id,
        toll,
    })
}

fn shake(
    brain: &mut Brain,
    elapsed: ShakeBeats,
    rules: Rules,
    content: &EncounterContent,
) -> Option<FightCue> {
    let next_elapsed = ShakeBeats(elapsed.0.saturating_add(1));
    if next_elapsed.0 >= rules.shake_hold.get() {
        brain.phase = BrainPhase::Returning;
        brain.breath = clip::advanced(START, &content.brain);
        Some(FightCue::CuePageTwo)
    } else {
        brain.phase = BrainPhase::Shaking {
            elapsed: next_elapsed,
        };
        brain.breath = clip::advanced(brain.breath, &content.brain);
        None
    }
}
