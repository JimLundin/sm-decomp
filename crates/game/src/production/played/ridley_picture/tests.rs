use super::Figures;
use crate::intent::SpriteDraw;
use crate::production::played::station::Enemies;
use crate::production::played::tests::{content, state};
use boss_ceres_ridley::{BabyLook, HisPicture, RoomAsDrawn};
use core::num::Wrapping;
use data::assets::ridley_picture::{Art, BodyLooks};
use data::spritemap::{ExtendedMap, ExtendedPiece, SpriteAttributes, Spritemap, SpritemapEntry};
use types::Pair;

fn piece(tile: u16, palette: u8) -> SpritemapEntry {
    SpritemapEntry {
        attributes: SpriteAttributes {
            tile,
            palette,
            ..SpriteAttributes::default()
        },
        ..SpritemapEntry::default()
    }
}

fn map(tile: u16, palette: u8) -> Spritemap {
    Spritemap {
        entries: vec![piece(tile, palette)],
    }
}

fn art(door_palette: u8) -> Art {
    let body = BodyLooks {
        rest: vec![ExtendedMap {
            offset: Pair { x: 0, y: 0 },
            pieces: vec![ExtendedPiece {
                sprite: piece(2, 0),
                x_word: 0,
            }],
        }],
        open: Vec::new(),
        wide: Vec::new(),
        takeoff1: Vec::new(),
        takeoff2: Vec::new(),
    };
    Art {
        baby: [map(1, 3), Spritemap::default(), Spritemap::default()],
        wings: core::array::from_fn(|_| core::array::from_fn(|_| Spritemap::default())),
        links: core::array::from_fn(|_| Spritemap::default()),
        tip: core::array::from_fn(|_| Spritemap::default()),
        left: body.clone(),
        right: body,
        front: Vec::new(),
        attached_door: map(3, door_palette),
    }
}

#[test]
fn the_content_keeps_the_babys_palette_and_refuses_one_the_writer_would_or_in() {
    let figures = Figures::new(&art(0)).unwrap();
    let first = &figures.babies[BabyLook::First];
    assert_eq!(first.first().map(|piece| piece.palette.number()), Some(3));
    assert!(Figures::new(&art(2)).is_err());
}

#[test]
fn without_ridley_only_her_picture_is_written() {
    let mut room = state(Vec::new());
    let mut lone = SpriteDraw::default();
    lone.lone(Pair { x: 0, y: 0 }, SpriteAttributes::default());
    let samus = crate::production::played::samus_picture::BodyDraws(vec![(
        types::sprite_budget::Placing::Lone,
        lone,
    )]);
    let mut enemies = Enemies::none(room.quake.0);
    let spans = room
        .write_ordinary_sprites(
            Some(&samus),
            &mut enemies,
            room.camera.0.position(),
            &content(),
        )
        .unwrap();
    assert_eq!(spans.samus, Some(0..1));
    assert_eq!(spans.door, None);
    // The model draws nothing for a picture with no parts, look or baby.
    let figures = Figures::new(&art(0)).unwrap();
    let room = RoomAsDrawn {
        view: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        door: None,
        shaking: 0,
    };
    let picture = HisPicture {
        parts: None,
        order: boss_ceres_ridley::FightPictureStage::Fighting.order(false),
        body: None,
        baby: Some(boss_ceres_ridley::Drawn {
            look: BabyLook::First,
            position: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
        }),
    };
    let draws = figures.with_art(|art| picture.late_draws(art, room));
    assert_eq!(draws.len(), 1);
}
