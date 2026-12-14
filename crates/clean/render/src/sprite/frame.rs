use super::figure::{SpriteColourRow, SpritePicture, SpritePiece, SpritePriority, SpriteSize};
use super::look::look;
use super::order::SpriteFrameOrder;
use super::plane::{PlaneSpot, spot};
use super::request::SpriteDrawRequest;
use crate::budget::{
    self, Draw, HiddenSlots, Pieces, Placement, Placing, Rules, SlotsUsed, begin_frame,
    finish_frame,
};
use types::Flip;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpriteRequestIndex(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpritePlacedPiece {
    pub request: SpriteRequestIndex,
    pub placement: Placement,
    pub column: u16,
    pub row: u8,
    pub size: SpriteSize,
    pub picture: SpritePicture,
    pub colour_row: SpriteColourRow,
    pub priority: SpritePriority,
    pub flip: Flip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteUnshown {
    pub request: SpriteRequestIndex,
    pub count: Pieces,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFrame {
    pub pieces: Vec<SpritePlacedPiece>,
    pub dropped: Vec<SpriteRequestIndex>,
    pub unshown: Vec<SpriteUnshown>,
    pub refused: Vec<SpriteRequestIndex>,
    pub hidden: Option<HiddenSlots>,
}

#[must_use]
pub fn frame(
    rules: Rules,
    order: &SpriteFrameOrder,
    requests: &[SpriteDrawRequest<'_>],
) -> SpriteFrame {
    let mut drawing = Drawing::begin(rules);
    for (request, drawn) in in_frame_order(order, requests) {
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
) -> Vec<(SpriteRequestIndex, &'list SpriteDrawRequest<'figure>)> {
    let mut listed: Vec<_> = requests
        .iter()
        .enumerate()
        .filter_map(|(index, request)| {
            order
                .place_of(request.layer)
                .map(|layer_place| (layer_place, SpriteRequestIndex(index), request))
        })
        .collect();
    listed.sort_by_key(|&(layer_place, _, request)| (layer_place, request.rank));
    listed
        .into_iter()
        .map(|(_, index, request)| (index, request))
        .collect()
}

struct KeptPiece {
    spot: PlaneSpot,
    look: SpritePiece,
}

fn kept_pieces(request: &SpriteDrawRequest<'_>) -> Vec<KeptPiece> {
    request
        .figure
        .pieces()
        .iter()
        .filter_map(|piece| {
            spot(request.clip, request.place, piece).map(|spot| KeptPiece {
                spot,
                look: look(*piece, request.art_base, request.colours),
            })
        })
        .collect()
}

fn pieces_of(kept: &[KeptPiece]) -> Pieces {
    let Ok(count) = u16::try_from(kept.len()) else {
        return Pieces(u16::MAX);
    };
    Pieces(count)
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
                size: piece.look.size,
                picture: piece.look.picture,
                colour_row: piece.look.colour_row,
                priority: piece.look.priority,
                flip: piece.look.flip,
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
