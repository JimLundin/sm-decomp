use core::num;

use render::{Colour, RowColours};
use types::{Pair, Parity, Px};

use crate::clip;
use crate::flashback::contacts::{EncounterTurn, ReturnDissolve, RoomPlay, ShotId};
use crate::flashback::content::EncounterContent;
use crate::flashback::palette::{BOSS_PALETTE, FlashContents, FlashRow};
use crate::flashback::rules::{ContactLine, ContactRules, HitThreshold, Rules, ShakeHold};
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
        BrainPhase::Endures { hits } => BrainBeat {
            palette: active.flash_row(content.normal_palette),
            ..active
                .breathing(content)
                .endures(hits, rules.contact, turn.play)
        },
        BrainPhase::Shaking { elapsed } => BrainBeat {
            palette: active.flash_row(content.normal_palette),
            ..active.shakes(elapsed, rules, content)
        },
        BrainPhase::Returning => active.returns(turn.dissolve, content),
    }
}

impl ContactRules {
    fn has_x(self, x: Px) -> bool {
        let ContactLine(limit) = self.limit;
        x < num::Wrapping(u16::from(limit))
    }
}

impl PriorHits {
    const fn counted(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    const fn has_reached(self, threshold: HitThreshold) -> bool {
        self.0 >= threshold.get()
    }
}

impl ShakeBeats {
    const fn advanced(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    const fn has_reached(self, threshold: ShakeHold) -> bool {
        self.0 >= threshold.get()
    }
}

impl Brain {
    fn breathing(self, content: &EncounterContent) -> Self {
        Self {
            flash: self.flash.spent(),
            breath: clip::advanced(self.breath, &content.brain),
            ..self
        }
    }

    fn returns(self, dissolve: ReturnDissolve, content: &EncounterContent) -> BrainBeat {
        match dissolve {
            ReturnDissolve::Continuing => BrainBeat {
                brain: Some(Self {
                    breath: clip::advanced(self.breath, &content.brain),
                    ..self
                }),
                ..BrainBeat::QUIET
            },
            ReturnDissolve::ReachesZero => BrainBeat {
                intro: Some(FightCue::HideSamus),
                ..BrainBeat::QUIET
            },
        }
    }

    fn endures(self, hits: PriorHits, contact: ContactRules, play: &RoomPlay) -> BrainBeat {
        let Some(shot) = play.first_missile().filter(|shot| contact.has_x(shot.x)) else {
            return BrainBeat {
                brain: Some(self),
                ..BrainBeat::QUIET
            };
        };
        let counted = hits.counted();
        let toll = if counted.has_reached(contact.hits) {
            Toll::Decisive
        } else {
            Toll::Endured
        };
        let phase = match toll {
            Toll::Decisive => BrainPhase::Shaking {
                elapsed: ShakeBeats::NONE,
            },
            Toll::Endured => BrainPhase::Endures { hits: counted },
        };
        BrainBeat {
            brain: Some(Self {
                phase,
                flash: FlashBeats::FULL,
                ..self
            }),
            impact: Some(MissileImpact {
                shot: shot.id,
                toll,
            }),
            ..BrainBeat::QUIET
        }
    }

    fn flash_row(self, normal_palette: RowColours) -> Option<FlashRow> {
        if self.flash == FlashBeats::NONE {
            None
        } else {
            let colours = match self.flash.parity() {
                Parity::Even => FlashContents::Fill(WHITE),
                Parity::Odd => FlashContents::Normal(normal_palette),
            };
            Some(FlashRow {
                sprite: BOSS_PALETTE,
                colours,
            })
        }
    }

    fn shakes(self, elapsed: ShakeBeats, rules: Rules, content: &EncounterContent) -> BrainBeat {
        let next_elapsed = elapsed.advanced();
        let flash = self.flash.spent();
        let next_beat = |phase, breath, intro| BrainBeat {
            brain: Some(Self {
                phase,
                flash,
                breath: clip::advanced(breath, &content.brain),
            }),
            intro,
            ..BrainBeat::QUIET
        };
        if next_elapsed.has_reached(rules.shake_hold) {
            next_beat(BrainPhase::Returning, START, Some(FightCue::CuePageTwo))
        } else {
            next_beat(
                BrainPhase::Shaking {
                    elapsed: next_elapsed,
                },
                self.breath,
                None,
            )
        }
    }
}
