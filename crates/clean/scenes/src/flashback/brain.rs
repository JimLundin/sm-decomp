use core::num;

use render::{Colour, RowColours};
use types::{Pair, Parity, Px};

use crate::clip;
use crate::flashback::contacts::{EncounterTurn, ReturnDissolve, RoomPlay, ShotId};
use crate::flashback::content::EncounterContent;
use crate::flashback::palette::{BOSS_PALETTE, FlashContents, FlashRow};
use crate::flashback::rules::{ContactRules, Rules};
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
    pub brain: Option<Brain>,
    pub palette: Option<FlashRow>,
    pub impact: Option<MissileImpact>,
    pub intro: Option<FightCue>,
}

impl BrainBeat {
    const QUIET: Self = Self {
        brain: None,
        palette: None,
        impact: None,
        intro: None,
    };
}

pub(crate) fn first_beat(rules: Rules, play: &RoomPlay, content: &EncounterContent) -> BrainBeat {
    Brain {
        phase: BrainPhase::Endures {
            hits: PriorHits::NONE,
        },
        flash: FlashBeats::NONE,
        breath: clip::advanced(START, &content.brain),
    }
    .endures(PriorHits::NONE, rules.contact, play)
}

pub(crate) fn step(
    brain: Option<Brain>,
    rules: Rules,
    turn: EncounterTurn<'_>,
    content: &EncounterContent,
) -> BrainBeat {
    let Some(active) = brain else {
        return BrainBeat::QUIET;
    };
    match active.phase {
        BrainPhase::Endures { hits } => {
            let palette = active.flash_row(content.normal_palette);
            let breathing = Brain {
                flash: active.flash.spent(),
                breath: clip::advanced(active.breath, &content.brain),
                ..active
            };
            BrainBeat {
                palette,
                ..breathing.endures(hits, rules.contact, turn.play)
            }
        }
        BrainPhase::Shaking { elapsed } => BrainBeat {
            palette: active.flash_row(content.normal_palette),
            ..active.shakes(elapsed, rules, content)
        },
        BrainPhase::Returning => match turn.dissolve {
            ReturnDissolve::Continuing => BrainBeat {
                brain: Some(Brain {
                    breath: clip::advanced(active.breath, &content.brain),
                    ..active
                }),
                ..BrainBeat::QUIET
            },
            ReturnDissolve::ReachesZero => BrainBeat {
                intro: Some(FightCue::HideSamus),
                ..BrainBeat::QUIET
            },
        },
    }
}

impl ContactRules {
    fn admits(self, x: Px) -> bool {
        x < num::Wrapping(u16::from(self.limit.0))
    }
}

impl Brain {
    fn endures(self, hits: PriorHits, contact: ContactRules, play: &RoomPlay) -> BrainBeat {
        let Some(shot) = play.first_missile().filter(|shot| contact.admits(shot.x)) else {
            return BrainBeat {
                brain: Some(self),
                ..BrainBeat::QUIET
            };
        };
        let counted = PriorHits(hits.0.saturating_add(1));
        if counted.0 >= contact.hits.get() {
            BrainBeat {
                brain: Some(Self {
                    phase: BrainPhase::Shaking {
                        elapsed: ShakeBeats::NONE,
                    },
                    flash: FlashBeats::FULL,
                    ..self
                }),
                impact: Some(MissileImpact {
                    shot: shot.id,
                    toll: Toll::Decisive,
                }),
                ..BrainBeat::QUIET
            }
        } else {
            BrainBeat {
                brain: Some(Self {
                    phase: BrainPhase::Endures { hits: counted },
                    flash: FlashBeats::FULL,
                    ..self
                }),
                impact: Some(MissileImpact {
                    shot: shot.id,
                    toll: Toll::Endured,
                }),
                ..BrainBeat::QUIET
            }
        }
    }

    fn flash_row(self, normal_palette: RowColours) -> Option<FlashRow> {
        if self.flash == FlashBeats::NONE {
            return None;
        }
        let colours = match self.flash.parity() {
            Parity::Even => FlashContents::Fill(WHITE),
            Parity::Odd => FlashContents::Normal(normal_palette),
        };
        Some(FlashRow {
            sprite: BOSS_PALETTE,
            colours,
        })
    }

    fn shakes(self, elapsed: ShakeBeats, rules: Rules, content: &EncounterContent) -> BrainBeat {
        let next_elapsed = ShakeBeats(elapsed.0.saturating_add(1));
        let flash = self.flash.spent();
        if next_elapsed.0 >= rules.shake_hold.get() {
            BrainBeat {
                brain: Some(Self {
                    phase: BrainPhase::Returning,
                    flash,
                    breath: clip::advanced(START, &content.brain),
                }),
                intro: Some(FightCue::CuePageTwo),
                ..BrainBeat::QUIET
            }
        } else {
            BrainBeat {
                brain: Some(Self {
                    phase: BrainPhase::Shaking {
                        elapsed: next_elapsed,
                    },
                    flash,
                    breath: clip::advanced(self.breath, &content.brain),
                }),
                ..BrainBeat::QUIET
            }
        }
    }
}
