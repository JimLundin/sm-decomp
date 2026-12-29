use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::look::SpriteLook;
use super::order::{SpriteFrameOrder, SpriteRank};
use super::plane::{SpriteDecodedPlace, spot};
use super::request::SpriteDrawRequest;
use crate::budget::{
    self, HiddenSlots, InvalidCursor, PastTheReach, Pieces, Placement, Placing, Rules, SlotIndex,
    SlotsUsed,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpriteRequestIndex(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpritePieceIndex(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpritePlacedPiece {
    pub request: SpriteRequestIndex,
    pub piece: SpritePieceIndex,
    pub placement: Placement,
    pub decoded: SpriteDecodedPlace,
    pub mode: Placing,
    pub look: SpriteLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteRequestOutcome {
    MissingLayer,
    OutsideWindow,
    Admitted {
        clipped: Pieces,
        written: Pieces,
        capped: Pieces,
        refused: Pieces,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFrame {
    pub writes: Vec<SpritePlacedPiece>,
    pub outcomes: Vec<SpriteRequestOutcome>,
    pub hidden: Option<HiddenSlots>,
}

impl SpriteFrame {
    #[must_use]
    pub fn refusal(&self) -> Option<PastTheReach> {
        refusal(&self.outcomes)
    }

    #[must_use]
    pub fn ordinary_points(&self) -> Vec<&SpritePlacedPiece> {
        let hidden = self.hidden;
        last_ordinary_writes(&self.writes)
            .into_iter()
            .filter(move |&(slot, write)| {
                matches!(write.decoded, SpriteDecodedPlace::Point(_))
                    && !matches!(hidden, Some(slots) if slots.has_slot(slot))
            })
            .map(|(_, write)| write)
            .collect()
    }
}

fn last_ordinary_writes(writes: &[SpritePlacedPiece]) -> BTreeMap<SlotIndex, &SpritePlacedPiece> {
    writes
        .iter()
        .filter_map(|write| write.placement.slot().map(|slot| (slot, write)))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteContribution {
    pub writes: Vec<SpritePlacedPiece>,
    pub outcomes: Vec<SpriteRequestOutcome>,
    pub next: SlotsUsed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpriteContributionRefused {
    InvalidCursor(InvalidCursor),
    PastTheReach { outcomes: Vec<SpriteRequestOutcome> },
}

#[must_use]
pub fn frame(
    rules: Rules,
    order: &SpriteFrameOrder,
    requests: &[SpriteDrawRequest],
) -> SpriteFrame {
    let mut used = SlotsUsed::NONE;
    budget::begin_frame(&mut used);
    let SpriteContribution {
        writes,
        outcomes,
        mut next,
    } = plan(rules, order, used, requests);
    let hidden = budget::finish_frame(rules, &mut next);
    SpriteFrame {
        writes,
        outcomes,
        hidden,
    }
}

pub fn contribution(
    rules: Rules,
    order: &SpriteFrameOrder,
    from: SlotsUsed,
    requests: &[SpriteDrawRequest],
) -> Result<SpriteContribution, SpriteContributionRefused> {
    let used = from
        .checked(rules)
        .map_err(SpriteContributionRefused::InvalidCursor)?;
    let planned = plan(rules, order, used, requests);
    match refusal(&planned.outcomes) {
        Some(PastTheReach) => Err(SpriteContributionRefused::PastTheReach {
            outcomes: planned.outcomes,
        }),
        None => Ok(planned),
    }
}

fn refusal(outcomes: &[SpriteRequestOutcome]) -> Option<PastTheReach> {
    outcomes.iter().find_map(|outcome| match outcome {
        SpriteRequestOutcome::MissingLayer
        | SpriteRequestOutcome::OutsideWindow
        | SpriteRequestOutcome::Admitted {
            refused: Pieces(0), ..
        } => None,
        SpriteRequestOutcome::Admitted { .. } => Some(PastTheReach),
    })
}

fn plan(
    rules: Rules,
    order: &SpriteFrameOrder,
    used: SlotsUsed,
    requests: &[SpriteDrawRequest],
) -> SpriteContribution {
    let mut listed = Vec::from_iter(requests.iter().enumerate().filter_map(|(index, request)| {
        order.place_of(request.layer).map(|layer| ScheduledDraw {
            layer,
            rank: request.rank,
            index: SpriteRequestIndex(index),
        })
    }));
    listed.sort_unstable_by(ScheduledDraw::drawn_before);

    let mut drawing = Drawing {
        rules,
        used,
        writes: Vec::new(),
    };
    let drawn = Vec::from_iter(
        listed
            .iter()
            .filter_map(|draw| drawing.drawn(draw, requests)),
    );
    let outcomes = (0..requests.len())
        .map(|index| outcome_at(&drawn, SpriteRequestIndex(index)))
        .collect();
    SpriteContribution {
        writes: drawing.writes,
        outcomes,
        next: drawing.used,
    }
}

fn outcome_at(drawn: &[DrawnRequest], index: SpriteRequestIndex) -> SpriteRequestOutcome {
    match drawn.iter().find(|entry| entry.index == index) {
        Some(entry) => entry.outcome,
        None => SpriteRequestOutcome::MissingLayer,
    }
}

struct DrawnRequest {
    index: SpriteRequestIndex,
    outcome: SpriteRequestOutcome,
}

struct ScheduledDraw {
    layer: usize,
    rank: SpriteRank,
    index: SpriteRequestIndex,
}

impl ScheduledDraw {
    fn drawn_before(&self, other: &Self) -> core::cmp::Ordering {
        self.layer
            .cmp(&other.layer)
            .then(self.rank.cmp(&other.rank))
            .then(self.index.cmp(&other.index))
    }
}

struct Drawing {
    rules: Rules,
    used: SlotsUsed,
    writes: Vec<SpritePlacedPiece>,
}

impl Drawing {
    fn drawn(
        &mut self,
        draw: &ScheduledDraw,
        requests: &[SpriteDrawRequest],
    ) -> Option<DrawnRequest> {
        let SpriteRequestIndex(at) = draw.index;
        let request = requests.get(at)?;
        Some(DrawnRequest {
            index: draw.index,
            outcome: draw_request(self, draw.index, request),
        })
    }
}

fn draw_request(
    drawing: &mut Drawing,
    index: SpriteRequestIndex,
    request: &SpriteDrawRequest,
) -> SpriteRequestOutcome {
    if matches!(request.window, Some(window) if !window.has_point(request.place)) {
        SpriteRequestOutcome::OutsideWindow
    } else {
        draw_pieces(drawing, index, request)
    }
}

fn draw_pieces(
    drawing: &mut Drawing,
    index: SpriteRequestIndex,
    request: &SpriteDrawRequest,
) -> SpriteRequestOutcome {
    let mut tally = PieceTally::default();
    for (number, piece) in request.figure.pieces().iter().enumerate() {
        match spot(request.clip, request.place, piece) {
            None => tally.clip_one(),
            Some(decoded) => match drawing.used.place(drawing.rules, request.placing) {
                Ok(Some(placement)) => {
                    tally.write_one();
                    drawing.writes.push(SpritePlacedPiece {
                        request: index,
                        piece: SpritePieceIndex(number),
                        placement,
                        decoded,
                        mode: request.placing,
                        look: piece.look.resolved(request.art_base, request.colours),
                    });
                }
                Ok(None) => tally.cap_one(),
                Err(PastTheReach) => tally.refuse_one(),
            },
        }
    }
    tally.outcome()
}

#[derive(Default)]
struct PieceTally {
    clipped: u16,
    written: u16,
    capped: u16,
    refused: u16,
}

impl PieceTally {
    const fn clip_one(&mut self) {
        self.clipped = self.clipped.strict_add(1);
    }

    const fn write_one(&mut self) {
        self.written = self.written.strict_add(1);
    }

    const fn cap_one(&mut self) {
        self.capped = self.capped.strict_add(1);
    }

    const fn refuse_one(&mut self) {
        self.refused = self.refused.strict_add(1);
    }

    const fn outcome(self) -> SpriteRequestOutcome {
        SpriteRequestOutcome::Admitted {
            clipped: Pieces(self.clipped),
            written: Pieces(self.written),
            capped: Pieces(self.capped),
            refused: Pieces(self.refused),
        }
    }
}
