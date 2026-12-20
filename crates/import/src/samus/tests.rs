use super::rom_tables::records::tiles::TileDefinitionId;
use super::*;
use crate::rom::Rom;
use data::assets::samus::map::{MAP, id_of, key_of};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use types::Facing;

fn rom() -> Option<Rom> {
    let path = crate::rom::test_rom_path();
    let image = std::fs::read(path).ok()?;
    Some(Rom::new(image).unwrap())
}

#[test]
fn every_imported_figure_maps_back_to_its_own_pose_id() {
    for entry in MAP {
        assert_eq!(key_of(entry.id), Some(entry.key), "{:?}", entry.id);
        assert_eq!(map::figure_of(entry.id), Some(entry.figure()));
        assert_eq!(id_of(entry.key, entry.sprite), Some(entry.id));
        for sprite in [
            Sprite::Plain,
            Sprite::ScrewAttack,
            Sprite::SpaceJump,
            Sprite::OtherSuit,
        ] {
            let id = id_of(entry.key, sprite).unwrap();
            assert_eq!(key_of(id), Some(entry.key));
        }
    }
    assert_eq!(key_of(PoseId(0xFD)), None);
}

#[test]
fn every_pose_of_hers_imports_with_its_frames() {
    let Some(cartridge) = rom() else {
        return;
    };
    let assets = import(cartridge.lorom()).unwrap();
    assert_eq!(assets.clips.len(), MAP.len());
    for (asset, entry) in assets.clips.iter().zip(MAP) {
        assert_eq!(asset.figure, entry.figure());
        assert_eq!(assets.clip(entry.figure()), Some(asset));
        assert!(!asset.frames.is_empty(), "{:?}", entry.id);
        assert!(
            asset.frames.iter().any(|frame| frame.top.is_some()),
            "{:?}",
            entry.id
        );
    }
    let frames: usize = assets.clips.iter().map(|asset| asset.frames.len()).sum();
    assert!(frames > assets.sheet.sprites.len());
    assert!(frames > assets.sheet.uploads.len());
}

#[test]
#[ignore = "requires the player's ROM"]
fn sheet_uploads_preserve_the_queued_ids_and_tile_pixels() {
    let cartridge = rom().expect("player ROM required");
    let tables = read_tables(cartridge.lorom()).unwrap();
    let body = from_tables(&tables).unwrap();
    let frames = MAP.iter().zip(&body.clips).flat_map(|(entry, pictures)| {
        pictures
            .frames
            .iter()
            .enumerate()
            .map(move |(index, picture)| (entry.id, index, picture))
    });
    for (id, index, picture) in frames {
        let frame = AnimationFrame(u16::try_from(index).unwrap());
        let original = tables.tiles.frame(id, frame);
        let Some(tiles) = picture.tiles else {
            assert!(original.is_none(), "{id:?} {frame:?}");
            continue;
        };
        let original = original.unwrap();
        check_upload(&tables, &body, original.top, tiles.top);
        assert_eq!(original.bottom.is_some(), tiles.bottom.is_some());
        if let Some((id, tiles)) = original.bottom.zip(tiles.bottom) {
            check_upload(&tables, &body, id, tiles);
        }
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
        assert_eq!(strip.tiles().0.len(), native.len() / 32);
        for (tile, packed) in strip.tiles().0.iter().zip(native.as_chunks::<32>().0) {
            for (row, pixels) in tile.0.iter().enumerate() {
                for (x, &pixel) in pixels.iter().enumerate() {
                    let shift = 7_usize.wrapping_sub(x);
                    let row = row.wrapping_mul(2);
                    let expected = [0_usize, 1, 16, 17].into_iter().enumerate().fold(
                        0,
                        |pixel, (plane, offset)| {
                            let plane_byte = packed[row.wrapping_add(offset)];
                            pixel | (((plane_byte >> shift) & 1) << plane)
                        },
                    );
                    assert!(pixel == expected, "Samus upload {id:?} pixel differs");
                }
            }
        }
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
    let cartridge = rom().expect("player ROM required");
    let rom = cartridge.lorom();
    let tables = read_tables(rom).unwrap();
    let raw = from_tables(&tables).unwrap();
    let paces = rom_tables::animation::paces(rom).unwrap();
    let imported = art_from_tables(&tables, &paces).unwrap();
    let mut shifted = 0_usize;
    let projected = imported.clips.poses().iter().zip(&raw.clips);
    let frames = projected.flat_map(|(pose, source)| {
        source
            .frames
            .iter()
            .enumerate()
            .map(move |(index, original)| (pose, index, original))
    });
    for (pose, index, original) in frames {
        let Some(step) = pose.step_of(AnimationFrame(u16::try_from(index).unwrap())) else {
            continue;
        };
        let clip = imported.body.clips.get(pose.figure).unwrap();
        let actual = clip.frame(step).unwrap();
        let expected = body::step_picture(&raw.sheet, raw.chest, original);
        let matching_picture = actual.picture == expected;
        assert!(matching_picture, "{:?} {step:?}", pose.id);
        assert_eq!(actual.tiles, original.tiles, "{:?} {step:?}", pose.id);
        shifted = shifted.saturating_add(usize::from(usize::from(step.0) != index));
    }
    assert!(
        shifted > 0,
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
    assert!(MAP.windows(2).all(|pair| pair[0].id.0 < pair[1].id.0));
    let mapped = (0..IDS).filter(|&id| key_of(PoseId(id)).is_some()).count();
    assert_eq!((mapped, usize::from(IDS) - mapped), (168, 85));
    for id in [0x0D, 0x20, 0x47, 0x5B, 0xA8, 0xBA, 0xC9, 0xD5, 0xE8, 0xF0] {
        assert_eq!(key_of(PoseId(id)), None, "{id:#04X}");
    }
}

#[test]
fn the_equipment_draws_the_spin_and_the_suit_facing_the_screen() {
    let spin = key_of(PoseId(0x19)).unwrap();
    assert_eq!(id_of(spin, Sprite::Plain), Some(PoseId(0x19)));
    assert_eq!(id_of(spin, Sprite::SpaceJump), Some(PoseId(0x1B)));
    assert_eq!(id_of(spin, Sprite::ScrewAttack), Some(PoseId(0x81)));
    assert_eq!(id_of(spin, Sprite::OtherSuit), Some(PoseId(0x19)));
    let screen = key_of(PoseId(0x00)).unwrap();
    assert_eq!(id_of(screen, Sprite::OtherSuit), Some(PoseId(0x9B)));
    assert_eq!(id_of(screen, Sprite::ScrewAttack), Some(PoseId(0x00)));
    let wall = key_of(PoseId(0x83)).unwrap();
    assert_eq!(id_of(wall, Sprite::SpaceJump), Some(PoseId(0x83)));
}

#[test]
fn the_landing_turn_gun_and_legs_tell_apart_the_sprites_one_action_shares() {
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
    assert_eq!(id_of(jump, Sprite::Plain), Some(PoseId(0x4D)));
    assert_eq!(id_of(striding, Sprite::Plain), Some(PoseId(0x51)));
    assert_eq!(id_of(firing, Sprite::Plain), Some(PoseId(0xE6)));
    assert_eq!(
        id_of(landing(LandedFrom::Spin), Sprite::Plain),
        Some(PoseId(0xA6))
    );
    let moonwalk_turn = pose(
        Body::Upright,
        Action::Turning(Turn::MoonwalkJump),
        Facing::Right,
        Aim::Forward,
    );
    assert_eq!(id_of(moonwalk_turn, Sprite::Plain), Some(PoseId(0xC0)));
}

#[test]
fn a_pose_no_sprite_of_its_own_shows_is_shown_by_its_nearest() {
    let turn = |body, kind, aim| pose(body, Action::Turning(kind), Facing::Left, aim);
    let air = turn(Body::Upright, Turn::Jump, Aim::DownForward);
    assert_eq!(id_of(air, Sprite::Plain), Some(PoseId(0x91)));
    let fall = turn(Body::Upright, Turn::Fall, Aim::DownForward);
    assert_eq!(id_of(fall, Sprite::Plain), Some(PoseId(0x95)));
    let crouched = turn(Body::Crouched, Turn::Ground, Aim::Down);
    assert_eq!(id_of(crouched, Sprite::Plain), Some(PoseId(0x99)));
    let running = pose(Body::Upright, Action::Running, Facing::Left, Aim::Down);
    assert_eq!(id_of(running, Sprite::Plain), None);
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
