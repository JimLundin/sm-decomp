use super::{
    FigureRequest, Pair, Shaft, ShaftPictureOrder, SpriteActorDepth, SpriteColours, overlay,
};
use actors::population::stage::Stage;
use actors::shaft::overlay::place_shaft_overlay;
use actors::shaft::picture::{FigureId, ScreenPoint};
use core::num::Wrapping;
use data::assets::actors::{CERES_OWNERS, room_colours};
use data::assets::shaft::{OverlayDrawing, PlatformTile, ROTATION_SAMPLES, RotationSample};
use data::spritemap::{Spritemap, SpritemapEntry};
use render::budget::Rules;
use render::sprite::{SpriteFrameOrder, frame};
use render::{ActorOwner, ActorSet, SpriteSet};

fn shaft() -> Shaft {
    let map = Spritemap {
        entries: Vec::from([SpritemapEntry::default()]),
    };
    let platform_tile = PlatformTile(0);
    let platform_row = [platform_tile; 4];
    let rotation_sample = RotationSample::default();
    Shaft {
        overlay: data::assets::art::TileSheet::default(),
        overlays: [FigureId(1), FigureId(2)].map(|figure| OverlayDrawing {
            figure,
            drawing: map.figure().unwrap(),
        }),
        overlay_radius: 0,
        platform: [platform_row; 2],
        rotation: [rotation_sample; ROTATION_SAMPLES],
    }
}

#[test]
fn the_overlay_follows_the_door_owner_written_on_placement() {
    let anchor = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    let placed = place_shaft_overlay(Stage::Escape, anchor);
    let draw = FigureRequest {
        figure: FigureId(1),
        origin: ScreenPoint { x: 0, y: 0 },
        order: ShaftPictureOrder::Overlay,
    };
    let depth = SpriteActorDepth::new(2).unwrap();
    let request = overlay(&shaft(), draw, depth, CERES_OWNERS).unwrap();
    let owner = CERES_OWNERS.of(placed.door_colours.over);
    assert_eq!(request.colours, SpriteColours::Owner(owner));
    let order = SpriteFrameOrder::only(request.layer);
    let sets = room_colours(&[]).unwrap().owner_sets;
    let ActorOwner(doors) = CERES_OWNERS.doors;
    assert_eq!(sets.sprite(owner), Ok(SpriteSet::of::<7>()));
    let moved = SpriteSet::of::<3>();
    let moved_sets = render::OwnerSets {
        actors_by_number: sets
            .actors_by_number
            .iter()
            .copied()
            .enumerate()
            .map(|(index, original)| {
                if index == usize::from(doors) {
                    Some(ActorSet::Sprite(moved))
                } else {
                    original
                }
            })
            .collect(),
        ..sets
    };
    let plan = frame(Rules::REFERENCE, &moved_sets, &order, &[request]).unwrap();
    assert_eq!(plan.writes.first().unwrap().look.colour_row, moved);
}

fn short_table() -> super::NmiBatch {
    let mut batch = super::NmiBatch::default();
    batch.begin_sprite_table(Rules {
        slots: render::budget::TableSize::new(16).unwrap(),
    });
    batch
}

fn run(count: usize) -> super::SpriteDrawRequest {
    let art = Spritemap {
        entries: Vec::from_iter(core::iter::repeat_n(SpritemapEntry::default(), count)),
    };
    super::SpriteDrawRequest::unclipped(
        super::SpriteLayer::Samus,
        art.figure().unwrap(),
        Pair { x: 73, y: 26 },
        super::Placing::Wrapping,
    )
}

#[test]
fn horizontal_dust_yields_to_the_next_body_and_never_advances_the_cursor() {
    use data::assets::actors::BASE_COLOURS;
    for count in [0, 1] {
        let mut batch = short_table();
        let picture = super::Picture {
            requests: (0..count).map(|_| run(1)).collect(),
            horizontal: Some(super::Horizontal { index: 0, left: 17 }),
            ..super::Picture::default()
        };
        picture.encode(&mut batch, &BASE_COLOURS).unwrap();
        let entry = batch.oam.low.first().unwrap();
        let shown = if count == 0 {
            [17, crate::exact::sprites::HIDDEN_Y]
        } else {
            [73, 26]
        };
        assert_eq!([entry.x, entry.y], shown);
        assert_eq!(batch.sprites.used, render::budget::SlotsUsed(count));
    }
}

fn standing_picture(count: usize) -> super::Picture {
    let strips = super::StandingStrips {
        upper_first: Some(data::assets::samus::body::StandingStripId(2)),
        ..super::StandingStrips::default()
    };
    super::Picture {
        requests: Vec::from([run(1), run(count)]),
        standing: Some(super::Standing { index: 1, strips }),
        ..super::Picture::default()
    }
}

#[test]
fn standing_checks_the_planned_start_before_replacing_the_table_or_strips() {
    use data::assets::actors::BASE_COLOURS;
    let mut batch = short_table();
    standing_picture(14)
        .encode(&mut batch, &BASE_COLOURS)
        .unwrap();
    assert_eq!(batch.sprites.used, render::budget::SlotsUsed(15));
    assert_ne!(batch.standing_strips, super::StandingStrips::default());
    let before = batch.clone();
    assert_eq!(
        standing_picture(15).encode(&mut batch, &BASE_COLOURS),
        Err(super::Fault::StandingPicture(
            super::blackout::Fault::StandingPicture
        ))
    );
    assert_eq!(batch, before);
}

#[test]
fn a_refused_dust_write_preserves_the_held_frame_and_pending_platform() {
    use crate::production::played::RoomDisplay;
    use data::assets::actors::BASE_COLOURS;
    let mut batch = short_table();
    let mut pending = super::Sprites::Pending;
    let mut platform = None;
    let before = batch.clone();
    let picture = super::Picture {
        requests: Vec::from([super::SpriteDrawRequest {
            placing: super::Placing::Capped,
            ..run(16)
        }]),
        horizontal: Some(super::Horizontal { index: 1, left: 17 }),
        ..super::Picture::default()
    };
    let result = pending.prepare(RoomDisplay::Encode, (&mut batch, &mut platform), |next| {
        picture.encode(next, &BASE_COLOURS).map(|()| None)
    });
    assert_eq!(
        result,
        Err(super::Fault::Sprites(super::Refusal::PastTheEnd))
    );
    assert_eq!(batch, before);
    assert_eq!(pending, super::Sprites::Pending);
    assert_eq!(platform, None);
}

#[test]
fn standing_replaces_only_its_own_settings_after_an_effect_wraps() {
    use data::assets::actors::BASE_COLOURS;
    let effect = Spritemap {
        entries: Vec::from_iter(core::iter::repeat_n(
            SpritemapEntry {
                size: data::spritemap::SpriteSize::Large,
                ..SpritemapEntry::default()
            },
            16,
        )),
    };
    let request = super::SpriteDrawRequest {
        figure: effect.figure().unwrap(),
        layer: super::SpriteLayer::ActorShotsAhead,
        ..run(1)
    };
    let picture = super::Picture {
        requests: Vec::from([request, run(1)]),
        ..standing_picture(1)
    };
    let mut batch = short_table();
    picture.encode(&mut batch, &BASE_COLOURS).unwrap();
    assert_eq!(batch.oam.high.first(), Some(&0b1010_1000));
    assert_eq!(batch.sprites.used, render::budget::SlotsUsed(1));
}
