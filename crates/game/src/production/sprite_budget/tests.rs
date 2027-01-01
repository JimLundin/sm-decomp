use data::spritemap::{SpriteAttributes, SpritemapEntry};
use render::budget::{Placing, SlotsUsed};
use types::Pair;

use super::Refusal;
use crate::exact::sprites::{HIDDEN_Y, Unencodable};
use crate::state::video::{NmiBatch, OamEntry};
use data::assets::actors::BASE_COLOURS;
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer, SpritePiece};

fn piece(x: i16, tile: u16) -> SpritePiece {
    SpritemapEntry {
        x,
        y: 9,
        attributes: SpriteAttributes {
            tile,
            ..SpriteAttributes::default()
        },
        ..Default::default()
    }
    .wrapping_piece()
    .unwrap()
}

fn request(pieces: Vec<SpritePiece>, placing: Placing) -> SpriteDrawRequest {
    SpriteDrawRequest::unclipped(
        SpriteLayer::SceneObjects,
        SpriteFigure::new(pieces, Vec::new()).unwrap(),
        Pair { x: 0, y: 0 },
        placing,
    )
}

fn from(used: u16) -> NmiBatch {
    NmiBatch {
        sprites: render::budget::Cursor::restore(render::budget::Rules::REFERENCE, used).unwrap(),
        ..NmiBatch::default()
    }
}

fn pieces(count: u16, placing: Placing) -> SpriteDrawRequest {
    request((0..count).map(|tile| piece(5, tile)).collect(), placing)
}

#[test]
fn a_picture_reaches_the_table_end_from_its_last_slot_on() {
    fn is_at_end(count: u16) -> bool {
        from(100).is_overflowing(render::budget::Pieces(count))
    }
    assert_eq!(
        (27..30).position(is_at_end),
        Some(1),
        "28 pieces reach the end"
    );
    assert_eq!((28..30).find(|&count| !is_at_end(count)), None);
    assert_eq!(
        (0..1).find(|&count| from(128).is_overflowing(render::budget::Pieces(count))),
        Some(0)
    );
}

#[test]
fn a_capped_picture_loses_the_pieces_past_a_full_table() {
    let mut batch = from(126);
    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(3, Placing::Capped))
        .unwrap();
    assert_eq!(batch.oam.low[127].tile, 1);
    assert_eq!(batch.oam.low.first(), Some(&OamEntry::default()));
    assert_eq!(batch.sprites.used().count(), 128);
}

#[test]
fn a_wrapping_picture_runs_on_from_the_first_slot() {
    let mut batch = from(127);
    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(2, Placing::Wrapping))
        .unwrap();
    assert_eq!([batch.oam.low[127].tile, batch.oam.low[0].tile], [0, 1]);
    assert_eq!(batch.sprites.used().count(), 1);
}

#[test]
fn a_lone_piece_past_a_full_table_lands_in_the_size_settings() {
    let mut batch = from(129);
    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(1, Placing::Lone))
        .unwrap();
    assert_eq!(batch.oam.high.get(4..8), Some([5, 9, 0, 0].as_slice()));
    assert_eq!(batch.sprites.used().count(), 130);
}

#[test]
fn a_wrapping_picture_on_a_full_table_with_high_bits_is_refused_whole() {
    let mut batch = from(128);
    let far = request(Vec::from([piece(0x105, 0), piece(5, 1)]), Placing::Wrapping);
    let held = batch.clone();
    assert_eq!(
        batch.append_sprite_request(&BASE_COLOURS, &far),
        Err(Refusal::Unencodable(Unencodable::StrayWrite))
    );
    assert_eq!(batch, held);

    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(2, Placing::Wrapping))
        .unwrap();
    assert_eq!(batch.oam.high.first_chunk(), Some(&[5, 9, 0, 0]));
    assert_eq!(batch.oam.low[1].tile, 1);
    assert_eq!(batch.sprites.used().count(), 2);
}

#[test]
fn a_draw_at_the_reach_is_refused() {
    let mut batch = from(136);
    assert_eq!(
        batch.append_sprite_request(&BASE_COLOURS, &pieces(1, Placing::Lone)),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(batch.sprites.used().count(), 136);
}

#[test]
fn the_finish_hides_the_slots_no_draw_reached() {
    let mut batch = from(3);
    batch.finalise_oam().unwrap();
    let (reached, unused) = batch
        .oam
        .low
        .split_at_checked(3)
        .expect("OAM reaches the used-slot boundary");
    for (slot, entry) in reached.iter().enumerate() {
        assert_eq!(entry.y, 0, "retained Y at slot {slot}");
    }
    for (offset, entry) in unused.iter().enumerate() {
        let slot = offset.strict_add(3);
        assert_eq!(entry.y, HIDDEN_Y, "hidden Y at slot {slot}");
    }
    assert_eq!(batch.sprites.used().count(), 0);

    let mut full = from(128);
    full.finalise_oam().unwrap();
    for (slot, entry) in full.oam.low.iter().enumerate() {
        assert_eq!(entry.y, 0, "full OAM Y at slot {slot}");
    }
}

#[test]
fn a_leftover_write_past_a_full_table_is_refused() {
    let mut batch = from(128);
    assert_eq!(batch.write_puff_x(7), Err(Refusal::PastTheEnd));
    let mut next_batch = from(4);
    next_batch.write_puff_x(7).unwrap();
    assert_eq!(
        (next_batch.oam.low[4].x, next_batch.sprites.used().count()),
        (7, 4)
    );
}

fn short(used: u16) -> NmiBatch {
    let mut batch = NmiBatch::default();
    batch.begin_sprite_table(render::budget::Rules {
        slots: render::budget::TableSize::new(16).unwrap(),
    });
    batch
        .reserve_sprites(SlotsUsed::restore(batch.sprites.rules(), used).unwrap())
        .unwrap();
    batch
}

#[test]
fn a_short_table_keeps_its_last_slot_and_one_setting_until_finish() {
    let mut batch = short(15);
    assert_eq!(
        (0..=1).find(|&n| batch.is_overflowing(render::budget::Pieces(n))),
        Some(1)
    );
    batch.write_puff_x(41).unwrap();
    assert_eq!(batch.sprites.used().count(), 15);
    assert_eq!(batch.oam.low.get(15).unwrap().x, 41);
    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(2, Placing::Capped))
        .unwrap();
    assert_eq!(batch.sprites.used().count(), 16);
    assert_eq!(batch.write_puff_x(3), Err(Refusal::PastTheEnd));
    let single = pieces(1, Placing::Lone);
    batch.append_sprite_request(&BASE_COLOURS, &single).unwrap();
    assert_eq!(batch.oam.high.get(..4), Some([5, 9, 0, 0].as_slice()));
    assert_eq!(batch.sprites.used().count(), 17);
    let before = batch.clone();
    assert_eq!(
        batch.append_sprite_request(&BASE_COLOURS, &single),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(batch, before);
    batch.finalise_oam().unwrap();
    assert_eq!(batch.sprites, short(0).sprites);
    assert_eq!(batch.oam.low.get(15).unwrap().y, 9);
    assert_eq!(
        batch
            .oam
            .low
            .iter()
            .skip(16)
            .find(|entry| entry.y != HIDDEN_Y),
        None
    );
}

#[test]
fn a_short_wrapping_draw_restarts_at_zero_and_hides_the_old_tail() {
    let mut batch = short(15);
    batch
        .append_sprite_request(&BASE_COLOURS, &pieces(2, Placing::Wrapping))
        .unwrap();
    assert_eq!(batch.sprites, short(1).sprites);
    assert_eq!(batch.oam.low.first().unwrap().tile, 1);
    batch.finalise_oam().unwrap();
    assert_eq!(batch.oam.low.first().unwrap().y, 9);
    assert_eq!(
        batch
            .oam
            .low
            .iter()
            .skip(1)
            .find(|entry| entry.y != HIDDEN_Y),
        None
    );
}
