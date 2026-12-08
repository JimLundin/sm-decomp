use types::Flip;

use super::figure::{SpriteColourRow, SpritePicture, SpritePiece, SpritePriority};
use super::request::SpriteColours;

const ART_PICTURES: u16 = 512;
const FLIPS_IN_TURN: [Flip; 4] = [Flip::None, Flip::Across, Flip::Down, Flip::Both];

pub fn look(piece: SpritePiece, art_base: SpritePicture, colours: SpriteColours) -> SpritePiece {
    let moved = on_art_base(piece, art_base);
    SpritePiece {
        colour_row: coloured(moved.colour_row, colours),
        ..moved
    }
}

fn on_art_base(piece: SpritePiece, art_base: SpritePicture) -> SpritePiece {
    let reach = piece.picture.get().strict_add(art_base.get());
    let past_the_last = reach.checked_sub(ART_PICTURES).and_then(SpritePicture::new);
    match (SpritePicture::new(reach), past_the_last) {
        (Some(picture), _) => SpritePiece { picture, ..piece },
        (None, Some(picture)) => carried(SpritePiece { picture, ..piece }),
        (None, None) => piece,
    }
}

fn carried(piece: SpritePiece) -> SpritePiece {
    if let Some(colour_row) = SpriteColourRow::new(piece.colour_row.get().strict_add(1)) {
        return SpritePiece {
            colour_row,
            ..piece
        };
    }
    let piece = SpritePiece {
        colour_row: SpriteColourRow::FIRST,
        ..piece
    };
    if let Some(priority) = SpritePriority::new(piece.priority.get().strict_add(1)) {
        return SpritePiece { priority, ..piece };
    }
    SpritePiece {
        priority: SpritePriority::BEHIND_ALL,
        flip: next_flip(piece.flip),
        ..piece
    }
}

fn next_flip(flip: Flip) -> Flip {
    FLIPS_IN_TURN
        .iter()
        .cycle()
        .skip_while(|turn| **turn != flip)
        .nth(1)
        .copied()
        .unwrap_or(flip)
}

fn coloured(own: SpriteColourRow, colours: SpriteColours) -> SpriteColourRow {
    match colours {
        SpriteColours::Own => own,
        SpriteColours::Replaced(row) => row,
        SpriteColours::Joined(row) => SpriteColourRow::new(own.get() | row.get()).unwrap_or(row),
    }
}
