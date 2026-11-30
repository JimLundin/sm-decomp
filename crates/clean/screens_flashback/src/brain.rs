use core::num::Wrapping;

use types::Parity;
use types::flashback::{
    Animation, Brain, BrainPhase, BreathStep, FlashBeats, HoldBeats, PriorHits, ShakeBeats,
};

use crate::clip;
use crate::contacts::{ReturnDissolve, RoomPlay, ShotCandidate, ShotId};
use crate::rules::Rules;

const BREATH_HOLD_BEATS: u16 = 16;
const BREATH_HOLD: HoldBeats = HoldBeats::of::<BREATH_HOLD_BEATS>();

const BREATH_FROM_START: Animation<BreathStep> = Animation {
    step: BreathStep::First,
    hold: BREATH_HOLD,
};

pub const AT_START: Brain = Brain {
    phase: BrainPhase::Endures {
        hits: PriorHits::NONE,
    },
    flash: FlashBeats::NONE,
    breath: BREATH_FROM_START,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HurtColours {
    White,
    Normal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroRequest {
    CuePageTwo,
    HideSamus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toll {
    Endured,
    Decisive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileImpact {
    pub shot: ShotId,
    pub toll: Toll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrainBeat {
    pub palette: Option<HurtColours>,
    pub impact: Option<MissileImpact>,
    pub intro: Option<IntroRequest>,
}

impl BrainBeat {
    const QUIET: Self = Self {
        palette: None,
        impact: None,
        intro: None,
    };
}

pub fn step(
    slot: &mut Option<Brain>,
    rules: Rules,
    dissolve: ReturnDissolve,
    play: &RoomPlay,
) -> BrainBeat {
    let Some(brain) = slot else {
        return BrainBeat::QUIET;
    };
    match brain.phase {
        BrainPhase::Endures { hits } => {
            let palette = flash(brain);
            breathe(brain);
            BrainBeat {
                palette,
                impact: endure(brain, hits, rules, play),
                intro: None,
            }
        }
        BrainPhase::Shaking { elapsed } => BrainBeat {
            palette: flash(brain),
            impact: None,
            intro: shake(brain, elapsed, rules),
        },
        BrainPhase::Returning => match dissolve {
            ReturnDissolve::Continuing => {
                breathe(brain);
                BrainBeat::QUIET
            }
            ReturnDissolve::ReachesZero => {
                *slot = None;
                BrainBeat {
                    intro: Some(IntroRequest::HideSamus),
                    ..BrainBeat::QUIET
                }
            }
        },
    }
}

const fn next_breath(step: BreathStep) -> BreathStep {
    match step {
        BreathStep::First => BreathStep::Second,
        BreathStep::Second => BreathStep::Third,
        BreathStep::Third => BreathStep::Fourth,
        BreathStep::Fourth => BreathStep::First,
    }
}

fn breathe(brain: &mut Brain) {
    brain.breath = clip::advanced(brain.breath, |step| Animation {
        step: next_breath(step),
        hold: BREATH_HOLD,
    });
}

const fn hurt_colours(count: Parity) -> HurtColours {
    match count {
        Parity::Even => HurtColours::White,
        Parity::Odd => HurtColours::Normal,
    }
}

fn flash(brain: &mut Brain) -> Option<HurtColours> {
    if brain.flash == FlashBeats::NONE {
        return None;
    }
    let colours = hurt_colours(brain.flash.parity());
    brain.flash = brain.flash.spent();
    Some(colours)
}

fn crosses(shot: ShotCandidate, rules: Rules) -> bool {
    shot.x < Wrapping(u16::from(rules.contact.limit.0))
}

pub fn endure(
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

fn shake(brain: &mut Brain, elapsed: ShakeBeats, rules: Rules) -> Option<IntroRequest> {
    let elapsed = ShakeBeats(elapsed.0.saturating_add(1));
    if elapsed.0 >= rules.shake_hold.get() {
        brain.phase = BrainPhase::Returning;
        brain.breath = BREATH_FROM_START;
        Some(IntroRequest::CuePageTwo)
    } else {
        brain.phase = BrainPhase::Shaking { elapsed };
        breathe(brain);
        None
    }
}
