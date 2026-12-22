use super::*;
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
    let assets = assets(vec![
        asset(pose, Sprite::Plain),
        asset(pose, Sprite::ScrewAttack),
    ]);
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

    let tiles = TileSheet(vec![Tile([[15; 8]; 8])]);
    let upload = TileUpload {
        first: TileStrip::new(tiles).unwrap(),
        second: None,
    };
    let bytes = canonical::try_to_bytes(&upload).unwrap();
    assert_eq!(canonical::from_bytes::<TileUpload>(&bytes), Ok(upload));
    for sample in [
        TileSheet::default(),
        TileSheet(vec![Tile::default(); 9]),
        TileSheet(vec![Tile([[16; 8]; 8])]),
    ] {
        let encoded_tiles = canonical::try_to_bytes(&sample).unwrap();
        assert!(TileStrip::new(sample).is_none());
        assert!(canonical::from_bytes::<TileStrip>(&encoded_tiles).is_err());
    }
}

#[test]
fn the_movement_index_requires_every_pose_and_checks_shared_sprite_rows() {
    let rows: Vec<_> = map::MAP
        .into_iter()
        .map(|entry| PoseContent {
            pose: entry.key,
            radius: types::Pair {
                x: types::Px::default(),
                y: types::Px::default(),
            },
            cannon_heading: None,
        })
        .collect();
    let poses = MovementPoses::new(rows.clone()).unwrap();
    assert_eq!(poses.require_cartridge_poses(), Ok(()));
    assert_eq!(
        canonical::try_to_bytes(&poses).unwrap(),
        canonical::try_to_bytes(&rows).unwrap(),
    );

    let first = rows[0];
    let second = rows[1];
    let duplicate = rows.iter().skip(1).copied().chain([second]).collect();
    assert_eq!(
        MovementPoses::new(duplicate),
        Err(PoseContentFault::Conflicting(second.pose))
    );

    let mut conflicting = rows.clone();
    let same_pose = conflicting
        .iter()
        .rposition(|row| row.pose == first.pose)
        .unwrap();
    assert_ne!(same_pose, 0);
    conflicting[same_pose].radius.x = core::num::Wrapping(1);
    assert_eq!(
        MovementPoses::new(conflicting),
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
    let both = MovementPoses::new(vec![display, exact]).unwrap();
    assert_eq!(both.get(pose), Some(&exact));
    let only_alias = MovementPoses::new(vec![display]).unwrap();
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
    let admitted = put(vec![clip.clone()], vec![other.clone()]).unwrap();
    let wire = canonical::try_to_bytes(&admitted).unwrap();
    assert_eq!(canonical::from_bytes::<SamusAssets>(&wire), Ok(admitted));
    assert!(put(vec![clip.clone(), clip], vec![other.clone()]).is_err());
    assert!(put(Vec::new(), vec![other.clone(), other]).is_err());
}

#[test]
fn suit_rows_keep_the_three_legacy_palette_fields_in_order() {
    use crate::assets::art::RowColours;
    use enum_map::enum_map;
    use palettes::SamusPalettes;
    use types::suit::Suit;

    #[derive(serde::Serialize)]
    struct SuitRows {
        power: RowColours,
        varia: RowColours,
        gravity: RowColours,
    }

    #[derive(serde::Serialize)]
    struct Palettes {
        suits: SuitRows,
        hurt: RowColours,
        cinematic_grey: RowColours,
        beams: Vec<palettes::BeamPalette>,
    }

    let row = |colour| RowColours([render::Colour::from_channels(colour); render::ROW_COLOURS]);
    let [power, varia, gravity, hurt, cinematic_grey] =
        [[1, 2, 3], [4, 5, 6], [7, 8, 9], [3, 6, 9], [2, 4, 6]].map(row);
    let current = SamusPalettes {
        suits: enum_map! { Suit::Power => power, Suit::Varia => varia, Suit::Gravity => gravity },
        hurt,
        cinematic_grey,
        beams: Vec::new(),
    };
    let legacy = Palettes {
        suits: SuitRows {
            power,
            varia,
            gravity,
        },
        hurt,
        cinematic_grey,
        beams: Vec::new(),
    };
    let bytes = canonical::try_to_bytes(&legacy).unwrap();
    assert_eq!(canonical::try_to_bytes(&current).unwrap(), bytes);
    assert_eq!(canonical::from_bytes::<SamusPalettes>(&bytes), Ok(current));
}
