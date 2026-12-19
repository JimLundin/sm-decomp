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
    SamusAssets {
        sheet: SpriteSheet::default(),
        clips,
        unkeyed: Vec::new(),
        upload_sources: Vec::new(),
        chest: Chest {
            left: 0,
            up: 0,
            attributes: SpriteAttributes::from_word(0),
        },
    }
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
