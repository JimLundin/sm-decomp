use render::budget::{Pieces, Placing};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteArtBase, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteLayer,
    SpriteLook, SpritePicture, SpritePiece, SpritePriority, SpriteRank, SpriteSize, SpriteSpan,
    SpriteWindow,
};
use render::{ColourOwner, SpriteSet};
use types::{Flip, Pair};

fn windowed_request() -> Option<SpriteDrawRequest> {
    let piece = SpritePiece {
        offset: PieceOffset::new(-7, 4)?,
        look: SpriteLook {
            size: SpriteSize::Large,
            picture: SpritePicture::new(321)?,
            colour_row: SpriteSet::of::<3>(),
            priority: SpritePriority::new(2)?,
            flip: Flip::None,
        },
    };
    Some(SpriteDrawRequest {
        layer: SpriteLayer::Effects,
        rank: SpriteRank::of::<47>(),
        figure: SpriteFigure::new(Vec::from([piece]), Vec::new())?,
        place: Pair { x: -19, y: 86 },
        colours: SpriteColours::Owner(ColourOwner::Beam),
        art_base: SpriteArtBase::new(123)?,
        placing: Placing::Capped,
        clip: SpriteClip::LeavesOut(SpriteSpan::new(12, 24)?),
        window: Some(SpriteWindow {
            rows: SpriteSpan::new(3, 100)?,
            columns: Some(SpriteSpan::new(-40, 50)?),
        }),
    })
}

#[test]
fn successive_requests_restore_all_fields_and_piece_counts() {
    let simple = SpriteDrawRequest::unclipped(
        SpriteLayer::Countdown,
        SpriteFigure::EMPTY,
        Pair { x: 0, y: 0 },
        Placing::Wrapping,
    );
    for (request, count) in [
        (simple, Pieces(0)),
        (windowed_request().unwrap(), Pieces(1)),
    ] {
        let text = toml::to_string(&request).unwrap();
        let restored: SpriteDrawRequest = toml::from_str(&text).unwrap();
        assert_eq!(restored.figure.count(), count);
        assert_eq!(restored, request);
    }
}

#[test]
fn loading_rejects_reversed_window_rows_and_out_of_range_art_base() {
    let text = toml::to_string(&windowed_request().unwrap()).unwrap();
    for (valid, invalid) in [
        ("from = 3", "from = 101"),
        ("art_base = 123", "art_base = 512"),
    ] {
        let malformed = text.replace(valid, invalid);
        assert_eq!(toml::from_str::<SpriteDrawRequest>(&malformed).ok(), None);
    }
}
