use super::rom_tables::records::tiles::TileDefinitionId;
use super::{
    AnimationFrame, BottomHalf, MovementType, Pools, PoseId, SamusAssets, SpriteId, Spritemap,
    Tables, TileStrip, TilesId, Why, art_from_tables, body, bottom_half, from_tables, import, map,
    read_tables, rom_tables,
};
use data::assets::samus::map::{MAP, NativeFigures, key_of};
use data::spritemap::SpritemapEntry;
use player::appearance::Figure;
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use types::Facing;

#[test]
fn a_full_sprite_pool_refuses_new_maps_and_preserves_existing_ids() {
    let map = |x| Spritemap {
        entries: Vec::from([SpritemapEntry {
            x,
            ..SpritemapEntry::default()
        }]),
    };
    let samples: Vec<Spritemap> = (0..=u16::MAX).map(|id| map(id.cast_signed())).collect();
    let missing = Spritemap::default();
    let duplicate = map(-1);
    let mut pools = Pools::default();
    for (index, sample) in samples.iter().enumerate() {
        let id = u16::try_from(index).unwrap();
        assert_eq!(pools.sprite(sample), Ok(SpriteId(id)));
    }
    assert_eq!(pools.sprite(&missing), Err(Why::Range));
    assert_eq!(pools.sprite(&duplicate), Ok(SpriteId(u16::MAX)));
    assert_eq!(pools.sprites.len(), usize::from(u16::MAX) + 1);
}

#[test]
fn every_imported_figure_maps_back_to_its_own_pose_id() {
    let native = NativeFigures::from_map().unwrap();
    for entry in MAP {
        assert_eq!(key_of(entry.id), Some(entry.key), "{:?}", entry.id);
        assert_eq!(map::figure_of(entry.id), Some(entry.figure()));
        assert_eq!(native.id_of(entry.figure()), Some(entry.id));
        for sprite in [
            Sprite::Plain,
            Sprite::ScrewAttack,
            Sprite::SpaceJump,
            Sprite::OtherSuit,
        ] {
            let id = native
                .id_of(Figure {
                    pose: entry.key,
                    sprite,
                })
                .unwrap();
            assert_eq!(key_of(id), Some(entry.key));
        }
    }
    assert_eq!(key_of(PoseId(0xFD)), None);
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_pose_of_hers_imports_with_its_frames() {
    let cartridge = crate::rom::required_rom();
    let assets = import(cartridge.lorom()).unwrap();
    assert_eq!(
        assets
            .clips()
            .iter()
            .map(|clip| clip.figure)
            .collect::<Vec<Figure>>(),
        MAP.iter()
            .map(|entry| entry.figure())
            .collect::<Vec<Figure>>()
    );
    for entry in MAP {
        let asset = assets.clip(entry.figure()).expect("imported pose");
        assert_eq!(asset.figure, entry.figure());
        assert_ne!(asset.frames.len(), 0, "{:?}", entry.id);
        assert_ne!(
            asset.frames.iter().position(|frame| frame.top.is_some()),
            None,
            "{:?}",
            entry.id
        );
    }
    let frames: usize = assets.clips().iter().map(|asset| asset.frames.len()).sum();
    assert_eq!(
        frames.cmp(&assets.sheet.sprites.len()),
        core::cmp::Ordering::Greater
    );
    assert_eq!(
        frames.cmp(&assets.sheet.uploads.len()),
        core::cmp::Ordering::Greater
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn sheet_uploads_preserve_the_queued_ids_and_tile_pixels() {
    let cartridge = crate::rom::required_rom();
    let tables = read_tables(cartridge.lorom()).unwrap();
    let body = from_tables(&tables).unwrap();
    let frames = MAP.iter().flat_map(|entry| {
        body.clip(entry.figure())
            .expect("imported pose")
            .frames
            .iter()
            .enumerate()
            .map(move |(index, picture)| (entry.id, index, picture))
    });
    for (id, index, picture) in frames {
        let frame = AnimationFrame(u16::try_from(index).unwrap());
        let original = tables.tiles.frame(id, frame);
        match picture.tiles {
            None => assert_eq!(original, None, "{id:?} {frame:?}"),
            Some(tiles) => check_frame_uploads(&tables, &body, original.unwrap(), tiles),
        }
    }
}

fn check_frame_uploads(
    tables: &Tables,
    body: &SamusAssets,
    source_frame: super::rom_tables::records::tiles::FrameTiles,
    tiles: data::assets::samus::FrameTiles,
) {
    check_upload(tables, body, source_frame.top, tiles.top);
    assert_eq!(source_frame.bottom.is_some(), tiles.bottom.is_some());
    if let Some((lower_id, lower_tiles)) = source_frame.bottom.zip(tiles.bottom) {
        check_upload(tables, body, lower_id, lower_tiles);
    }
}

fn check_upload(tables: &Tables, body: &SamusAssets, id: TileDefinitionId, tiles: TilesId) {
    assert_eq!(
        canonical::try_to_bytes(&id).unwrap(),
        canonical::try_to_bytes(&tiles).unwrap()
    );
    let definition = tables.tiles.definition(id).unwrap();
    let upload = body.sheet.upload(tiles).unwrap();
    let first = if definition.first == 0 {
        0x1_0000
    } else {
        usize::from(definition.first)
    };
    let check_strip = |source, len, strip: &TileStrip| {
        let native = tables.graphics.bytes(source, len).unwrap();
        let (chunks, remainder) = native.as_chunks::<32>();
        assert_eq!(remainder.len(), 0);
        let mut packed = chunks.iter();
        for tile in strip.tiles().as_slice() {
            check_pixels(tile, packed.next().expect("source tile"), id);
        }
        assert_eq!(packed.next(), None, "packed.next() must be None");
    };
    check_strip(definition.source, first, &upload.first);
    assert_eq!(upload.second.is_some(), definition.second != 0);
    if let Some(second) = &upload.second {
        check_strip(
            definition.second_source(),
            usize::from(definition.second),
            second,
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn shown_steps_project_the_cartridge_picture_and_strip_rows() {
    let cartridge = crate::rom::required_rom();
    let rom = cartridge.lorom();
    let tables = read_tables(rom).unwrap();
    let raw = from_tables(&tables).unwrap();
    let paces = rom_tables::animation::paces(rom).unwrap();
    let imported = art_from_tables(&tables, &paces).unwrap();
    let mut shifted = 0_usize;
    let frames = imported.clips.poses().iter().flat_map(|pose| {
        raw.clip(pose.figure)
            .expect("source pose")
            .frames
            .iter()
            .enumerate()
            .map(move |(index, original)| (pose, index, original))
    });
    for (pose, index, original) in frames {
        if let Some(step) = pose.step_of(AnimationFrame(u16::try_from(index).unwrap())) {
            let clip = imported.body.clips.get(pose.figure).unwrap();
            let actual = clip.frame(step).unwrap();
            let expected = body::step_picture(&raw.sheet, raw.chest, original);
            assert_eq!(actual.picture, expected, "{:?} {step:?}", pose.id);
            assert_eq!(actual.tiles, original.tiles, "{:?} {step:?}", pose.id);
            shifted = shifted.saturating_add(usize::from(usize::from(step.0) != index));
        }
    }
    assert_ne!(
        shifted, 0,
        "wall jump reaches picture rows after an instruction operand"
    );
}

const IDS: u16 = 0xFD;

const fn pose(body: Body, action: Action, facing: Facing, aim: Aim) -> Pose {
    Pose {
        body,
        action,
        facing,
        aim,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

#[test]
fn the_ids_are_in_order_and_168_of_253_are_hers() {
    assert_eq!(
        MAP.array_windows()
            .position(|[earlier, later]| earlier.id >= later.id),
        None
    );
    let mapped = (0..IDS).filter(|&id| key_of(PoseId(id)).is_some()).count();
    assert_eq!((mapped, usize::from(IDS) - mapped), (168, 85));
    for id in [0x0D, 0x20, 0x47, 0x5B, 0xA8, 0xBA, 0xC9, 0xD5, 0xE8, 0xF0] {
        assert_eq!(key_of(PoseId(id)), None, "{id:#04X}");
    }
}

#[test]
fn the_equipment_draws_the_spin_and_the_suit_facing_the_screen() {
    let native = NativeFigures::from_map().unwrap();
    let spin = key_of(PoseId(0x19)).unwrap();
    assert_eq!(
        native.id_of(Figure {
            pose: spin,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x19))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: spin,
            sprite: Sprite::SpaceJump
        }),
        Some(PoseId(0x1B))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: spin,
            sprite: Sprite::ScrewAttack
        }),
        Some(PoseId(0x81))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: spin,
            sprite: Sprite::OtherSuit
        }),
        Some(PoseId(0x19))
    );
    let screen = key_of(PoseId(0x00)).unwrap();
    assert_eq!(
        native.id_of(Figure {
            pose: screen,
            sprite: Sprite::OtherSuit
        }),
        Some(PoseId(0x9B))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: screen,
            sprite: Sprite::ScrewAttack
        }),
        Some(PoseId(0x00))
    );
    let wall = key_of(PoseId(0x83)).unwrap();
    assert_eq!(
        native.id_of(Figure {
            pose: wall,
            sprite: Sprite::SpaceJump
        }),
        Some(PoseId(0x83))
    );
}

#[test]
fn the_landing_turn_gun_and_legs_tell_apart_the_sprites_one_action_shares() {
    let native = NativeFigures::from_map().unwrap();
    let jump = pose(Body::Upright, Action::Jumping, Facing::Right, Aim::Forward);
    let landing = |from| {
        pose(
            Body::Upright,
            Action::Landing(from),
            Facing::Right,
            Aim::Forward,
        )
    };
    let firing = Pose {
        gun: Gun::Drawn,
        ..landing(LandedFrom::Jump)
    };
    let striding = Pose {
        legs: Legs::Striding,
        ..jump
    };
    assert_eq!(
        native.id_of(Figure {
            pose: jump,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x4D))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: striding,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x51))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: firing,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0xE6))
    );
    assert_eq!(
        native.id_of(Figure {
            pose: landing(LandedFrom::Spin),
            sprite: Sprite::Plain
        }),
        Some(PoseId(0xA6))
    );
    let moonwalk_turn = pose(
        Body::Upright,
        Action::Turning(Turn::MoonwalkJump),
        Facing::Right,
        Aim::Forward,
    );
    assert_eq!(
        native.id_of(Figure {
            pose: moonwalk_turn,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0xC0))
    );
}

#[test]
fn a_pose_no_sprite_of_its_own_shows_is_shown_by_its_nearest() {
    let native = NativeFigures::from_map().unwrap();
    let turn = |body, kind, aim| pose(body, Action::Turning(kind), Facing::Left, aim);
    let air = turn(Body::Upright, Turn::Jump, Aim::DownForward);
    assert_eq!(
        native.id_of(Figure {
            pose: air,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x91))
    );
    let fall = turn(Body::Upright, Turn::Fall, Aim::DownForward);
    assert_eq!(
        native.id_of(Figure {
            pose: fall,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x95))
    );
    let crouched = turn(Body::Crouched, Turn::Ground, Aim::Down);
    assert_eq!(
        native.id_of(Figure {
            pose: crouched,
            sprite: Sprite::Plain
        }),
        Some(PoseId(0x99))
    );
    let running = pose(Body::Upright, Action::Running, Facing::Left, Aim::Down);
    assert_eq!(
        native.id_of(Figure {
            pose: running,
            sprite: Sprite::Plain
        }),
        None
    );
}

#[test]
fn the_bottom_half_handlers_follow_the_movement_type() {
    let frame = AnimationFrame;
    assert_eq!(
        bottom_half(MovementType::SpinJumping, PoseId(0x19), frame(1)),
        BottomHalf::Hidden
    );
    assert_eq!(
        bottom_half(MovementType::SpinJumping, PoseId(0x19), frame(0)),
        BottomHalf::Drawn
    );
    assert_eq!(
        bottom_half(MovementType::CrouchingTransition, PoseId(0x37), frame(0)),
        BottomHalf::Hidden
    );
    assert_eq!(
        bottom_half(MovementType::CrouchingTransition, PoseId(0x35), frame(0)),
        BottomHalf::Drawn
    );
    assert_eq!(
        bottom_half(MovementType::Standing, PoseId(0x9B), frame(0)),
        BottomHalf::Drawn
    );
}

fn check_pixels(tile: &data::assets::art::Tile, packed: &[u8; 32], id: TileDefinitionId) {
    for (row, pixels) in tile.0.iter().enumerate() {
        let row_offset = row.wrapping_mul(2);
        for (x, &pixel) in pixels.iter().enumerate() {
            let shift = 7_usize.wrapping_sub(x);
            let bit = |offset| (packed[row_offset.wrapping_add(offset)] >> shift) & 1;
            let expected = bit(0) | (bit(1) << 1) | (bit(16) << 2) | (bit(17) << 3);
            assert_eq!(pixel, expected, "Samus upload {id:?} pixel differs");
        }
    }
}
