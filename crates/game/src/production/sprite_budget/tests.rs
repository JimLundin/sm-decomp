use data::spritemap::{SpriteAttributes, SpriteSize};
use render::budget::{Placing, SlotsUsed};
use types::Pair;

use super::Refusal;
use crate::exact::oam::{HIDDEN_Y, Unencodable};
use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::{NmiBatch, OamEntry};

fn piece(x: i32, tile: u16, placing: intent::Placing) -> SpritePiece {
    SpritePiece {
        at: Pair { x, y: 9 },
        look: SpriteAttributes {
            tile,
            ..SpriteAttributes::default()
        },
        placing,
    }
}

const SMALL: intent::Placing = intent::Placing::Mapped(SpriteSize::Small);

fn from(used: u16) -> NmiBatch {
    NmiBatch {
        sprites: SlotsUsed(used),
        ..NmiBatch::default()
    }
}

fn pieces(count: u16, placing: intent::Placing) -> SpriteDraw {
    SpriteDraw {
        pieces: (0..count).map(|tile| piece(5, tile, placing)).collect(),
    }
}

#[test]
fn a_picture_reaches_the_table_end_from_its_last_slot_on() {
    let reaches = |count| from(100).reaches_the_table_end(&pieces(count, SMALL));
    assert!(!reaches(27));
    assert!(reaches(28));
    assert!(reaches(29));
    assert!(from(128).reaches_the_table_end(&pieces(0, SMALL)));
}

#[test]
fn a_capped_picture_loses_the_pieces_past_a_full_table() {
    let mut batch = from(126);
    batch
        .draw_sprites(Placing::Capped, &pieces(3, SMALL))
        .unwrap();
    assert_eq!(batch.oam.low[127].tile, 1);
    assert_eq!(batch.oam.low[0], OamEntry::default());
    assert_eq!(batch.sprites, SlotsUsed(128));
}

#[test]
fn a_wrapping_picture_runs_on_from_the_first_slot() {
    let mut batch = from(127);
    batch
        .draw_sprites(Placing::Wrapping, &pieces(2, SMALL))
        .unwrap();
    assert_eq!([batch.oam.low[127].tile, batch.oam.low[0].tile], [0, 1]);
    assert_eq!(batch.sprites, SlotsUsed(1));
}

#[test]
fn a_lone_piece_past_a_full_table_lands_in_the_size_settings() {
    let mut batch = from(129);
    batch
        .draw_sprites(Placing::Wrapping, &pieces(1, intent::Placing::Lone))
        .unwrap();
    assert_eq!(batch.oam.high[4..8], [5, 9, 0, 0]);
    assert_eq!(batch.sprites, SlotsUsed(130));
}

#[test]
fn a_wrapping_picture_on_a_full_table_with_high_bits_is_refused_whole() {
    let mut batch = from(128);
    let far = SpriteDraw {
        pieces: vec![piece(0x105, 0, SMALL), piece(5, 1, SMALL)],
    };
    let held = batch.clone();
    assert_eq!(
        batch.draw_sprites(Placing::Wrapping, &far),
        Err(Refusal::Unencodable(Unencodable::StrayWrite))
    );
    assert_eq!(batch, held);

    batch
        .draw_sprites(Placing::Wrapping, &pieces(2, SMALL))
        .unwrap();
    assert_eq!(batch.oam.high[0..4], [5, 9, 0, 0]);
    assert_eq!(batch.oam.low[1].tile, 1);
    assert_eq!(batch.sprites, SlotsUsed(2));
}

#[test]
fn a_draw_at_the_reach_is_refused() {
    let mut batch = from(136);
    assert_eq!(
        batch.draw_sprites(Placing::Wrapping, &pieces(1, intent::Placing::Lone)),
        Err(Refusal::PastTheReach)
    );
    assert_eq!(batch.sprites, SlotsUsed(136));
}

#[test]
fn the_finish_hides_the_slots_no_draw_reached() {
    let mut batch = from(3);
    batch.finalise_oam().unwrap();
    assert!(batch.oam.low[..3].iter().all(|entry| entry.y == 0));
    assert!(batch.oam.low[3..].iter().all(|entry| entry.y == HIDDEN_Y));
    assert_eq!(batch.sprites, SlotsUsed(0));

    let mut full = from(128);
    full.finalise_oam().unwrap();
    assert!(full.oam.low.iter().all(|entry| entry.y == 0));
}

#[test]
fn a_leftover_write_past_a_full_table_is_refused() {
    let mut batch = from(128);
    assert_eq!(
        batch.write_clipped_puff_x(7),
        Err(Refusal::LeftoverPastTheEnd)
    );
    let mut next_batch = from(4);
    next_batch.write_clipped_puff_x(7).unwrap();
    assert_eq!(
        (next_batch.oam.low[4].x, next_batch.sprites),
        (7, SlotsUsed(4))
    );
}
