use crate::production::played::RoomDisplay;
use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::Enemies;
use crate::production::played::tests::{content, state};
use actors::bosses::ridley::art::{BodyPart, RidleyArt, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::picture::{HisPicture, RidleyPictureContent, RoomAsDrawn};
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

fn baby_figure(look: BabyLook) -> SpriteFigure {
    match look {
        BabyLook::First => figure(1, 3),
        BabyLook::Second | BabyLook::Third => SpriteFigure::EMPTY,
    }
}

fn body_parts(look: actors::bosses::ridley::roar::RidleyLook) -> Vec<BodyPart> {
    use actors::bosses::ridley::roar::RidleyLook::{Open, Rest, TakeOff1, TakeOff2, Wide};
    match look {
        Rest => Vec::from([BodyPart {
            offset: Pair { x: 0, y: 0 },
            figure: figure(2, 0),
        }]),
        Open | Wide | TakeOff1 | TakeOff2 => Vec::new(),
    }
}

fn art() -> RidleyArt {
    let tips = std::array::repeat(SpriteFigure::EMPTY);
    let links = enum_map::EnumMap::from_array(std::array::repeat(SpriteFigure::EMPTY));
    let wings = WingFigures {
        left: std::array::repeat(SpriteFigure::EMPTY),
        right: std::array::repeat(SpriteFigure::EMPTY),
    };
    let door = figure(3, 0);
    RidleyArt {
        tips,
        links,
        wings,
        babies: enum_map::EnumMap::from_fn(baby_figure),
        door,
        bodies: enum_map::EnumMap::from_fn(body_parts),
        body_reactions: None,
    }
}

#[test]
fn without_ridley_only_samus_picture_is_written() {
    let room = state(Vec::new());
    let samus = samus_picture();
    let mut enemies = Enemies::none(room.quake);
    let spans = room
        .write_ordinary_sprites(
            super::SpriteWork {
                room_video: &mut RoomVideo::default(),
                display: RoomDisplay::Encode,
                enemies: &mut enemies,
                content: &content(),
            },
            Some(&samus),
            room.camera.position(),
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
    let draws = picture.late_draws(
        RidleyPictureContent {
            art: &art,
            owners: content().ceres_colours.owners,
        },
        drawn_room,
    );
    assert_eq!(draws.requests().len(), 1);
}

fn hovering_ridley() -> actors::bosses::ridley::CeresRidley {
    use actors::bosses::ridley::CeresRidley;
    use actors::bosses::ridley::outcome::RidleyOutcome;
    use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
    use actors::bosses::ridley::roar::RidleyLook;

    let placed = CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    CeresRidley {
        clock: actors::clock::ActorClock { count: 1, shake: 2 },
        phase: RidleyPhase::InFlight(FlightPhase::Hovering),
        look: Some(RidleyLook::Rest),
        position: Pair {
            x: Wrapping(100),
            y: Wrapping(40),
        },
        ..placed
    }
}

fn quiet_run(ridley: actors::bosses::ridley::CeresRidley) -> actors::bosses::ridley::RidleyRun {
    actors::bosses::ridley::RidleyRun {
        ridley,
        sounds: Vec::new(),
        baby_cry: None,
        colours: None,
        fade: None,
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
    }
}

fn ridley_clock(enemies: &Enemies) -> actors::clock::ActorClock {
    enemies.actors.as_ref().unwrap().ridley().unwrap().clock
}

fn written_ridley(
    room: &super::super::State,
    enemies: &mut Enemies,
    sink: RoomDisplay,
) -> RoomVideo {
    let mut video = RoomVideo::default();
    let content = crate::production::played::Content {
        ridley_picture: Some(art()),
        ..content()
    };
    let _ = room
        .write_ordinary_sprites(
            super::SpriteWork {
                room_video: &mut video,
                display: sink,
                enemies,
                content: &content,
            },
            None,
            room.camera.position(),
        )
        .unwrap();
    video
}

#[test]
fn discarding_the_frame_still_spends_ridleys_retained_shake() {
    use actors::clock::ActorClock;

    let mut room = state(Vec::new());
    let ridley = hovering_ridley();
    crate::production::played::tests::set_station_head(
        &mut room.station.actors,
        &actors::population::roster::HeadActor::Ridley(ridley),
    );
    let mut enabled = Enemies::with_ridley(
        room.quake,
        Some(room.station.actors.clone()),
        Some(quiet_run(ridley)),
    );
    let mut disabled =
        Enemies::with_ridley(room.quake, enabled.actors.clone(), enabled.ridley.clone());
    let unchanged = RoomVideo::default().video.batch.oam;

    let enabled_video = written_ridley(&room, &mut enabled, RoomDisplay::Encode);
    let disabled_video = written_ridley(&room, &mut disabled, RoomDisplay::Discard);
    assert_eq!(ridley_clock(&enabled), ActorClock { count: 1, shake: 1 });
    assert_eq!(ridley_clock(&disabled), ridley_clock(&enabled));
    assert_ne!(enabled_video.video.batch.oam, unchanged);
    assert_eq!(disabled_video.video.batch.oam, unchanged);
    assert_eq!(
        usize::from(enabled_video.video.batch.sprites.used().count()),
        1
    );
    assert_eq!(
        usize::from(disabled_video.video.batch.sprites.used().count()),
        0
    );
    room.station.ran(&mut disabled);
    assert_eq!(room.station.actors.ridley().unwrap().clock.shake, 1);
}

const fn turn_request(
    figure: SpriteFigure,
    placing: render::budget::Placing,
) -> render::sprite::SpriteDrawRequest {
    render::sprite::SpriteDrawRequest::unclipped(
        render::sprite::SpriteLayer::ActorsDuringTurns,
        figure,
        Pair { x: 0, y: 0 },
        placing,
    )
}

#[test]
fn submission_reports_the_attached_role_independently_of_the_budget() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;

    let sets = test_owner_sets();
    let auxiliary = figure(15, 0);
    let door = figure(23, 0);
    let capped = turn_request(auxiliary, Placing::Capped);
    let attached = turn_request(door, Placing::Wrapping);
    let mut batch = super::NmiBatch::default();
    let early = SideDraws::new(Vec::from([capped.clone(), capped]), Some(attached));
    let draws = super::OrdinaryActorDraws {
        early,
        ..Default::default()
    };
    let mut table = crate::exact::sprites::table::admit(batch.sprites.rules(), &batch.oam).unwrap();
    let spans = super::State::encode_ordinary_sprites((&mut batch, &mut table), None, draws, &sets)
        .unwrap();
    assert_eq!(spans.door, Some(2..3));
    assert_eq!(spans.samus, None);
    assert_eq!(batch.sprites.used().count(), 3);
    let [first, second, third, ..] = &batch.oam.low;
    assert_eq!([first.tile, second.tile, third.tile], [15, 15, 23]);
}

fn test_owner_sets() -> render::OwnerSets {
    render::OwnerSets {
        beam: render::SpriteSet::FIRST,
        suit: render::SpriteSet::FIRST,
        flashing: render::SpriteSet::FIRST,
        common: render::SpriteSet::FIRST,
        actors_by_number: Vec::new(),
    }
}

#[test]
fn refused_ridley_owner_keeps_prepared_and_displayed_sprites() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;
    use render::sprite::SpriteColours;

    let owner = render::ColourOwner::Actor(render::ActorOwner(0));
    let early = turn_request(figure(15, 0), Placing::Wrapping);
    let late = render::sprite::SpriteDrawRequest {
        colours: SpriteColours::Owner(owner),
        ..turn_request(figure(23, 0), Placing::Wrapping)
    };
    let mut room_video = prepared_room();
    let before = room_video.clone();
    let result = super::State::prepare_ordinary_sprites(
        &mut room_video,
        None,
        Some(super::OrdinaryActorDraws {
            early: SideDraws::new(Vec::from([early]), None),
            body: Vec::new(),
            late: SideDraws::new(Vec::new(), Some(late)),
        }),
        &test_owner_sets(),
    );
    assert_eq!(
        result.err(),
        Some(super::Fault::Sprites(
            crate::production::sprite_budget::Refusal::NoOwnerSet(render::NoOwnerSet(owner)),
        ))
    );
    assert_eq!(room_video, before);
}

fn prepared_room() -> RoomVideo {
    let mut room_video = RoomVideo::default();
    let prepared = turn_request(figure(7, 0), render::budget::Placing::Wrapping);
    let _ = room_video
        .prepare_ordinary_sprites(|batch, _| {
            batch
                .append_sprite_request(&test_owner_sets(), &prepared)
                .map(|()| super::Spans::default())
                .map_err(super::Fault::Sprites)
        })
        .unwrap();
    room_video
}

fn samus_picture() -> [player::appearance::BodyDraw; 1] {
    [player::appearance::BodyDraw {
        placing: render::budget::Placing::Lone,
        pieces: Vec::from([player::appearance::BodyObject {
            position: Pair { x: 0, y: 0 },
            style: render::sprite::SpriteLook {
                picture: render::sprite::SpritePicture::FIRST,
                colour_row: render::SpriteSet::FIRST,
                size: render::sprite::SpriteSize::Small,
                priority: render::sprite::SpritePriority::BEHIND_ALL,
                flip: types::Flip::None,
            },
        }]),
    }]
}

fn short_room_frame() -> super::NmiBatch {
    let mut batch = super::NmiBatch::default();
    batch.begin_sprite_table(render::budget::Rules {
        slots: render::budget::TableSize::new(16).unwrap(),
    });
    batch
}

#[test]
fn an_attached_door_follows_the_wrapped_destination_of_earlier_draws() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;
    let earlier = turn_request(figure(15, 0), Placing::Wrapping);
    let door = turn_request(figure(23, 0), Placing::Capped);
    let draws = super::OrdinaryActorDraws {
        early: SideDraws::new(
            Vec::from_iter(core::iter::repeat_n(earlier, 16)),
            Some(door),
        ),
        ..Default::default()
    };
    let mut batch = short_room_frame();
    let mut table = crate::exact::sprites::table::admit(batch.sprites.rules(), &batch.oam).unwrap();
    let spans = super::State::encode_ordinary_sprites(
        (&mut batch, &mut table),
        None,
        draws,
        &test_owner_sets(),
    )
    .unwrap();
    assert_eq!(spans.door, Some(0..1));
    assert_eq!(batch.oam.low.first().unwrap().tile, 23);
}

#[test]
fn a_wrapping_door_keeps_the_pre_and_post_draw_cursor() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;
    let earlier = turn_request(figure(15, 0), Placing::Capped);
    let door = turn_request(figure(23, 0), Placing::Wrapping);
    let draws = super::OrdinaryActorDraws {
        early: SideDraws::new(
            Vec::from_iter(core::iter::repeat_n(earlier, 15)),
            Some(door),
        ),
        ..Default::default()
    };
    let mut batch = short_room_frame();
    let mut table = crate::exact::sprites::table::admit(batch.sprites.rules(), &batch.oam).unwrap();
    let spans = super::State::encode_ordinary_sprites(
        (&mut batch, &mut table),
        None,
        draws,
        &test_owner_sets(),
    )
    .unwrap();
    let range = spans.door.unwrap();
    assert_eq!([range.start, range.end], [15, 0]);
    assert_eq!(batch.oam.low.get(15).unwrap().tile, 23);
}

#[test]
fn samus_starts_after_a_complete_wrap_and_an_empty_door_uses_no_slots() {
    use actors::bosses::ridley::picture::SideDraws;
    use render::budget::Placing;
    let earlier = turn_request(figure(15, 0), Placing::Wrapping);
    let door = turn_request(SpriteFigure::EMPTY, Placing::Capped);
    let draws = super::OrdinaryActorDraws {
        early: SideDraws::new(
            Vec::from_iter(core::iter::repeat_n(earlier, 16)),
            Some(door),
        ),
        ..Default::default()
    };
    let mut batch = short_room_frame();
    let mut table = crate::exact::sprites::table::admit(batch.sprites.rules(), &batch.oam).unwrap();
    let spans = super::State::encode_ordinary_sprites(
        (&mut batch, &mut table),
        Some(&samus_picture()),
        draws,
        &test_owner_sets(),
    )
    .unwrap();
    assert_eq!(spans.door, Some(0..0));
    assert_eq!(spans.samus, Some(0..1));
    assert_eq!(batch.sprites.used().count(), 1);
}
