use super::{
    Chest, Figure, MovementPoses, PoseArt, PoseContent, PoseContentFault, PoseId, SamusAssets,
    SpriteSheet, TileSheet, TileStrip, TileUpload, Unkeyed, map, palettes,
};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite, Turn};
use types::Facing;

fn key(body: Body, action: Action, aim: Aim) -> Pose {
    Pose {
        body,
        action,
        facing: Facing::Right,
        aim,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

fn asset(pose: Pose, sprite: Sprite) -> PoseArt {
    PoseArt {
        figure: Figure { pose, sprite },
        frames: Vec::new(),
    }
}

fn assets(clips: Vec<PoseArt>) -> SamusAssets {
    SamusAssets::new(SpriteSheet::default(), clips, Vec::new(), Chest::default()).unwrap()
}

#[test]
fn a_turn_without_a_sprite_of_its_own_shows_its_nearest() {
    let air = Action::Turning(Turn::Fall);
    let ground = Action::Turning(Turn::Ground);
    let assets = assets(Vec::from([
        asset(key(Body::Upright, air, Aim::Down), Sprite::Plain),
        asset(key(Body::Crouched, ground, Aim::DownForward), Sprite::Plain),
    ]));
    let shown = |key| {
        assets
            .clip(Figure {
                pose: key,
                sprite: Sprite::Plain,
            })
            .map(|asset| asset.figure.pose)
    };
    assert_eq!(
        shown(key(Body::Upright, air, Aim::DownForward)),
        Some(key(Body::Upright, air, Aim::Down))
    );
    assert_eq!(
        shown(key(Body::Crouched, ground, Aim::Down)),
        Some(key(Body::Crouched, ground, Aim::DownForward))
    );
    assert_eq!(shown(key(Body::Upright, ground, Aim::Down)), None);
}

#[test]
fn the_selected_sprite_picks_the_art_of_one_pose() {
    let pose = key(Body::Upright, Action::Spinning, Aim::Forward);
    let assets = assets(Vec::from([
        asset(pose, Sprite::Plain),
        asset(pose, Sprite::ScrewAttack),
    ]));
    for sprite in [Sprite::Plain, Sprite::ScrewAttack] {
        let figure = Figure { pose, sprite };
        assert_eq!(assets.clip(figure).unwrap().figure, figure);
    }
    assert_eq!(
        assets.clip(Figure {
            pose,
            sprite: Sprite::SpaceJump
        }),
        None
    );
}

#[test]
fn samus_strip_content_round_trips_and_refuses_invalid_tiles() {
    use crate::assets::art::Tile;

    let tiles = TileSheet(Vec::from([Tile(std::array::repeat(std::array::repeat(
        15,
    )))]));
    let upload = TileUpload {
        first: TileStrip::new(tiles).unwrap(),
        second: None,
    };
    let bytes = canonical::try_to_bytes(&upload).unwrap();
    assert_eq!(canonical::from_bytes::<TileUpload>(&bytes), Ok(upload));
    for sample in [
        TileSheet::default(),
        TileSheet(Vec::from_iter(std::iter::repeat_n(Tile::default(), 9))),
        TileSheet(Vec::from([Tile(std::array::repeat(std::array::repeat(
            16,
        )))])),
    ] {
        let encoded_tiles = canonical::try_to_bytes(&sample).unwrap();
        assert_eq!(TileStrip::new(sample), None);
        assert_eq!(
            canonical::from_bytes::<TileStrip>(&encoded_tiles),
            Err(canonical::DecodeError::Refused),
        );
    }
}

fn cartridge_rows() -> Vec<PoseContent> {
    Vec::from_iter(map::MAP.into_iter().map(|entry| PoseContent {
        pose: entry.key,
        radius: types::Pair {
            x: types::Px::default(),
            y: types::Px::default(),
        },
        cannon_heading: None,
    }))
}

fn with_moved_radius(rows: &[PoseContent], pose: Pose) -> Vec<PoseContent> {
    let same_pose = rows.iter().rposition(|row| row.pose == pose).unwrap();
    assert_ne!(same_pose, 0);
    rows.iter()
        .enumerate()
        .map(|(place, &row)| moved_at(place, same_pose, row))
        .collect()
}

fn moved_at(place: usize, moved: usize, row: PoseContent) -> PoseContent {
    let radius = row.radius;
    if place == moved {
        PoseContent {
            radius: types::Pair {
                x: core::num::Wrapping(1),
                ..radius
            },
            ..row
        }
    } else {
        row
    }
}

#[test]
fn the_movement_index_requires_every_pose_and_checks_shared_sprite_rows() {
    let rows = cartridge_rows();
    let poses = MovementPoses::new(rows.clone()).unwrap();
    assert_eq!(poses.require_cartridge_poses(), Ok(()));
    assert_eq!(
        canonical::try_to_bytes(&poses).unwrap(),
        canonical::try_to_bytes(&rows).unwrap(),
    );

    let first = rows.first().copied().expect("a first pose row");
    let second = rows.get(1).copied().expect("a second pose row");
    let duplicate = rows.iter().skip(1).copied().chain([second]).collect();
    assert_eq!(
        MovementPoses::new(duplicate),
        Err(PoseContentFault::Conflicting(second.pose))
    );

    assert_eq!(
        MovementPoses::new(with_moved_radius(&rows, first.pose)),
        Err(PoseContentFault::Conflicting(first.pose))
    );
    let missing = rows
        .into_iter()
        .filter(|row| row.pose != first.pose)
        .collect();
    assert_eq!(
        MovementPoses::new(missing)
            .unwrap()
            .require_cartridge_poses(),
        Err(PoseContentFault::Missing(first.pose))
    );
}

#[test]
fn movement_uses_the_pose_entry_before_its_display_alias() {
    use core::num::Wrapping;

    let pose = key(Body::Upright, Action::Turning(Turn::Fall), Aim::DownForward);
    let alias = Pose {
        aim: Aim::Down,
        ..pose
    };
    let at = |selected_pose, height| PoseContent {
        pose: selected_pose,
        radius: types::Pair {
            x: Wrapping(5),
            y: Wrapping(height),
        },
        cannon_heading: None,
    };
    let display = at(alias, 20);
    let exact = at(pose, 21);
    let both = MovementPoses::new(Vec::from([display, exact])).unwrap();
    assert_eq!(both.get(pose), Some(&exact));
    let only_alias = MovementPoses::new(Vec::from([display])).unwrap();
    assert_eq!(only_alias.get(pose), Some(&display));
}

#[test]
fn pose_art_admission_rejects_duplicate_figure_and_id_rows() {
    let clip = asset(
        key(Body::Upright, Action::Still, Aim::Forward),
        Sprite::Plain,
    );
    let other = Unkeyed {
        id: PoseId(0x0D),
        frames: Vec::new(),
    };
    let put =
        |clips, unkeyed| SamusAssets::new(SpriteSheet::default(), clips, unkeyed, Chest::default());
    let admitted = put(Vec::from([clip.clone()]), Vec::from([other.clone()])).unwrap();
    let wire = canonical::try_to_bytes(&admitted).unwrap();
    assert_eq!(canonical::from_bytes::<SamusAssets>(&wire), Ok(admitted));
    assert_eq!(
        put(Vec::from([clip.clone(), clip]), Vec::from([other.clone()])).err(),
        Some(crate::assets::ContentRowError::DuplicatePoseArt)
    );
    assert_eq!(
        put(Vec::new(), Vec::from([other.clone(), other])).err(),
        Some(crate::assets::ContentRowError::DuplicateUnkeyedPose)
    );
}

#[test]
fn suit_rows_restore_each_suits_colours() {
    use crate::assets::art::RowColours;
    use palettes::SamusPalettes;

    let row = |colour| RowColours(std::array::repeat(render::Colour::from_channels(colour)));
    let [power, varia, gravity, hurt, cinematic_grey] =
        [[1, 2, 3], [4, 5, 6], [7, 8, 9], [3, 6, 9], [2, 4, 6]].map(row);
    let current = SamusPalettes {
        suits: enum_map::EnumMap::from_array([power, varia, gravity]),
        hurt,
        cinematic_grey,
        beams: Vec::new(),
    };
    let bytes = canonical::try_to_bytes(&current).unwrap();
    assert_eq!(canonical::from_bytes::<SamusPalettes>(&bytes), Ok(current));
}

#[derive(Clone, Copy, serde::Serialize)]
enum LegacySize {
    Small,
    Large,
}

#[derive(serde::Serialize)]
struct LegacyStyle {
    tile: u16,
    palette: u8,
    size: LegacySize,
    priority: u8,
    flip: types::Flip,
}

#[derive(serde::Serialize)]
struct LegacyBodyPiece {
    position: types::Pair<i32>,
    style: LegacyStyle,
}

const fn legacy_body_piece(size: LegacySize, palette: u8) -> LegacyBodyPiece {
    LegacyBodyPiece {
        position: types::Pair { x: -7, y: 19 },
        style: LegacyStyle {
            tile: 259,
            palette,
            size,
            priority: 3,
            flip: types::Flip::Down,
        },
    }
}

#[test]
fn samus_body_art_load_preserves_legacy_encoding_and_checks_palette() {
    use player::appearance::BodyPiece;
    use render::sprite::SpriteSize;

    for size in [LegacySize::Small, LegacySize::Large] {
        let expected = match size {
            LegacySize::Small => SpriteSize::Small,
            LegacySize::Large => SpriteSize::Large,
        };
        let encoded = canonical::try_to_bytes(&legacy_body_piece(size, 7)).unwrap();
        let loaded: BodyPiece = canonical::from_bytes(&encoded).unwrap();
        assert_eq!(loaded.style.size, expected);
        assert_eq!(loaded.style.colour_row.get(), 7);
        assert_eq!(canonical::try_to_bytes(&loaded).unwrap(), encoded);

        let invalid = canonical::try_to_bytes(&legacy_body_piece(size, 8)).unwrap();
        assert_eq!(
            canonical::from_bytes::<BodyPiece>(&invalid),
            Err(canonical::DecodeError::Refused),
        );
    }
}

#[derive(serde::Serialize)]
struct LegacyChestPiece {
    left: i32,
    up: i32,
    tile: u16,
    palette: u8,
    priority: u8,
    flip: types::Flip,
}

const fn legacy_chest_piece(palette: u8) -> LegacyChestPiece {
    LegacyChestPiece {
        left: -5,
        up: 12,
        tile: 261,
        palette,
        priority: 2,
        flip: types::Flip::Across,
    }
}

#[test]
fn samus_chest_art_load_preserves_legacy_encoding_and_checks_palette() {
    use player::appearance::ChestPiece;
    use render::sprite::SpriteSize;

    let encoded = canonical::try_to_bytes(&legacy_chest_piece(7)).unwrap();
    let chest: ChestPiece = canonical::from_bytes(&encoded).unwrap();
    assert_eq!(chest.look().size, SpriteSize::Small);
    assert_eq!(chest.look().colour_row.get(), 7);
    assert_eq!(canonical::try_to_bytes(&chest).unwrap(), encoded);

    let invalid = canonical::try_to_bytes(&legacy_chest_piece(8)).unwrap();
    assert_eq!(
        canonical::from_bytes::<ChestPiece>(&invalid),
        Err(canonical::DecodeError::Refused),
    );
}
