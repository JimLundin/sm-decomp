use super::Figures;
use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::Enemies;
use crate::production::played::tests::{content, state};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn};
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
    let room = state(Vec::new());
    let samus =
        crate::production::played::samus_picture::BodyDraws(vec![player::appearance::BodyDraw {
            placing: render::budget::Placing::Lone,
            pieces: vec![player::appearance::BodyObject {
                position: Pair { x: 0, y: 0 },
                style: player::appearance::ObjectStyle {
                    tile: 0,
                    palette: 0,
                    size: player::appearance::ObjectSize::Small,
                    priority: 0,
                    flips: Pair { x: false, y: false },
                },
            }],
        }]);
    let mut enemies = Enemies::none(room.quake);
    let spans = room
        .write_ordinary_sprites(
            &mut RoomVideo::default(),
            (Some(&samus), room.camera.position()),
            (&mut enemies, &content(), super::super::PictureSinks::ENCODE),
        )
        .unwrap();
    assert_eq!(spans.samus, Some(0..1));
    assert_eq!(spans.door, None);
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
        order: actors::bosses::ridley::fight::picture::FightPictureStage::Fighting.order(),
        body: None,
        baby: Some(actors::bosses::ridley::Drawn {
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

#[test]
fn discarding_the_body_writer_still_spends_ridleys_retained_shake() {
    use actors::bosses::ridley::outcome::RidleyOutcome;
    use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
    use actors::bosses::ridley::roar::RidleyLook;
    use actors::bosses::ridley::{CeresRidley, RidleyRun};
    use actors::clock::ActorClock;

    let mut room = state(Vec::new());
    let mut content = content();
    content.ridley_picture = Some(art(0));
    let ridley = CeresRidley {
        clock: ActorClock { count: 1, shake: 2 },
        phase: RidleyPhase::InFlight(FlightPhase::Hovering),
        look: Some(RidleyLook::Rest),
        position: Pair {
            x: Wrapping(100),
            y: Wrapping(40),
        },
        ..CeresRidley::place(RidleyOutcome::Undefeated)
            .unwrap()
            .ridley
    };
    let mut enabled = Enemies::none(room.quake);
    crate::production::played::tests::set_station_head(
        &mut room.station.actors,
        actors::population::roster::HeadActor::Ridley(ridley),
    );
    enabled.actors = Some(room.station.actors.clone());
    enabled.ridley = Some(RidleyRun {
        ridley,
        cry: None,
        colours: None,
        eye_colours: None,
        body_colours: None,
        music: None,
        roar: None,
        hit: None,
        tail_places: None,
        swish: None,
        bound: None,
        shake: None,
        backdrop: None,
        getaway: None,
        parts: None,
        rib_reveal: None,
        hurt_refresh: None,
    });
    let mut disabled = Enemies::none(room.quake);
    disabled.ridley = enabled.ridley.clone();
    disabled.actors = enabled.actors.clone();
    let mut enabled_video = RoomVideo::default();
    let mut disabled_video = enabled_video.clone();
    let unchanged = disabled_video.video.batch.oam;

    for (enemies, video, sink) in [
        (
            &mut enabled,
            &mut enabled_video,
            super::super::RidleyBodySink::Encode,
        ),
        (
            &mut disabled,
            &mut disabled_video,
            super::super::RidleyBodySink::Discard,
        ),
    ] {
        room.write_ordinary_sprites(
            video,
            (None, room.camera.position()),
            (
                enemies,
                &content,
                super::super::PictureSinks {
                    ridley_body: sink,
                    ..super::super::PictureSinks::ENCODE
                },
            ),
        )
        .unwrap();
    }
    let clock = |enemies: &Enemies| enemies.actors.as_ref().unwrap().ridley().unwrap().clock;
    assert_eq!(clock(&enabled), ActorClock { count: 1, shake: 1 });
    assert_eq!(clock(&disabled), clock(&enabled));
    assert_ne!(enabled_video.video.batch.oam, unchanged);
    assert_eq!(disabled_video.video.batch.oam, unchanged);
    assert_eq!(usize::from(enabled_video.video.batch.sprites.0), 1);
    assert_eq!(usize::from(disabled_video.video.batch.sprites.0), 0);
    room.station.ran(&mut disabled);
    assert_eq!(room.station.actors.ridley().unwrap().clock.shake, 1);
}
