use super::DRAW_ORDER;
use crate::CinematicSpritePolicy;
use render::budget::{Pieces, Placing, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteColourRow, SpriteFigure, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture,
    SpritePiece, SpritePriority, SpriteRank, SpriteRequestOutcome, SpriteSize, frame,
};
use types::{Flip, Pair};

#[test]
fn the_order_names_each_kind_once() {
    for (index, kind) in DRAW_ORDER.iter().enumerate() {
        assert_eq!(
            DRAW_ORDER.iter().take(index).position(|seen| seen == kind),
            None,
            "{kind:?} twice"
        );
    }
}

fn small_figure(picture: SpritePicture) -> SpriteFigure {
    let piece = SpritePiece {
        offset: PieceOffset::new(0, 0).unwrap(),
        look: SpriteLook {
            size: SpriteSize::Small,
            picture,
            colour_row: SpriteColourRow::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
    };
    SpriteFigure::new(Vec::from([piece; 17]), Vec::new()).unwrap()
}

fn check_window_edges(figure: &SpriteFigure, rank: SpriteRank, row: SpriteColourRow) {
    let windowed =
        |y| CinematicSpritePolicy::windowed(rank).request(figure.clone(), Pair { x: 23, y }, row);
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let edges = frame(
        Rules::REFERENCE,
        &order,
        &[-129, -128, 382, 383].map(windowed),
    );
    let whole = SpriteRequestOutcome::Admitted {
        clipped: Pieces(0),
        written: Pieces(17),
        capped: Pieces(0),
        refused: Pieces(0),
    };
    assert_eq!(
        edges.outcomes,
        [
            SpriteRequestOutcome::OutsideWindow,
            whole,
            whole,
            SpriteRequestOutcome::OutsideWindow
        ]
    );
}

#[test]
fn cinematic_requests_keep_authored_picture_palette_and_window_choice() {
    let picture = SpritePicture::new(41).unwrap();
    let row = SpriteColourRow::of::<5>();
    let figure = small_figure(picture);
    let rank = SpriteRank::of::<7>();
    check_window_edges(&figure, rank, row);

    let admitted =
        CinematicSpritePolicy::unwindowed(rank).request(figure, Pair { x: 23, y: 383 }, row);
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    assert_eq!(admitted.rank, rank);
    let plan = frame(
        Rules {
            slots: TableSize::new(16).unwrap(),
        },
        &order,
        &[admitted],
    );
    assert_eq!(plan.writes.len(), 16);
    let write = plan.writes.first().unwrap();
    assert_eq!(write.look.picture, picture);
    assert_eq!(write.look.colour_row, row);
    assert_eq!(write.mode, Placing::Capped);
}
