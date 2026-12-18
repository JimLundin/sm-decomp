use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use types::{Flip, Pair};

use super::HIDDEN_Y;
use crate::intent::{Placing, SpriteDraw, SpritePiece};
use crate::state::video::{NmiBatch, OamEntry};
use render::budget::{Placing as Budget, SlotsUsed};

fn batch(sprites: u16) -> NmiBatch {
    let mut batch = NmiBatch::default();
    for (index, entry) in batch.oam.low.iter_mut().enumerate() {
        let tile = u8::try_from(index).unwrap();
        *entry = OamEntry {
            x: 1,
            y: 2,
            tile,
            attributes: 3,
        };
    }
    batch.oam.high = [0xFF; _];
    batch.sprites = SlotsUsed(sprites);
    batch
}

fn look(tile: u16, palette: u8, priority: u8) -> SpriteAttributes {
    SpriteAttributes {
        tile,
        palette,
        priority,
        flip: Flip::None,
    }
}

fn piece(x: i32, y: i32, placing: Placing) -> SpritePiece {
    SpritePiece {
        at: Pair { x, y },
        look: look(0x21, 1, 3),
        placing,
    }
}

fn drawn(pieces: Vec<SpritePiece>, from: u16) -> NmiBatch {
    let mut batch = NmiBatch {
        sprites: SlotsUsed(from),
        ..NmiBatch::default()
    };
    batch
        .draw_sprites(Budget::Wrapping, &SpriteDraw { pieces })
        .unwrap();
    batch
}

#[test]
fn a_spritemap_places_its_pieces_by_their_offsets() {
    let map = Spritemap {
        entries: vec![
            SpritemapEntry {
                x: -7,
                y: 0xF8,
                size: SpriteSize::Large,
                attributes: look(0, 4, 2),
            },
            SpritemapEntry {
                x: 10,
                y: 5,
                size: SpriteSize::Small,
                attributes: look(0x21, 0, 0),
            },
        ],
    };
    let mut draw = SpriteDraw::default();
    draw.place(&map, Pair { x: 3, y: 0x80 });
    let places: Vec<_> = draw.pieces.iter().map(|piece| piece.at).collect();
    assert_eq!(places, [Pair { x: -4, y: 0x78 }, Pair { x: 13, y: 0x85 }]);
    assert_eq!(draw.pieces[0].placing, Placing::Mapped(SpriteSize::Large));
}

#[test]
fn room_effects_hide_vertical_overruns_without_reordering_pieces() {
    let picture = Spritemap {
        entries: vec![
            SpritemapEntry {
                x: -4,
                y: 0xfc,
                size: SpriteSize::Large,
                attributes: look(0x23, 5, 2),
            },
            SpritemapEntry {
                x: 4,
                y: 4,
                size: SpriteSize::Small,
                attributes: look(0x45, 5, 2),
            },
        ],
    };
    let mut batch = NmiBatch {
        sprites: SlotsUsed(1),
        ..NmiBatch::default()
    };
    batch
        .draw_room_effect(&picture, Pair { x: 0, y: -2 })
        .unwrap();
    batch
        .draw_room_effect(&picture, Pair { x: 0, y: 254 })
        .unwrap();
    let compact = |entry: &OamEntry| (entry.x, entry.y, entry.tile);
    assert_eq!(
        batch.oam.low[1..5].iter().map(compact).collect::<Vec<_>>(),
        [
            (252, HIDDEN_Y, 0x23),
            (4, 2, 0x45),
            (252, 250, 0x23),
            (4, HIDDEN_Y, 0x45)
        ]
    );
    assert_eq!(batch.sprites, SlotsUsed(5));
    assert_eq!(batch.oam.high[0], 0b1100_1100);
}

#[test]
fn mapped_pieces_write_from_the_count_with_their_high_bits() {
    let large = Placing::Mapped(SpriteSize::Large);
    let small = Placing::Mapped(SpriteSize::Small);
    let drawn = drawn(vec![piece(-4, 0x78, large), piece(13, 0x185, small)], 3);
    assert_eq!(
        [drawn.oam.low[3], drawn.oam.low[4]],
        [
            OamEntry {
                x: 0xFC,
                y: 0x78,
                tile: 0x21,
                attributes: 0x32
            },
            OamEntry {
                x: 13,
                y: 0x85,
                tile: 0x21,
                attributes: 0x32
            }
        ]
    );
    assert_eq!(drawn.oam.high[0], 0b1100_0000);
    assert_eq!(drawn.oam.high[1], 0);
    assert_eq!(drawn.sprites, SlotsUsed(5));
}

#[test]
fn a_far_piece_wraps_its_x_at_512() {
    let small = Placing::Mapped(SpriteSize::Small);
    let drawn = drawn(vec![piece(512 + 20, 256 + 7, small)], 0);
    assert_eq!((drawn.oam.low[0].x, drawn.oam.low[0].y), (20, 7));
    assert_eq!(drawn.oam.high[0], 0);
}

#[test]
fn a_lone_sprite_keeps_the_low_table_only() {
    let lone = drawn(vec![piece(0x105, 9, Placing::Lone)], 0);
    assert_eq!((lone.oam.low[0].x, lone.oam.low[0].y), (5, 9));
    assert_eq!(lone.oam.high[0], 0);
}

#[test]
fn clipping_a_puff_leaves_the_sprite_slot_available() {
    let mut written = batch(3);
    written.write_clipped_puff_x(29).unwrap();
    assert_eq!(
        written.oam.low[3],
        OamEntry {
            x: 29,
            y: 0,
            tile: 3,
            attributes: 3,
        }
    );
    assert_eq!(written.oam.high, [0xff; _]);
    assert_eq!(written.sprites, SlotsUsed(3));

    written.finalise_oam();
    assert_eq!((written.oam.low[3].x, written.oam.low[3].y), (29, HIDDEN_Y));
}

#[test]
fn an_empty_frame_hides_every_entry_and_clears_the_high_table() {
    let mut empty = batch(9);
    empty.clear_high_oam();
    empty.restart_sprites();
    empty.finalise_oam();
    assert!(empty.oam.low.iter().all(|entry| entry.y == HIDDEN_Y));
    assert_eq!(empty.oam.high, [0; _]);
}

#[test]
fn a_sprite_frame_writes_its_pieces_and_hides_the_rest() {
    use render::budget::{Placing as Budgeted, Rules};
    use render::piece::PieceOffset;
    use render::sprite::{
        SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure,
        SpriteFrameOrder, SpriteLayer, SpritePicture, SpritePiece as Piece, SpritePriority,
        SpriteRank, SpriteSize as Size, frame,
    };
    let figure = SpriteFigure::new(vec![Piece {
        offset: PieceOffset::new(4, -2).unwrap(),
        size: Size::Large,
        picture: SpritePicture::new(0x121).unwrap(),
        colour_row: SpriteColourRow::FIRST,
        priority: SpritePriority::new(2).unwrap(),
        flip: types::Flip::Down,
    }])
    .unwrap();
    let request = SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<0>(),
        figure: &figure,
        place: Pair { x: 296, y: 12 },
        colours: SpriteColours::Replaced(SpriteColourRow::new(5).unwrap()),
        art_base: SpritePicture::FIRST,
        placing: Budgeted::Capped,
        clip: SpriteClip::Parks,
        window: None,
    };
    let sprites = frame(
        Rules::REFERENCE,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        &[request],
    );
    let mut batch = batch(3);
    batch.write_sprite_frame(&sprites).unwrap();
    let written = look(0x121, 5, 2);
    let [tile, attributes] = SpriteAttributes {
        flip: Flip::Down,
        ..written
    }
    .word()
    .to_le_bytes();
    assert_eq!(
        batch.oam.low[0],
        OamEntry {
            x: 44,
            y: 10,
            tile,
            attributes,
        }
    );
    assert_eq!(batch.oam.high[0], 0b11);
    assert!(batch.oam.low[1..].iter().all(|entry| entry.y == HIDDEN_Y));
    assert_eq!(batch.sprites, SlotsUsed::NONE);

    let wrapping = SpriteFigure::new(vec![
        Piece {
            size: Size::Small,
            picture: SpritePicture::new(0x20).unwrap(),
            ..figure.pieces()[0]
        };
        usize::from(Rules::REFERENCE.slots.slots())
    ])
    .unwrap();
    let after = SpriteDrawRequest {
        figure: &wrapping,
        placing: Budgeted::Wrapping,
        place: Pair { x: 20, y: 24 },
        ..request
    };
    let wrapped = frame(
        Rules::REFERENCE,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        &[request, after],
    );
    batch.write_sprite_frame(&wrapped).unwrap();
    assert_eq!(
        (
            batch.oam.low[0].x,
            batch.oam.low[0].y,
            batch.oam.low[0].tile
        ),
        (24, 22, 0x20)
    );
    assert_eq!(batch.oam.high[0], 0b11);
    assert_eq!(
        (
            batch.oam.low[1].x,
            batch.oam.low[1].y,
            batch.oam.low[1].tile
        ),
        (24, HIDDEN_Y, 0x20)
    );
    assert!(batch.oam.low[1..].iter().all(|entry| entry.y == HIDDEN_Y));
}

#[test]
fn lone_placed_writes_preserve_the_low_entry_without_size_or_column_settings() {
    use render::budget::{Placing::Lone, Rules};
    use render::piece::PieceOffset;
    use render::sprite::{
        SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure,
        SpriteFrameOrder, SpriteLayer, SpritePicture, SpritePiece as Piece, SpritePriority,
        SpriteRank, SpriteSize as Size, frame,
    };

    let large = Piece {
        offset: PieceOffset::new(0, 0).unwrap(),
        size: Size::Large,
        picture: SpritePicture::new(0x121).unwrap(),
        colour_row: SpriteColourRow::new(5).unwrap(),
        priority: SpritePriority::new(2).unwrap(),
        flip: Flip::Down,
    };
    let lone_figure = SpriteFigure::new(vec![large]).unwrap();
    let lone = SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<1>(),
        figure: &lone_figure,
        place: Pair { x: -1, y: 12 },
        colours: SpriteColours::Own,
        art_base: SpritePicture::FIRST,
        placing: Lone,
        clip: SpriteClip::Wraps,
        window: None,
    };
    let order = &SpriteFrameOrder::ANY_OTHER_SCREEN;
    let mut normal = batch(0);
    normal
        .write_sprite_frame(&frame(Rules::REFERENCE, order, &[lone]))
        .unwrap();
    let [tile, attributes] = SpriteAttributes {
        flip: Flip::Down,
        ..look(0x121, 5, 2)
    }
    .word()
    .to_le_bytes();
    assert_eq!(
        normal.oam.low[0],
        OamEntry {
            x: 255,
            y: 12,
            tile,
            attributes,
        }
    );
    assert_eq!(normal.oam.high, [0; _]);

    let filler = SpriteFigure::new(vec![
        Piece {
            size: Size::Small,
            ..large
        };
        usize::from(Rules::REFERENCE.slots.slots())
    ])
    .unwrap();
    let first = SpriteDrawRequest {
        rank: SpriteRank::of::<0>(),
        figure: &filler,
        place: Pair { x: 10, y: 9 },
        placing: Budget::Capped,
        ..lone
    };
    let mut full = batch(0);
    full.write_sprite_frame(&frame(Rules::REFERENCE, order, &[first, lone]))
        .unwrap();
    assert_eq!(&full.oam.high[..4], &[255, 12, tile, attributes]);
    assert_eq!(full.oam.low[0].x, 10);
    assert_eq!(full.oam.low[0].y, 9);
}

#[test]
fn owner_writes_are_atomic_and_keep_the_carried_table() {
    use crate::exact::encode::sprites::Unencodable;
    use crate::production::sprite_budget::Refusal;
    use render::budget::Rules;
    use render::piece::PieceOffset;
    use render::sprite::{
        SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure,
        SpriteFrameOrder, SpriteLayer, SpritePicture, SpritePiece, SpritePriority, SpriteRank,
        SpriteSize, contribution,
    };

    let figure = SpriteFigure::new(vec![SpritePiece {
        offset: PieceOffset::new(0, 0).unwrap(),
        size: SpriteSize::Large,
        picture: SpritePicture::new(13).unwrap(),
        colour_row: SpriteColourRow::FIRST,
        priority: SpritePriority::BEHIND_ALL,
        flip: Flip::None,
    }])
    .unwrap();
    let ordinary = SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<0>(),
        figure: &figure,
        place: Pair { x: 31, y: 19 },
        colours: SpriteColours::Own,
        art_base: SpritePicture::FIRST,
        placing: Budget::Lone,
        clip: SpriteClip::Wraps,
        window: None,
    };
    let beyond = SpriteDrawRequest {
        place: Pair { x: 260, y: 20 },
        placing: Budget::Wrapping,
        ..ordinary
    };
    let order = &SpriteFrameOrder::ANY_OTHER_SCREEN;
    let mut seeded = batch(127);
    let before = seeded.oam;
    let refused =
        contribution(Rules::REFERENCE, order, seeded.sprites, &[ordinary, beyond]).unwrap();
    assert_eq!(
        seeded.append_sprite_writes(&refused),
        Err(Refusal::Unencodable(Unencodable::StrayWrite))
    );
    assert_eq!(seeded.oam, before);
    assert_eq!(seeded.sprites, SlotsUsed(127));

    let accepted = contribution(Rules::REFERENCE, order, seeded.sprites, &[ordinary]).unwrap();
    seeded.append_sprite_writes(&accepted).unwrap();
    assert_eq!(seeded.sprites, SlotsUsed(128));
    assert_eq!(seeded.oam.high, before.high);
    assert_eq!(&seeded.oam.low[..127], &before.low[..127]);
    assert_eq!(
        seeded.oam.low[127],
        OamEntry {
            x: 31,
            y: 19,
            tile: 13,
            attributes: 0,
        }
    );

    let carried = SpriteFigure::new(vec![
        SpritePiece {
            offset: PieceOffset::new(7, 4).unwrap(),
            size: SpriteSize::Small,
            picture: SpritePicture::new(5).unwrap(),
            ..figure.pieces()[0]
        },
        SpritePiece {
            offset: PieceOffset::new(6, 7).unwrap(),
            ..figure.pieces()[0]
        },
    ])
    .unwrap();
    let wrapping = SpriteDrawRequest {
        figure: &carried,
        place: Pair { x: 0, y: 0 },
        placing: Budget::Wrapping,
        ..ordinary
    };
    let wrapped = contribution(Rules::REFERENCE, order, seeded.sprites, &[wrapping]).unwrap();
    let previous_hidden = seeded.oam.low[2];
    seeded.append_sprite_writes(&wrapped).unwrap();
    assert_eq!(seeded.sprites, SlotsUsed(2));
    assert_eq!(&seeded.oam.high[..4], &[15, 4, 5, 0]);
    assert_eq!(&seeded.oam.high[4..], &before.high[4..]);
    assert_eq!(seeded.oam.low[1].y, 7);
    assert_eq!(seeded.oam.low[2], previous_hidden);

    let settings = seeded.oam.high;
    seeded.finalise_oam();
    assert_eq!(seeded.sprites, SlotsUsed::NONE);
    assert_eq!(seeded.oam.high, settings);
    assert_eq!(
        seeded.oam.low[2],
        OamEntry {
            y: HIDDEN_Y,
            ..previous_hidden
        }
    );
    assert_eq!(seeded.oam.low[1].y, 7);
}

#[test]
fn late_exhaust_refusal_keeps_the_batch_intact() {
    use crate::production::sprite_budget::Refusal;
    use render::budget::Rules;
    use render::sprite::SpriteLayer;

    let mut batch = NmiBatch {
        sprites: SlotsUsed(Rules::REFERENCE.slots.reach().strict_sub(1)),
        ..NmiBatch::default()
    };
    let before = batch.clone();
    let mut visit = SpriteDraw::default();
    visit.lone(Pair { x: 7, y: 5 }, SpriteAttributes::default());
    visit.lone(Pair { x: 9, y: 11 }, SpriteAttributes::default());

    assert_eq!(
        batch.append_archived_draw(&visit, Budget::Wrapping, SpriteLayer::SamusShots),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(batch, before);
}
