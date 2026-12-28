use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::Enemies;
use crate::production::played::tests::{content, state};
use actors::bosses::ridley::art::{BodyPart, RidleyArt, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn};
use core::num::Wrapping;
use data::spritemap::{SpriteAttributes, SpriteFigure, Spritemap, SpritemapEntry};
use types::Pair;

fn figure(tile: u16, palette: u8) -> SpriteFigure {
    Spritemap {
        entries: Vec::from([SpritemapEntry {
            attributes: SpriteAttributes {
                tile,
                palette,
                ..SpriteAttributes::default()
            },
            ..SpritemapEntry::default()
        }]),
    }
    .figure()
    .unwrap()
}

fn art() -> RidleyArt {
    use actors::bosses::ridley::roar::RidleyLook;
    let tips = [SpriteFigure::EMPTY; actors::bosses::ridley::art::TIP_LOOKS];
    let links = enum_map::EnumMap::from_fn(|_| SpriteFigure::EMPTY);
    let wings = WingFigures {
        left: core::array::from_fn(|_| SpriteFigure::EMPTY),
        right: core::array::from_fn(|_| SpriteFigure::EMPTY),
    };
    let door = figure(3, 0);
    let bodies = enum_map::EnumMap::default();
    let mut art = RidleyArt {
        tips,
        links,
        wings,
        babies: enum_map::EnumMap::from_fn(|look| match look {
            BabyLook::First => figure(1, 3),
            BabyLook::Second | BabyLook::Third => SpriteFigure::EMPTY,
        }),
        door,
        bodies,
        body_reactions: None,
    };
    art.bodies[RidleyLook::Rest].push(BodyPart {
        offset: Pair { x: 0, y: 0 },
        figure: figure(2, 0),
    });
    art
}

#[test]
fn without_ridley_only_her_picture_is_written() {
    let room = state(Vec::new());
    let samus = [player::appearance::BodyDraw {
        placing: render::budget::Placing::Lone,
        pieces: Vec::from([player::appearance::BodyObject {
            position: Pair { x: 0, y: 0 },
            style: player::appearance::ObjectStyle {
                tile: 0,
                palette: 0,
                size: player::appearance::ObjectSize::Small,
                priority: 0,
                flip: types::Flip::None,
            },
        }]),
    }];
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
}

#[test]
fn baby_draw_is_available_without_parts_or_body() {
    let art = art();
    let drawn_room = RoomAsDrawn {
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
    let draws = picture.late_draws(&art, drawn_room);
    assert_eq!(draws.requests().len(), 1);
}

#[test]
fn discarding_the_body_writer_still_spends_ridleys_retained_shake() {
    use actors::bosses::ridley::outcome::RidleyOutcome;
    use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
    use actors::bosses::ridley::roar::RidleyLook;
    use actors::bosses::ridley::{CeresRidley, RidleyRun};
    use actors::clock::ActorClock;

    let mut room = state(Vec::new());
    let content = crate::production::played::Content {
        ridley_picture: Some(art()),
        ..content()
    };
    let placed = CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let ridley = CeresRidley {
        clock: ActorClock { count: 1, shake: 2 },
        phase: RidleyPhase::InFlight(FlightPhase::Hovering),
        look: Some(RidleyLook::Rest),
        position: Pair {
            x: Wrapping(100),
            y: Wrapping(40),
        },
        ..placed
    };
    let mut enabled = Enemies::none(room.quake);
    crate::production::played::tests::set_station_head(
        &mut room.station.actors,
        &actors::population::roster::HeadActor::Ridley(ridley),
    );
    enabled.actors = Some(room.station.actors.clone());
    enabled.ridley = Some(RidleyRun {
        ridley,
        sounds: Vec::new(),
        baby_cry: None,
        colours: None,
        eye_colours: None,
        body_colours: None,
        music: None,
        hit: None,
        tail_places: None,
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
        let _ = room
            .write_ordinary_sprites(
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

#[test]
fn submission_reports_the_attached_role_independently_of_the_budget() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;
    use render::sprite::{SpriteDrawRequest, SpriteLayer};

    let auxiliary = figure(15, 0);
    let door = figure(23, 0);
    let origin = Pair { x: 0, y: 0 };
    let capped = SpriteDrawRequest::unclipped(
        SpriteLayer::ActorsDuringTurns,
        &auxiliary,
        origin,
        Placing::Capped,
    );
    let attached = SpriteDrawRequest::unclipped(
        SpriteLayer::ActorsDuringTurns,
        &door,
        origin,
        Placing::Wrapping,
    );
    let mut batch = super::NmiBatch::default();
    let other_only = SideDraws::new(Vec::from([capped]), None);
    assert_eq!(super::write_all(&mut batch, &other_only), Ok(None));
    let with_door = SideDraws::new(Vec::from([capped]), Some(attached));
    assert_eq!(super::write_all(&mut batch, &with_door), Ok(Some(2..3)));
    assert_eq!(batch.sprites, render::budget::SlotsUsed(3));
    let [first, second, third, ..] = &batch.oam.low;
    assert_eq!([first.tile, second.tile, third.tile], [15, 15, 23]);

    let previous = batch.oam;
    let invalid = render::budget::SlotsUsed(u16::MAX);
    batch.sprites = invalid;
    assert_eq!(
        super::write_all(&mut batch, &with_door),
        Err(super::Fault::Sprites(
            crate::production::sprite_budget::Refusal::InvalidCursor
        )),
    );
    assert_eq!(batch.oam, previous);
    assert_eq!(batch.sprites, invalid);
}
