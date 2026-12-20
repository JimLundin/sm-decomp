use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::look::SpriteLook;
use super::order::SpriteFrameOrder;
use super::plane::{SpriteDecodedPlace, spot};
use super::request::SpriteDrawRequest;
use crate::budget::{
    self, Draw, HiddenSlots, InvalidCursor, PastTheReach, Pieces, Placement, Placing, Rules,
    SlotIndex, SlotsUsed,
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

    pub fn ordinary_points(&self) -> impl Iterator<Item = &SpritePlacedPiece> {
        let hidden = self.hidden;
        last_ordinary_writes(&self.writes)
            .into_iter()
            .filter(move |(slot, write)| {
                matches!(write.decoded, SpriteDecodedPlace::Point(_))
                    && !matches!(hidden, Some(hidden) if hidden.contains(*slot))
            })
            .map(|(_, write)| write)
    }
}

fn last_ordinary_writes(writes: &[SpritePlacedPiece]) -> BTreeMap<SlotIndex, &SpritePlacedPiece> {
    let mut slots = BTreeMap::new();
    for write in writes {
        if let Placement::Slot(slot) = write.placement {
            slots.insert(slot, write);
        }
    }
    slots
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
    requests: &[SpriteDrawRequest<'_>],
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
    requests: &[SpriteDrawRequest<'_>],
) -> Result<SpriteContribution, SpriteContributionRefused> {
    let used =
        SlotsUsed::restore(rules, from.0).map_err(SpriteContributionRefused::InvalidCursor)?;
    let planned = plan(rules, order, used, requests);
    if refusal(&planned.outcomes).is_some() {
        Err(SpriteContributionRefused::PastTheReach {
            outcomes: planned.outcomes,
        })
    } else {
        Ok(planned)
    }
}

fn refusal(outcomes: &[SpriteRequestOutcome]) -> Option<PastTheReach> {
    let refused = outcomes.iter().any(|outcome| {
        matches!(outcome, SpriteRequestOutcome::Admitted { refused, .. } if *refused != Pieces(0))
    });
    if refused { Some(PastTheReach) } else { None }
}

fn plan(
    rules: Rules,
    order: &SpriteFrameOrder,
    used: SlotsUsed,
    requests: &[SpriteDrawRequest<'_>],
) -> SpriteContribution {
    let mut outcomes = vec![SpriteRequestOutcome::MissingLayer; requests.len()];
    let mut listed: Vec<_> = requests
        .iter()
        .zip(&mut outcomes)
        .enumerate()
        .filter_map(|(index, (request, outcome))| {
            order
                .place_of(request.layer)
                .map(|layer| (layer, index, request, outcome))
        })
        .collect();
    listed.sort_unstable_by_key(|(layer, index, request, _)| (*layer, request.rank, *index));

    let mut drawing = Drawing {
        rules,
        used,
        writes: Vec::new(),
    };
    for (_, index, request, outcome) in listed {
        *outcome = drawing.request(SpriteRequestIndex(index), request);
    }
    SpriteContribution {
        writes: drawing.writes,
        outcomes,
        next: drawing.used,
    }
}

struct KeptPiece {
    index: SpritePieceIndex,
    decoded: SpriteDecodedPlace,
    look: SpriteLook,
}

fn kept_pieces(request: &SpriteDrawRequest<'_>) -> (Vec<KeptPiece>, Pieces, Pieces) {
    let mut kept = Vec::new();
    let mut count = 0_u16;
    let mut clipped = 0_u16;
    for (index, piece) in request.figure.pieces().iter().enumerate() {
        let Some(decoded) = spot(request.clip, request.place, piece) else {
            clipped = clipped.strict_add(1);
            continue;
        };
        count = count.strict_add(1);
        kept.push(KeptPiece {
            index: SpritePieceIndex(index),
            decoded,
            look: piece.look.resolved(request.art_base, request.colours),
        });
    }
    (kept, Pieces(count), Pieces(clipped))
}

struct Drawing {
    rules: Rules,
    used: SlotsUsed,
    writes: Vec<SpritePlacedPiece>,
}

impl Drawing {
    fn request(
        &mut self,
        index: SpriteRequestIndex,
        request: &SpriteDrawRequest<'_>,
    ) -> SpriteRequestOutcome {
        if matches!(request.window, Some(window) if !window.keeps(request.place)) {
            return SpriteRequestOutcome::OutsideWindow;
        }
        let (kept, count, clipped) = kept_pieces(request);
        let (capped, refused) = match request.placing {
            Placing::Wrapping => self.draw(index, Draw::Wrapping(count), &kept),
            Placing::Capped => self.draw(index, Draw::Capped(count), &kept),
            Placing::Lone => (Pieces(0), self.draw_alone(index, &kept)),
        };
        SpriteRequestOutcome::Admitted {
            clipped,
            written: Pieces(count.0.strict_sub(capped.0).strict_sub(refused.0)),
            capped,
            refused,
        }
    }

    fn draw_alone(&mut self, index: SpriteRequestIndex, kept: &[KeptPiece]) -> Pieces {
        let mut refused = 0;
        for piece in kept {
            let (_, count) = self.draw(index, Draw::Lone, core::slice::from_ref(piece));
            refused = count.0.strict_add(refused);
        }
        Pieces(refused)
    }

    fn draw(
        &mut self,
        request: SpriteRequestIndex,
        draw: Draw,
        kept: &[KeptPiece],
    ) -> (Pieces, Pieces) {
        let Ok(drawn) = budget::draw(self.rules, &mut self.used, draw) else {
            return (Pieces(0), draw.pieces());
        };
        self.writes.extend(
            drawn
                .placements
                .into_iter()
                .zip(kept)
                .map(|(placement, piece)| SpritePlacedPiece {
                    request,
                    piece: piece.index,
                    placement,
                    decoded: piece.decoded,
                    mode: draw.placing(),
                    look: piece.look,
                }),
        );
        (drawn.unshown, Pieces(0))
    }
}
