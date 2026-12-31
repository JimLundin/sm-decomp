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
