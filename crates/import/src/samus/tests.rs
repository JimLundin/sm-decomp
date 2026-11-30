use super::rom_tables::records::tiles::TileDefinitionId;
use super::*;
use crate::rom::Rom;
use data::assets::samus::key::{
    Action, Aim, Body, Dress, Facing, Gun, LandedFrom, Legs, Pose, SpinSprite, Suit, Turn,
};
use data::assets::samus::map::{MAP, id_of, key_of};

/// The ROM, from `SM_ROM` or the checkout's `rom/sm.smc`; `None` where it isn't present.
fn rom() -> Option<Rom> {
    let path = std::env::var_os("SM_ROM").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc"),
        std::path::PathBuf::from,
    );
    let image = std::fs::read(path).ok()?;
    Some(Rom::new(image).unwrap())
}

/// Every dress she can wear.
fn dresses() -> Vec<Dress> {
    [
        SpinSprite::Plain,
        SpinSprite::SpaceJump,
        SpinSprite::ScrewAttack,
    ]
    .into_iter()
    .flat_map(|spin| {
        [Suit::First, Suit::VariaOrGravity]
            .into_iter()
            .map(move |suit| Dress { spin, suit })
    })
    .collect()
}

#[test]
fn every_pose_of_hers_is_one_id_and_back_in_its_dress() {
    for entry in MAP {
        assert_eq!(key_of(entry.id), Some(entry.key), "{:?}", entry.id);
        for dress in dresses() {
            let id = id_of(entry.key, dress);
            assert!(id.is_some(), "{:?} in {dress:?}", entry.id);
            if entry.worn.holds(dress) {
                assert_eq!(id, Some(entry.id), "{dress:?}");
            }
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
        assert_eq!(asset.key, entry.key);
        assert!(!asset.frames.is_empty(), "{:?}", entry.id);
        assert!(
            asset.frames.iter().any(|frame| frame.top.is_some()),
            "{:?}",
            entry.id
        );
    }
    // A sprite list or an upload the frames share is kept once.
    let frames: usize = assets.clips.iter().map(|asset| asset.frames.len()).sum();
    assert!(frames > assets.sheet.sprites.len());
    assert!(frames > assets.sheet.uploads.len());
    assert_eq!(assets.sheet.uploads.len(), assets.upload_sources.len());
}

#[test]
#[ignore = "requires the player's ROM"]
fn sheet_uploads_preserve_the_queued_ids_and_tile_bytes() {
    let cartridge = rom().expect("player ROM required");
    let tables = read_tables(cartridge.lorom()).unwrap();
    let body = from_tables(&tables).unwrap();
    for (entry, pictures) in MAP.iter().zip(&body.clips) {
        for (index, picture) in pictures.frames.iter().enumerate() {
            let frame = AnimationFrame(u16::try_from(index).unwrap());
            let original = tables.tiles.frame(entry.id, frame);
            let Some(tiles) = picture.tiles else {
                assert!(original.is_none(), "{:?} {frame:?}", entry.id);
                continue;
            };
            let original = original.unwrap();
            let source = |id: TileDefinitionId, tiles: TilesId| {
                assert_eq!(canonical::to_bytes(&id), canonical::to_bytes(&tiles));
                let definition = tables.tiles.definition(id).unwrap();
                let upload = body.sheet.upload(tiles).unwrap();
                assert_eq!(
                    body.upload_sources[usize::from(tiles.0)],
                    definition.source.into()
                );
                let first = if definition.first == 0 {
                    0x1_0000
                } else {
                    usize::from(definition.first)
                };
                let first_matches = tables.graphics.bytes(definition.source, first)
                    == Some(upload.first.as_slice());
                assert!(first_matches, "first upload bytes differ for {id:?}");
                if definition.second == 0 {
                    assert_eq!(upload.second.len(), 0);
                } else {
                    let second = usize::from(definition.second);
                    let second_matches = tables.graphics.bytes(definition.second_source(), second)
                        == Some(upload.second.as_slice());
                    assert!(second_matches, "second upload bytes differ for {id:?}");
                }
            };
            source(original.top, tiles.top);
            assert_eq!(original.bottom.is_some(), tiles.bottom.is_some());
            if let Some((id, tiles)) = original.bottom.zip(tiles.bottom) {
                source(id, tiles);
            }
        }
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn shown_steps_project_the_cartridge_picture_and_strip_rows() {
    let cartridge = rom().expect("player ROM required");
    let rom = cartridge.lorom();
    let tables = read_tables(rom).unwrap();
    let raw = from_tables(&tables).unwrap();
    let imported = art(rom).unwrap();
    let appearance = clips::Clips::import(rom, &tables.poses).unwrap();
    let mut shifted = 0_usize;
    for ((pose, source), target) in appearance
        .poses()
        .iter()
        .zip(&raw.clips)
        .zip(&imported.body.clips)
    {
        for (index, original) in source.frames.iter().enumerate() {
            let Some(step) = pose.step_of(AnimationFrame(u16::try_from(index).unwrap())) else {
                continue;
            };
            if matches!(
                pose.clip.at(step),
                Some(samus_appearance::Instruction::Show(_))
            ) {
                let actual = &target.frames[usize::from(step.0)];
                let expected = body::step_picture(&raw.sheet, raw.chest, original);
                let matching_picture = actual.picture == expected;
                assert!(matching_picture, "{:?} {step:?}", pose.id);
                assert_eq!(actual.tiles, original.tiles, "{:?} {step:?}", pose.id);
                if usize::from(step.0) != index {
                    shifted = shifted.saturating_add(1);
                }
            }
        }
    }
    assert!(
        shifted > 0,
        "wall jump reaches picture rows after an instruction operand"
    );
}

/// The original's pose ids: `00h` to `FCh`.
const IDS: u16 = 0xFD;

const PLAIN: Dress = Dress {
    spin: SpinSprite::Plain,
    suit: Suit::First,
};

/// A pose facing `facing`, gun stowed and legs together.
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
    // Another domain's and the unused ids have no pose.
    for id in [0x0D, 0x20, 0x47, 0x5B, 0xA8, 0xBA, 0xC9, 0xD5, 0xE8, 0xF0] {
        assert_eq!(key_of(PoseId(id)), None, "{id:#04X}");
    }
}

#[test]
fn the_equipment_draws_the_spin_and_the_suit_facing_the_screen() {
    let spin = key_of(PoseId(0x19)).unwrap();
    let dressed = |spin| Dress {
        spin,
        suit: Suit::First,
    };
    assert_eq!(id_of(spin, dressed(SpinSprite::Plain)), Some(PoseId(0x19)));
    assert_eq!(
        id_of(spin, dressed(SpinSprite::SpaceJump)),
        Some(PoseId(0x1B))
    );
    assert_eq!(
        id_of(spin, dressed(SpinSprite::ScrewAttack)),
        Some(PoseId(0x81))
    );
    let screen = key_of(PoseId(0x00)).unwrap();
    let suited = Dress {
        spin: SpinSprite::Plain,
        suit: Suit::VariaOrGravity,
    };
    assert_eq!(id_of(screen, suited), Some(PoseId(0x9B)));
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
    assert_eq!(id_of(jump, PLAIN), Some(PoseId(0x4D)));
    assert_eq!(id_of(striding, PLAIN), Some(PoseId(0x51)));
    assert_eq!(id_of(firing, PLAIN), Some(PoseId(0xE6)));
    assert_eq!(id_of(landing(LandedFrom::Spin), PLAIN), Some(PoseId(0xA6)));
    let moonwalk_turn = pose(
        Body::Upright,
        Action::Turning(Turn::MoonwalkJump),
        Facing::Right,
        Aim::Forward,
    );
    assert_eq!(id_of(moonwalk_turn, PLAIN), Some(PoseId(0xC0)));
}

#[test]
fn a_pose_no_sprite_of_its_own_shows_is_shown_by_its_nearest() {
    let turn = |body, kind, aim| pose(body, Action::Turning(kind), Facing::Left, aim);
    let air = turn(Body::Upright, Turn::Jump, Aim::DownForward);
    assert_eq!(id_of(air, PLAIN), Some(PoseId(0x91)));
    let fall = turn(Body::Upright, Turn::Fall, Aim::DownForward);
    assert_eq!(id_of(fall, PLAIN), Some(PoseId(0x95)));
    let crouched = turn(Body::Crouched, Turn::Ground, Aim::Down);
    assert_eq!(id_of(crouched, PLAIN), Some(PoseId(0x99)));
    // No sprite aims a running pose down.
    let running = pose(Body::Upright, Action::Running, Facing::Left, Aim::Down);
    assert_eq!(id_of(running, PLAIN), None);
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
