use super::DRAW_ORDER;
use crate::CinematicSpritePolicy;
use render::budget::{Pieces, Placing, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteFigure, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece,
    SpritePriority, SpriteRank, SpriteRequestOutcome, SpriteSize, frame,
};
use render::{ActorOwner, ColourOwner, OwnerSets, SpriteSet};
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
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
    };
    SpriteFigure::new(Vec::from([piece; 17]), Vec::new()).unwrap()
}

const OWNER: ColourOwner = ColourOwner::Actor(ActorOwner(0));

fn check_window_edges(figure: &SpriteFigure, rank: SpriteRank, sets: &OwnerSets) {
    let windowed =
        |y| CinematicSpritePolicy::windowed(rank).request(figure.clone(), Pair { x: 23, y }, OWNER);
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let edges = frame(
        Rules::REFERENCE,
        sets,
        &order,
        &[-129, -128, 382, 383].map(windowed),
    )
    .unwrap();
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
    let row = SpriteSet::of::<5>();
    let figure = small_figure(picture);
    let rank = SpriteRank::of::<7>();
    let sets = crate::cinematic_owner_sets([row]);
    check_window_edges(&figure, rank, &sets);

    let admitted =
        CinematicSpritePolicy::unwindowed(rank).request(figure, Pair { x: 23, y: 383 }, OWNER);
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    assert_eq!(admitted.rank, rank);
    let plan = frame(
        Rules {
            slots: TableSize::new(16).unwrap(),
        },
        &sets,
        &order,
        core::slice::from_ref(&admitted),
    )
    .unwrap();
    assert_eq!(plan.writes.len(), 16);
    let write = plan.writes.first().unwrap();
    assert_eq!(write.look.picture, picture);
    assert_eq!(write.look.colour_row, row);
    assert_eq!(write.mode, Placing::Capped);

    let moved = SpriteSet::of::<3>();
    let relocated = frame(
        Rules::REFERENCE,
        &crate::cinematic_owner_sets([moved]),
        &order,
        &[admitted],
    )
    .unwrap();
    assert_eq!(relocated.writes.first().unwrap().look.colour_row, moved);
}
