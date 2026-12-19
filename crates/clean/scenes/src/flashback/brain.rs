use core::num;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};

use render::{Colour, RowColours};
use types::{Pair, Parity, Px};

use crate::clip;
use crate::flashback::contacts::{EncounterTurn, ReturnDissolve, RoomPlay, ShotCandidate, ShotId};
use crate::flashback::palette::{BOSS_PALETTE, FlashContents, FlashRow};
use crate::flashback::rules::Rules;
use crate::flashback::state::{Brain, BrainPhase, ClipImage, FlashBeats, PriorHits, ShakeBeats};
use types::program::clip::{Clip, show};

pub const BRAIN_ORIGIN: Pair<Px> = Pair {
    x: num::Wrapping(56),
    y: num::Wrapping(111),
};

const WHITE: Colour = Colour::from_channels([31, 31, 31]);

const BREATH_HOLD_BEATS: u16 = 16;
const BREATH_HOLD: Frames = Frames::of::<BREATH_HOLD_BEATS>();

const FIRST_BREATH: StepIndex = StepIndex(0);

const BREATH_FROM_START: Cursor = Cursor {
    at: At::On(FIRST_BREATH),
    hold: BREATH_HOLD,
    counter: None,
};

pub const AT_START: Brain = Brain {
    phase: BrainPhase::Endures {
        hits: PriorHits::NONE,
    },
    flash: FlashBeats::NONE,
    breath: BREATH_FROM_START,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightCue {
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

pub fn step(
    slot: &mut Option<Brain>,
    rules: Rules,
    turn: EncounterTurn<'_>,
    normal_palette: RowColours,
) -> BrainBeat {
    let Some(brain) = slot else {
        return BrainBeat::QUIET;
    };
    match brain.phase {
        BrainPhase::Endures { hits } => {
            let palette = flash(brain, normal_palette);
            breathe(brain);
            BrainBeat {
                palette,
                impact: endure(brain, hits, rules, turn.play),
                intro: None,
            }
        }
        BrainPhase::Shaking { elapsed } => BrainBeat {
            palette: flash(brain, normal_palette),
            impact: None,
            intro: shake(brain, elapsed, rules),
        },
        BrainPhase::Returning => match turn.dissolve {
            ReturnDissolve::Continuing => {
                breathe(brain);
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

const BREATH_PICTURES: [ClipImage; 4] = [ClipImage(1), ClipImage(2), ClipImage(3), ClipImage(2)];

pub fn breath() -> Program<Clip<ClipImage>> {
    let pictures = BREATH_PICTURES.map(|picture| show(picture, BREATH_HOLD));
    Program(
        pictures
            .into_iter()
            .chain([Step::Goto(FIRST_BREATH)])
            .collect(),
    )
}

fn breathe(brain: &mut Brain) {
    brain.breath = clip::advanced(brain.breath, &breath());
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

fn shake(brain: &mut Brain, elapsed: ShakeBeats, rules: Rules) -> Option<FightCue> {
    let elapsed = ShakeBeats(elapsed.0.saturating_add(1));
    if elapsed.0 >= rules.shake_hold.get() {
        brain.phase = BrainPhase::Returning;
        brain.breath = BREATH_FROM_START;
        Some(FightCue::CuePageTwo)
    } else {
        brain.phase = BrainPhase::Shaking { elapsed };
        breathe(brain);
        None
    }
}
