use super::DRAW_ORDER;

#[test]
fn the_order_names_each_kind_once() {
    for (index, kind) in DRAW_ORDER.iter().enumerate() {
        assert!(!DRAW_ORDER[..index].contains(kind), "{kind:?} twice");
    }
}

#[test]
fn cinematic_requests_keep_authored_picture_palette_and_window_choice() -> Result<(), String> {
    use crate::CinematicSpritePolicy;
    use render::budget::{Placing, Rules, TableSize};
    use render::piece::PieceOffset;
    use render::sprite::{
        SpriteColourRow, SpriteFigure, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture,
        SpritePiece, SpritePriority, SpriteRank, SpriteRequestOutcome, SpriteSize, frame,
    };
    use types::{Flip, Pair};

    let picture = SpritePicture::new(41).unwrap();
    let row = SpriteColourRow::of::<5>();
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
    let figure = SpriteFigure::new(Vec::from([piece; 17]), Vec::new()).unwrap();
    let rank = SpriteRank::of::<7>();
    let windowed =
        |y| CinematicSpritePolicy::windowed(rank).request(&figure, Pair { x: 23, y }, row);
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let edges = frame(
        Rules::REFERENCE,
        &order,
        &[-129, -128, 382, 383].map(windowed),
    );
    let [
        SpriteRequestOutcome::OutsideWindow,
        SpriteRequestOutcome::Admitted { .. },
        SpriteRequestOutcome::Admitted { .. },
        SpriteRequestOutcome::OutsideWindow,
    ] = edges.outcomes.as_slice()
    else {
        return Err("expected [ SpriteRequestOutcome::OutsideWindow, SpriteRequestOutcome::Admitted { .. }, SpriteRequestOutcome::Admitted { .. }, SpriteRequestOutcome::OutsideWindow ]".into());
    };

    let admitted =
        CinematicSpritePolicy::unwindowed(rank).request(&figure, Pair { x: 23, y: 383 }, row);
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
    Ok(())
}
