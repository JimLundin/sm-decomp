use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use types::{Flip, Pair};

use super::HIDDEN_Y;
use crate::state::video::{NmiBatch, OAM_HIGH_BYTES, Oam, OamEntry};
use data::assets::actors::BASE_COLOURS;
use render::budget::Placing;
use render::budget::Rules;
use render::budget::SlotsUsed;
use render::piece::PieceOffset;
use render::sprite;
use render::sprite::{
    SpriteArtBase, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrameInputs,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePriority, SpriteRank,
    contribution, frame,
};
use render::{ActorOwner, ColourOwner, NoOwnerSet, SpriteSet};

fn batch(sprites: u16) -> NmiBatch {
    NmiBatch {
        oam: Oam {
            low: core::array::from_fn(|index| OamEntry {
                x: 1,
                y: 2,
                tile: u8::try_from(index).unwrap(),
                attributes: 3,
            }),
            high: [0xFF; OAM_HIGH_BYTES],
        },
        sprites: render::budget::Cursor::restore(render::budget::Rules::REFERENCE, sprites)
            .unwrap(),
        ..NmiBatch::default()
    }
}

fn look(tile: u16, palette: u8, priority: u8) -> SpriteAttributes {
    SpriteAttributes {
        tile,
        palette,
        priority,
        flip: Flip::None,
    }
}

fn piece(x: i16, y: i16, size: SpriteSize) -> sprite::SpritePiece {
    let [row, _] = y.to_le_bytes();
    SpritemapEntry {
        x,
        y: row,
        size,
        attributes: look(0x21, 1, 3),
    }
    .wrapping_piece()
    .unwrap()
}

fn drawn(pieces: Vec<sprite::SpritePiece>, from: u16, mode: Placing) -> NmiBatch {
    let mut batch = NmiBatch::default();
    batch
        .reserve_sprites(SlotsUsed::restore(batch.sprites.rules(), from).unwrap())
        .unwrap();
    let figure = SpriteFigure::new(pieces, Vec::new()).unwrap();
    let request =
        SpriteDrawRequest::unclipped(SpriteLayer::SceneObjects, figure, Pair { x: 0, y: 0 }, mode);
    batch
        .append_sprite_request(&BASE_COLOURS, &request)
        .unwrap();
    batch
}

#[test]
fn a_spritemap_places_its_pieces_by_their_offsets() {
    let map = Spritemap {
        entries: Vec::from([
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
        ]),
    };
    let request = SpriteDrawRequest::unclipped(
        SpriteLayer::SceneObjects,
        map.wrapping_figure().unwrap(),
        Pair { x: 3, y: 0x80 },
        Placing::Wrapping,
    );
    let mut batch = NmiBatch::default();
    batch
        .append_sprite_request(&BASE_COLOURS, &request)
        .unwrap();
    let [first, second, ..] = batch.oam.low;
    assert_eq!((first.x, first.y), (252, 0x78));
    assert_eq!((second.x, second.y), (13, 0x85));
    assert_eq!(batch.oam.high.first(), Some(&3));
}

#[test]
fn mapped_pieces_write_from_the_count_with_their_high_bits() {
    let large = SpriteSize::Large;
    let small = SpriteSize::Small;
    let drawn = drawn(
        Vec::from([piece(-4, 0x78, large), piece(13, 0x185, small)]),
        3,
        Placing::Wrapping,
    );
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
    assert_eq!(drawn.sprites.used().count(), 5);
}

#[test]
fn a_far_piece_wraps_its_x_at_512() {
    let small = SpriteSize::Small;
    let drawn = drawn(
        Vec::from([piece(512 + 20, 256 + 7, small)]),
        0,
        Placing::Wrapping,
    );
    assert_eq!((drawn.oam.low[0].x, drawn.oam.low[0].y), (20, 7));
    assert_eq!(drawn.oam.high[0], 0);
}

#[test]
fn a_lone_sprite_keeps_the_low_table_only() {
    let lone = drawn(
        Vec::from([piece(0x105, 9, SpriteSize::Small)]),
        0,
        Placing::Lone,
    );
    assert_eq!((lone.oam.low[0].x, lone.oam.low[0].y), (5, 9));
    assert_eq!(lone.oam.high[0], 0);
}

#[test]
fn clipping_a_puff_leaves_the_sprite_slot_available() {
    let mut written = batch(3);
    written.write_puff_x(29).unwrap();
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
    assert_eq!(written.sprites.used().count(), 3);

    written.finalise_oam().unwrap();
    assert_eq!((written.oam.low[3].x, written.oam.low[3].y), (29, HIDDEN_Y));
}

#[test]
fn an_empty_frame_hides_every_entry_and_clears_the_high_table() {
    let mut empty = batch(9);
    empty.clear_high_oam();
    empty.restart_sprites();
    empty.finalise_oam().unwrap();
    assert_eq!(shown_after(&empty.oam, 0), None);
    assert_eq!(empty.oam.high, [0; _]);
}

fn shown_after(oam: &Oam, start: usize) -> Option<&OamEntry> {
    oam.low.iter().skip(start).find(|entry| entry.y != HIDDEN_Y)
}

fn one_piece(look: SpriteLook, offset: PieceOffset) -> render::sprite::SpriteFigure {
    use render::sprite::{SpriteFigure, SpritePiece};
    let piece = SpritePiece { offset, look };
    SpriteFigure::new(Vec::from([piece]), Vec::new()).unwrap()
}

fn down_attributes() -> [u8; 2] {
    SpriteAttributes {
        flip: Flip::Down,
        ..look(0x121, 5, 2)
    }
    .word()
    .to_le_bytes()
}

fn small_copies(piece: sprite::SpritePiece, picture: SpritePicture) -> SpriteFigure {
    let piece_look = piece.look;
    SpriteFigure::new(
        std::iter::repeat_n(
            sprite::SpritePiece {
                look: SpriteLook {
                    size: sprite::SpriteSize::Small,
                    picture,
                    ..piece_look
                },
                ..piece
            },
            usize::from(Rules::REFERENCE.slots.slots()),
        )
        .collect(),
        Vec::new(),
    )
    .unwrap()
}

fn capped_down_figure() -> SpriteFigure {
    one_piece(
        SpriteLook {
            size: sprite::SpriteSize::Large,
            picture: SpritePicture::new(0x121).unwrap(),
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::new(2).unwrap(),
            flip: types::Flip::Down,
        },
        PieceOffset::new(4, -2).unwrap(),
    )
}

fn capped_request(figure: SpriteFigure) -> SpriteDrawRequest {
    SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<0>(),
        figure,
        place: Pair { x: 296, y: 12 },
        colours: SpriteColours::Owner(ColourOwner::Common),
        art_base: SpriteArtBase::ZERO,
        placing: render::budget::Placing::Capped,
        clip: SpriteClip::Parks,
        window: None,
    }
}

fn check_capped_write(batch: &NmiBatch) {
    let [tile, attributes] = down_attributes();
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
    assert_eq!(shown_after(&batch.oam, 1), None);
    assert_eq!(batch.sprites.used().count(), 1);
}

fn check_wrapped_write(batch: &NmiBatch) {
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
    assert_eq!(shown_after(&batch.oam, 1), None);
}

#[test]
fn a_sprite_frame_writes_its_pieces_and_hides_the_rest() {
    let figure = capped_down_figure();
    let request = capped_request(figure.clone());
    let sprites = frame(
        Rules::REFERENCE,
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        core::slice::from_ref(&request),
    )
    .unwrap();
    let mut batch = batch(3);
    batch.write_frame(&sprites).unwrap();
    check_capped_write(&batch);

    let first_piece = figure.pieces().first().copied().expect("one piece");
    let wrapping = small_copies(first_piece, SpritePicture::new(0x20).unwrap());
    let after = SpriteDrawRequest {
        figure: wrapping,
        placing: render::budget::Placing::Wrapping,
        place: Pair { x: 20, y: 24 },
        ..request
    };
    let wrapped = frame(
        Rules::REFERENCE,
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &[request, after],
    )
    .unwrap();
    batch.write_frame(&wrapped).unwrap();
    check_wrapped_write(&batch);
}

fn lone_large_piece() -> sprite::SpritePiece {
    sprite::SpritePiece {
        offset: PieceOffset::new(0, 0).unwrap(),
        look: SpriteLook {
            size: sprite::SpriteSize::Large,
            picture: SpritePicture::new(0x121).unwrap(),
            colour_row: SpriteSet::new(5).unwrap(),
            priority: SpritePriority::new(2).unwrap(),
            flip: Flip::Down,
        },
    }
}

fn lone_request(figure: SpriteFigure) -> SpriteDrawRequest {
    SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<1>(),
        figure,
        place: Pair { x: -1, y: 12 },
        colours: SpriteColours::Own,
        art_base: SpriteArtBase::ZERO,
        placing: render::budget::Placing::Lone,
        clip: SpriteClip::Wraps,
        window: None,
    }
}

#[test]
fn lone_placed_writes_preserve_the_low_entry_without_size_or_column_settings() {
    let large = lone_large_piece();
    let lone_figure = SpriteFigure::new(Vec::from([large]), Vec::new()).unwrap();
    let lone = lone_request(lone_figure);
    let order = &SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let lone_frame = frame(
        Rules::REFERENCE,
        &BASE_COLOURS,
        order,
        core::slice::from_ref(&lone),
    )
    .unwrap();
    let mut normal = batch(0);
    normal.write_frame(&lone_frame).unwrap();
    let [tile, attributes] = down_attributes();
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

    check_beyond_table(order, lone, large);
}

fn check_beyond_table(
    order: &SpriteFrameOrder,
    lone: SpriteDrawRequest,
    large: sprite::SpritePiece,
) {
    let [tile, attributes] = down_attributes();
    let filler = small_copies(large, large.look.picture);
    let first = SpriteDrawRequest {
        rank: SpriteRank::of::<0>(),
        figure: filler,
        place: Pair { x: 10, y: 9 },
        placing: render::budget::Placing::Capped,
        ..lone
    };
    let mut full = batch(0);
    full.write_frame(&frame(Rules::REFERENCE, &BASE_COLOURS, order, &[first, lone]).unwrap())
        .unwrap();
    assert_eq!(
        full.oam.high.first_chunk::<4>(),
        Some(&[255, 12, tile, attributes])
    );
    assert_eq!(full.oam.low[0].x, 10);
    assert_eq!(full.oam.low[0].y, 9);
}

fn check_stray_refusal(seeded: &mut NmiBatch, requests: &[SpriteDrawRequest]) {
    use crate::exact::encode::sprites::Unencodable;
    use crate::production::sprite_budget::Refusal;

    let order = &SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let before = seeded.oam;
    let refused = contribution(
        SpriteFrameInputs {
            rules: Rules::REFERENCE,
            sets: &BASE_COLOURS,
        },
        order,
        seeded.sprites.used(),
        requests,
    )
    .unwrap();
    assert_eq!(
        seeded.write_sprite_group(&refused, 0..4),
        Err(Refusal::Unencodable(Unencodable::StrayWrite))
    );
    assert_eq!(seeded.oam, before);
    assert_eq!(seeded.sprites.used().count(), 127);
}

fn check_end_append(seeded: &mut NmiBatch, ordinary: SpriteDrawRequest) {
    let order = &SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let before = seeded.oam;
    let accepted = contribution(
        SpriteFrameInputs {
            rules: Rules::REFERENCE,
            sets: &BASE_COLOURS,
        },
        order,
        seeded.sprites.used(),
        &[ordinary],
    )
    .unwrap();
    seeded.append_sprite_writes(&accepted).unwrap();
    assert_eq!(seeded.sprites.used().count(), 128);
    assert_eq!(seeded.oam.high, before.high);
    assert_eq!(seeded.oam.low.get(..127), before.low.get(..127));
    assert_eq!(
        seeded.oam.low[127],
        OamEntry {
            x: 31,
            y: 19,
            tile: 13,
            attributes: 0,
        }
    );
}

fn carried_figure(first_piece: sprite::SpritePiece) -> SpriteFigure {
    let first_look = first_piece.look;
    SpriteFigure::new(
        Vec::from([
            sprite::SpritePiece {
                offset: PieceOffset::new(7, 4).unwrap(),
                look: SpriteLook {
                    size: sprite::SpriteSize::Small,
                    picture: SpritePicture::new(5).unwrap(),
                    ..first_look
                },
            },
            sprite::SpritePiece {
                offset: PieceOffset::new(6, 7).unwrap(),
                ..first_piece
            },
        ]),
        Vec::new(),
    )
    .unwrap()
}

fn check_wrapped_carry(seeded: &mut NmiBatch, wrapping: SpriteDrawRequest) -> OamEntry {
    let order = &SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    let before_high = seeded.oam.high;
    let wrapped = contribution(
        SpriteFrameInputs {
            rules: Rules::REFERENCE,
            sets: &BASE_COLOURS,
        },
        order,
        seeded.sprites.used(),
        &[wrapping],
    )
    .unwrap();
    let previous_hidden = seeded.oam.low[2];
    seeded.append_sprite_writes(&wrapped).unwrap();
    assert_eq!(seeded.sprites.used().count(), 2);
    assert_eq!(seeded.oam.high.first_chunk::<4>(), Some(&[15, 4, 5, 0]));
    assert_eq!(seeded.oam.high.get(4..), before_high.get(4..));
    assert_eq!(seeded.oam.low[1].y, 7);
    assert_eq!(seeded.oam.low[2], previous_hidden);
    previous_hidden
}

fn check_carried_finalise(seeded: &mut NmiBatch, previous_hidden: OamEntry) {
    let settings = seeded.oam.high;
    seeded.finalise_oam().unwrap();
    assert_eq!(seeded.sprites.used(), SlotsUsed::NONE);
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
fn owner_writes_are_atomic_and_keep_the_carried_table() {
    let figure = one_piece(
        SpriteLook {
            size: sprite::SpriteSize::Large,
            picture: SpritePicture::new(13).unwrap(),
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
        PieceOffset::new(0, 0).unwrap(),
    );
    let ordinary = SpriteDrawRequest::unclipped(
        SpriteLayer::SceneObjects,
        figure.clone(),
        Pair { x: 31, y: 19 },
        render::budget::Placing::Lone,
    );
    let beyond = SpriteDrawRequest {
        place: Pair { x: 260, y: 20 },
        placing: render::budget::Placing::Wrapping,
        ..ordinary.clone()
    };
    let mut seeded = batch(127);
    check_stray_refusal(&mut seeded, &[ordinary.clone(), beyond]);
    check_end_append(&mut seeded, ordinary.clone());

    let carried = carried_figure(figure.pieces().first().copied().expect("one piece"));
    let wrapping = SpriteDrawRequest {
        figure: carried,
        place: Pair { x: 0, y: 0 },
        placing: render::budget::Placing::Wrapping,
        ..ordinary
    };
    let previous_hidden = check_wrapped_carry(&mut seeded, wrapping);
    check_carried_finalise(&mut seeded, previous_hidden);
}

#[test]
fn an_invalid_sprite_cursor_refuses_even_an_empty_group() {
    use crate::production::sprite_budget::Refusal;
    use render::budget::Rules;
    use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};

    let mut batch = batch(Rules::REFERENCE.slots.reach().strict_add(1));
    let before = batch.clone();
    let figure = SpriteFigure::new(Vec::new(), Vec::new()).unwrap();
    let request = SpriteDrawRequest::unclipped(
        SpriteLayer::Samus,
        figure,
        Pair { x: 0, y: 0 },
        render::budget::Placing::Wrapping,
    );
    assert_eq!(
        batch.append_sprite_request(&BASE_COLOURS, &request),
        Err(Refusal::InvalidCursor)
    );
    assert_eq!(batch, before);
    assert_eq!(
        batch.append_requests(&BASE_COLOURS, &[]),
        Err(Refusal::InvalidCursor)
    );
    assert_eq!(batch, before);
}

#[test]
fn late_exhaust_refusal_keeps_the_batch_intact() {
    use crate::production::sprite_budget::Refusal;
    use render::budget::Rules;
    use render::sprite::SpriteLayer;

    let mut batch = NmiBatch {
        sprites: render::budget::Cursor::restore(
            render::budget::Rules::REFERENCE,
            Rules::REFERENCE.slots.reach().strict_sub(1),
        )
        .unwrap(),
        ..NmiBatch::default()
    };
    let before = batch.clone();
    let visit = [Pair { x: 7, y: 5 }, Pair { x: 9, y: 11 }].map(|at| {
        crate::exact::sprites::requests::lone(
            SpriteLayer::SamusShots,
            at,
            SpriteAttributes::default(),
        )
        .unwrap()
    });

    assert_eq!(
        batch.append_requests(&BASE_COLOURS, &visit),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(batch, before);
}

#[test]
fn a_group_from_a_larger_table_refuses_before_preclear() {
    use crate::production::sprite_budget::Refusal;
    use render::budget::{Rules, TableSize};
    use render::sprite::{SpriteFrameOrder, SpriteLayer, contribution};

    let group = contribution(
        SpriteFrameInputs {
            rules: Rules {
                slots: TableSize::new(256).unwrap(),
            },
            sets: &BASE_COLOURS,
        },
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        SlotsUsed::restore(
            Rules {
                slots: TableSize::new(256).unwrap(),
            },
            137,
        )
        .unwrap(),
        &[],
    )
    .unwrap();
    let mut prepared = batch(17);
    let before = prepared.clone();
    assert_eq!(
        prepared.write_sprite_group(&group, 0..4),
        Err(Refusal::InvalidCursor)
    );
    assert_eq!(prepared, before);
}

#[test]
fn cleanup_outside_the_physical_table_refuses_before_preclear() {
    use super::Unencodable;
    use crate::production::sprite_budget::Refusal;
    use render::budget::{Rules, TableSize};
    use render::sprite::{SpriteFrameOrder, SpriteLayer, frame};

    let rules = Rules {
        slots: TableSize::new(256).unwrap(),
    };
    let empty = frame(
        rules,
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &[],
    )
    .unwrap();
    let mut prepared = batch(17);
    let before = prepared.oam;
    assert_eq!(
        prepared.write_frame(&empty),
        Err(Refusal::Unencodable(Unencodable::OutsideTheTable))
    );
    assert_eq!(prepared.oam, before);
    assert_eq!(prepared.sprites.used().count(), 17);
}

#[test]
fn samus_keeps_the_completed_group_when_the_next_draw_exhausts_the_reach() {
    use crate::production::sprite_budget::Refusal;
    use player::appearance::{BodyDraw, ScreenPiece};

    let draw = |placing| BodyDraw {
        placing,
        pieces: Vec::from([ScreenPiece {
            position: Pair { x: 300, y: 26 },
            style: SpriteLook {
                picture: SpritePicture::new(11).unwrap(),
                colour_row: SpriteSet::FIRST,
                size: sprite::SpriteSize::Large,
                priority: SpritePriority::BEHIND_ALL,
                flip: types::Flip::None,
            },
        }]),
    };
    let mut state = batch(135);
    let mut expected = state.oam;
    expected
        .high
        .get_mut(28..32)
        .expect("a fifth group of high entries")
        .copy_from_slice(&[44, 26, 11, 0]);
    assert_eq!(
        state.append_body(&[
            draw(render::budget::Placing::Lone),
            draw(render::budget::Placing::Wrapping)
        ]),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(state.sprites.used().count(), 136);
    assert_eq!(state.oam, expected);
}

#[test]
fn an_unassigned_sprite_owner_keeps_the_batch_intact() {
    use crate::production::sprite_budget::Refusal;

    let accepted = capped_request(capped_down_figure());
    let owner = ColourOwner::Actor(ActorOwner(u16::MAX));
    let refused = SpriteDrawRequest {
        colours: SpriteColours::Owner(owner),
        ..accepted.clone()
    };
    let mut prepared = batch(17);
    let before = prepared.clone();
    let refusal = Err(Refusal::NoOwnerSet(NoOwnerSet(owner)));
    assert_eq!(
        prepared.append_sprite_request(&BASE_COLOURS, &refused),
        refusal
    );
    assert_eq!(prepared, before);
    assert_eq!(
        prepared.append_requests(&BASE_COLOURS, &[accepted, refused]),
        refusal
    );
    assert_eq!(prepared, before);
}

fn append_all(batch: &mut NmiBatch, requests: &[SpriteDrawRequest]) {
    for part in requests {
        batch.append_sprite_request(&BASE_COLOURS, part).unwrap();
    }
}

#[test]
fn whole_and_incremental_pictures_agree_on_a_short_table() {
    use render::budget::{Placing, TableSize};
    let rules = Rules {
        slots: TableSize::new(16).unwrap(),
    };
    let template = capped_request(capped_down_figure());
    let order = SpriteFrameOrder::only(template.layer);
    for placing in [Placing::Wrapping, Placing::Capped] {
        for count in [15, 16, 17] {
            let request = SpriteDrawRequest {
                placing,
                ..template.clone()
            };
            let requests = Vec::from_iter(core::iter::repeat_n(request, count));
            let entire = frame(rules, &BASE_COLOURS, &order, &requests).unwrap();
            let mut whole = batch(0);
            whole.begin_sprite_table(rules);
            let mut incremental = whole.clone();
            whole.prepare_frame(&entire).unwrap();
            incremental.clear_high_oam();
            append_all(&mut incremental, &requests);
            assert_eq!(incremental.sprites.used(), entire.next());
            incremental.finalise_oam().unwrap();
            incremental.reserve_sprites(entire.next()).unwrap();
            assert_eq!(incremental, whole);
            assert_eq!(shown_after(&whole.oam, 16), None);
        }
    }
}

fn small_batch() -> NmiBatch {
    let mut target = batch(0);
    target.begin_sprite_table(Rules {
        slots: render::budget::TableSize::new(16).unwrap(),
    });
    target
}

#[test]
fn a_relabelled_cleanup_cannot_hide_entries_beyond_the_selected_table() {
    let mut target = small_batch();
    let before = target.clone();
    let planned = frame(
        Rules::REFERENCE,
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &[],
    )
    .unwrap();
    let mut relabelled = frame(
        target.sprites.rules(),
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &[],
    )
    .unwrap();
    relabelled.hidden.clone_from(&planned.hidden);
    assert_eq!(
        target.write_frame(&relabelled),
        Err(super::Refusal::Unencodable(
            super::Unencodable::OutsideTheTable
        ))
    );
    assert_eq!(target, before);
}

fn foreign_piece(used: u16) -> sprite::SpriteContribution {
    let figure = SpriteFigure::new(Vec::from([lone_large_piece()]), Vec::new()).unwrap();
    let planned = contribution(
        SpriteFrameInputs {
            rules: Rules::REFERENCE,
            sets: &BASE_COLOURS,
        },
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        SlotsUsed::restore(Rules::REFERENCE, used).unwrap(),
        &[lone_request(figure)],
    )
    .unwrap();
    let mut local = contribution(
        SpriteFrameInputs {
            rules: small_batch().sprites.rules(),
            sets: &BASE_COLOURS,
        },
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        SlotsUsed::NONE,
        &[],
    )
    .unwrap();
    local.writes.extend(planned.writes);
    local
}

#[test]
fn a_relabelled_frame_cannot_write_the_first_excluded_slot() {
    let mut target = small_batch();
    let before = target.clone();
    let part = foreign_piece(16);
    let mut relabelled = frame(
        target.sprites.rules(),
        &BASE_COLOURS,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &[],
    )
    .unwrap();
    relabelled.writes.extend(part.writes);
    assert_eq!(
        target.write_frame(&relabelled),
        Err(super::Refusal::Unencodable(
            super::Unencodable::OutsideTheTable
        ))
    );
    assert_eq!(target, before);
}

#[test]
fn a_relabelled_group_cannot_overwrite_the_second_size_setting() {
    let mut target = small_batch();
    let before = target.clone();
    let group = foreign_piece(129);
    assert_eq!(
        target.write_sprite_group(&group, 0..4),
        Err(super::Refusal::Unencodable(
            super::Unencodable::OutsideTheTable
        ))
    );
    assert_eq!(target, before);
}

#[test]
fn typed_groups_follow_their_planned_writes_and_keep_upper_attributes() {
    let large = lone_large_piece();
    let lone = lone_request(SpriteFigure::new(Vec::from([large]), Vec::new()).unwrap());
    let fill = SpriteDrawRequest {
        rank: SpriteRank::of::<0>(),
        placing: Placing::Capped,
        figure: small_copies(large, large.look.picture),
        ..lone
    };
    let other = SpriteDrawRequest {
        rank: SpriteRank::of::<2>(),
        place: Pair { x: 49, y: 112 },
        figure: SpriteFigure::new(Vec::from([piece(3, 2, SpriteSize::Small)]), Vec::new()).unwrap(),
        ..lone
    };
    let order = SpriteFrameOrder::only(lone.layer);
    let plan = frame(
        Rules::REFERENCE,
        &BASE_COLOURS,
        &order,
        &[fill, lone, other],
    )
    .unwrap();
    let mut expected = batch(0);
    let mut typed = super::table::admit(plan.rules(), &expected.oam).unwrap();
    expected.prepare_frame(&plan).unwrap();
    super::table::apply(&mut typed, &plan, None).unwrap();
    let actual = super::table::encode(&typed, &Oam::default());
    assert_eq!(actual, expected.oam);
    assert_eq!(plan.next().count(), 130);
    assert_ne!(actual.high.get(..4), actual.high.get(4..8));
}

#[test]
fn a_contribution_refuses_a_changed_cursor_before_staging() {
    let mut output = batch(4);
    let mut cursor = batch(3).sprites;
    let request = capped_request(capped_down_figure());
    let plan = output
        .plan_sprite_layer(&BASE_COLOURS, request.layer, &[request])
        .unwrap();
    let mut table = super::table::admit(plan.rules(), &output.oam).unwrap();
    let original = table.clone();
    let result = super::table::stage(&mut output, (&mut table, &mut cursor), &plan, 4..5);
    assert_eq!(result, Err(super::Refusal::InvalidCursor));
    assert_eq!(table, original);
    assert_eq!(output, batch(4));
}
