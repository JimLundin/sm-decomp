use std::collections::BTreeMap;

use super::look::SpriteLook;
use super::order::SpriteFrameOrder;
use super::plane::{PlaneSpot, SpriteDecodedPlace, spot};
use super::request::SpriteDrawRequest;
use crate::budget::{
    self, Draw, HiddenSlots, Pieces, Placement, Placing, Rules, SlotIndex, SlotsUsed, begin_frame,
    finish_frame,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpriteRequestIndex(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpritePlacedPiece {
    pub request: SpriteRequestIndex,
    pub placement: Placement,
    pub column: u16,
    pub row: u8,
    pub decoded: SpriteDecodedPlace,
    pub mode: Placing,
    pub look: SpriteLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteUnshown {
    pub request: SpriteRequestIndex,
    pub count: Pieces,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFrame {
    pub pieces: Vec<SpritePlacedPiece>,
    pub missing_layers: Vec<SpriteRequestIndex>,
    pub dropped: Vec<SpriteRequestIndex>,
    pub unshown: Vec<SpriteUnshown>,
    pub refused: Vec<SpriteRequestIndex>,
    pub hidden: Option<HiddenSlots>,
}

impl SpriteFrame {
    #[must_use]
    pub fn survivors(&self) -> BTreeMap<SlotIndex, &SpritePlacedPiece> {
        let mut last_writes = BTreeMap::new();
        for piece in &self.pieces {
            if let Placement::Slot(slot) = piece.placement {
                last_writes.insert(slot, piece);
            }
        }
        if let Some(hidden) = self.hidden {
            last_writes.retain(|slot, _| !(hidden.first..=hidden.last).contains(slot));
        }
        last_writes
    }
}

#[must_use]
pub fn frame(
    rules: Rules,
    order: &SpriteFrameOrder,
    requests: &[SpriteDrawRequest<'_>],
) -> SpriteFrame {
    let mut drawing = Drawing::begin(rules);
    let listed = in_frame_order(order, requests, &mut drawing.frame.missing_layers);
    for (request, drawn) in listed {
        if window_keeps(drawn) {
            drawing.request(request, drawn);
        } else {
            drawing.frame.dropped.push(request);
        }
    }
    drawing.finish()
}

fn window_keeps(request: &SpriteDrawRequest<'_>) -> bool {
    let Some(window) = request.window else {
        return true;
    };
    window.keeps(request.place)
}

fn in_frame_order<'list, 'figure>(
    order: &SpriteFrameOrder,
    requests: &'list [SpriteDrawRequest<'figure>],
    missing_layers: &mut Vec<SpriteRequestIndex>,
) -> Vec<(SpriteRequestIndex, &'list SpriteDrawRequest<'figure>)> {
    let mut listed = Vec::new();
    for (index, request) in requests.iter().enumerate() {
        match order.place_of(request.layer) {
            Some(layer_place) => listed.push((layer_place, SpriteRequestIndex(index), request)),
            None => missing_layers.push(SpriteRequestIndex(index)),
        }
    }
    listed.sort_by_key(|&(layer_place, _, request)| (layer_place, request.rank));
    listed
        .into_iter()
        .map(|(_, index, request)| (index, request))
        .collect()
}

struct KeptPiece {
    spot: PlaneSpot,
    look: SpriteLook,
}

fn kept_pieces(request: &SpriteDrawRequest<'_>) -> Vec<KeptPiece> {
    request
        .figure
        .pieces()
        .iter()
        .filter_map(|piece| {
            spot(request.clip, request.place, piece).map(|spot| KeptPiece {
                spot,
                look: piece.look().resolved(request.art_base, request.colours),
            })
        })
        .collect()
}

fn pieces_of(kept: &[KeptPiece]) -> Pieces {
    Pieces(u16::try_from(kept.len()).unwrap_or(u16::MAX))
}

struct Drawing {
    rules: Rules,
    used: SlotsUsed,
    frame: SpriteFrame,
}

impl Drawing {
    const fn begin(rules: Rules) -> Self {
        let mut used = SlotsUsed::NONE;
        begin_frame(&mut used);
        Self {
            rules,
            used,
            frame: SpriteFrame {
                pieces: Vec::new(),
                missing_layers: Vec::new(),
                dropped: Vec::new(),
                unshown: Vec::new(),
                refused: Vec::new(),
                hidden: None,
            },
        }
    }

    fn request(&mut self, request: SpriteRequestIndex, drawn: &SpriteDrawRequest<'_>) {
        let kept = kept_pieces(drawn);
        match drawn.placing {
            Placing::Wrapping => self.draw(request, Draw::Wrapping(pieces_of(&kept)), &kept),
            Placing::Capped => self.draw(request, Draw::Capped(pieces_of(&kept)), &kept),
            Placing::Lone => self.draw_each_alone(request, &kept),
        }
    }

    fn draw_each_alone(&mut self, request: SpriteRequestIndex, kept: &[KeptPiece]) {
        for piece in kept {
            self.draw(request, Draw::Lone, core::slice::from_ref(piece));
        }
    }

    fn draw(&mut self, request: SpriteRequestIndex, draw: Draw, kept: &[KeptPiece]) {
        let Ok(drawn) = budget::draw(self.rules, &mut self.used, draw) else {
            self.frame.refused.push(request);
            return;
        };
        let placed = drawn
            .placements
            .into_iter()
            .zip(kept)
            .map(|(placement, piece)| SpritePlacedPiece {
                request,
                placement,
                column: piece.spot.column,
                row: piece.spot.row,
                decoded: piece.spot.decoded,
                mode: draw.placing(),
                look: piece.look,
            });
        self.frame.pieces.extend(placed);
        if drawn.unshown != Pieces(0) {
            self.frame.unshown.push(SpriteUnshown {
                request,
                count: drawn.unshown,
            });
        }
    }

    fn finish(mut self) -> SpriteFrame {
        self.frame.dropped.sort_unstable();
        self.frame.hidden = finish_frame(self.rules, &mut self.used);
        self.frame
    }
}
