use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::look::{ResolvedColours, SpriteLook};
use super::order::{SpriteFrameOrder, SpriteRank};
use super::plane::{SpriteDecodedPlace, spot};
use super::request::SpriteDrawRequest;
use crate::budget::{
    self, HiddenSlots, InvalidCursor, PastTheReach, Pieces, Placement, Placing, Rules, SlotIndex,
    SlotsUsed,
};
use crate::palette::{NoOwnerSet, OwnerSets};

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
    pub rules: Rules,
    pub next: SlotsUsed,
    pub writes: Vec<SpritePlacedPiece>,
    pub outcomes: Vec<SpriteRequestOutcome>,
    pub hidden: Option<HiddenSlots>,
}

impl SpriteFrame {
    #[must_use]
    pub fn refusal(&self) -> Option<PastTheReach> {
        refusal(&self.outcomes)
    }

    pub fn ordinary_points(&self) -> impl Iterator<Item = &SpritePlacedPiece> {
        let hidden = self.hidden;
        last_ordinary_writes(&self.writes)
            .into_iter()
            .filter(move |&(slot, write)| {
                matches!(write.decoded, SpriteDecodedPlace::Point(_))
                    && !matches!(hidden, Some(slots) if slots.has_slot(slot))
            })
            .map(|(_, write)| write)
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
    pub rules: Rules,
    pub writes: Vec<SpritePlacedPiece>,
    pub outcomes: Vec<SpriteRequestOutcome>,
    pub next: SlotsUsed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpriteContributionRefused {
    InvalidCursor(InvalidCursor),
    NoOwnerSet(NoOwnerSet),
    PastTheReach { outcomes: Vec<SpriteRequestOutcome> },
}

#[derive(Clone, Copy)]
pub struct SpriteFrameInputs<'a> {
    pub rules: Rules,
    pub sets: &'a OwnerSets,
}

pub fn frame(
    rules: Rules,
    sets: &OwnerSets,
    order: &SpriteFrameOrder,
    requests: &[SpriteDrawRequest],
) -> Result<SpriteFrame, NoOwnerSet> {
    let mut used = SlotsUsed::NONE;
    used.begin_frame();
    let SpriteContribution {
        writes,
        outcomes,
        next,
        ..
    } = plan(SpriteFrameInputs { rules, sets }, order, used, requests)?;
    used = next;
    let hidden = budget::finish_frame(rules, &mut used);
    Ok(SpriteFrame {
        rules,
        next,
        writes,
        outcomes,
        hidden,
    })
}

pub fn contribution(
    inputs: SpriteFrameInputs<'_>,
    order: &SpriteFrameOrder,
    from: SlotsUsed,
    requests: &[SpriteDrawRequest],
) -> Result<SpriteContribution, SpriteContributionRefused> {
    let used = from
        .checked(inputs.rules)
        .map_err(SpriteContributionRefused::InvalidCursor)?;
    let planned =
        plan(inputs, order, used, requests).map_err(SpriteContributionRefused::NoOwnerSet)?;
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
    inputs: SpriteFrameInputs<'_>,
    order: &SpriteFrameOrder,
    used: SlotsUsed,
    requests: &[SpriteDrawRequest],
) -> Result<SpriteContribution, NoOwnerSet> {
    let mut drawing = Drawing {
        rules: inputs.rules,
        used,
        writes: Vec::new(),
    };
    let drawn = scheduled(order, requests)
        .into_iter()
        .filter_map(|draw| drawing.draw(&draw, inputs.sets, requests))
        .collect::<Result<Vec<_>, _>>()?;
    let outcomes = (0..requests.len())
        .map(|index| {
            drawn
                .iter()
                .find(|draw| draw.index == SpriteRequestIndex(index))
                .map(|draw| draw.outcome)
                .unwrap_or(SpriteRequestOutcome::MissingLayer)
        })
        .collect();
    Ok(SpriteContribution {
        rules: inputs.rules,
        writes: drawing.writes,
        outcomes,
        next: drawing.used,
    })
}

fn scheduled(order: &SpriteFrameOrder, requests: &[SpriteDrawRequest]) -> BTreeSet<ScheduledDraw> {
    BTreeSet::from_iter(requests.iter().enumerate().filter_map(|(index, request)| {
        order.place_of(request.layer).map(|layer| ScheduledDraw {
            layer,
            rank: request.rank,
            index: SpriteRequestIndex(index),
        })
    }))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ScheduledDraw {
    layer: usize,
    rank: SpriteRank,
    index: SpriteRequestIndex,
}

struct Drawing {
    rules: Rules,
    used: SlotsUsed,
    writes: Vec<SpritePlacedPiece>,
}

struct DrawnRequest {
    index: SpriteRequestIndex,
    outcome: SpriteRequestOutcome,
}

impl Drawing {
    fn draw(
        &mut self,
        draw: &ScheduledDraw,
        sets: &OwnerSets,
        requests: &[SpriteDrawRequest],
    ) -> Option<Result<DrawnRequest, NoOwnerSet>> {
        let SpriteRequestIndex(at) = draw.index;
        let request = requests.get(at)?;
        Some(
            draw_request(self, sets, draw.index, request).map(|outcome| DrawnRequest {
                index: draw.index,
                outcome,
            }),
        )
    }
}

fn draw_request(
    drawing: &mut Drawing,
    sets: &OwnerSets,
    index: SpriteRequestIndex,
    request: &SpriteDrawRequest,
) -> Result<SpriteRequestOutcome, NoOwnerSet> {
    if matches!(request.window, Some(window) if !window.has_point(request.place)) {
        Ok(SpriteRequestOutcome::OutsideWindow)
    } else {
        let colours = request.colours.resolve(sets)?;
        Ok(draw_pieces(drawing, index, request, colours))
    }
}

fn draw_pieces(
    drawing: &mut Drawing,
    index: SpriteRequestIndex,
    request: &SpriteDrawRequest,
    colours: ResolvedColours,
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
                        look: piece.look.resolved(request.art_base, colours),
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
