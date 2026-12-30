use enum_map::EnumMap;
use player::appearance::{AppearanceContent, Clip, Figure, FigureClip, Paces, PulseColours};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use render::RowColours;
use types::Facing;

pub(crate) struct Clips {
    paces: Paces,
    figures: Vec<FigureClip>,
    colours: PulseColours,
}

const BODIES: [Body; 4] = [Body::Upright, Body::Crouched, Body::Ball, Body::SpringBall];

const ACTIONS: [Action; 22] = [
    Action::AgainstWall,
    Action::Crouching,
    Action::Falling,
    Action::Jumping,
    Action::Landing(LandedFrom::Jump),
    Action::Landing(LandedFrom::Spin),
    Action::Leaping,
    Action::Moonwalking,
    Action::Morphing,
    Action::Recoiling,
    Action::Rolling,
    Action::Running,
    Action::Spinning,
    Action::StandingUp,
    Action::Still,
    Action::TakingOff,
    Action::Turning(Turn::Fall),
    Action::Turning(Turn::Ground),
    Action::Turning(Turn::Jump),
    Action::Turning(Turn::MoonwalkJump),
    Action::Unmorphing,
    Action::WallJumping,
];

const FACINGS: [Facing; 3] = [Facing::Left, Facing::Right, Facing::Screen];

const AIMS: [Aim; 5] = [
    Aim::Forward,
    Aim::Up,
    Aim::UpForward,
    Aim::DownForward,
    Aim::Down,
];

const GUNS: [Gun; 2] = [Gun::Drawn, Gun::Stowed];

const LEGS: [Legs; 2] = [Legs::Striding, Legs::Together];

const SPRITES: [Sprite; 4] = [
    Sprite::Plain,
    Sprite::ScrewAttack,
    Sprite::SpaceJump,
    Sprite::OtherSuit,
];

const ANY_POSE: Pose = Pose {
    body: Body::Upright,
    action: Action::Still,
    facing: Facing::Right,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

fn every_pose() -> impl Iterator<Item = Pose> {
    BODIES
        .map(|body| Pose { body, ..ANY_POSE })
        .into_iter()
        .flat_map(|pose| ACTIONS.map(|action| Pose { action, ..pose }))
        .flat_map(|pose| FACINGS.map(|facing| Pose { facing, ..pose }))
        .flat_map(|pose| AIMS.map(|aim| Pose { aim, ..pose }))
        .flat_map(|pose| GUNS.map(|gun| Pose { gun, ..pose }))
        .flat_map(|pose| LEGS.map(|legs| Pose { legs, ..pose }))
}

fn every_figure(clip: &Clip) -> Vec<FigureClip> {
    every_pose()
        .flat_map(|pose| {
            SPRITES.map(|sprite| FigureClip {
                figure: Figure { pose, sprite },
                clip: clip.clone(),
            })
        })
        .collect()
}

impl Clips {
    pub(crate) fn new(clip: Option<&Clip>, paces: Paces) -> Self {
        let black = RowColours::BLACK;
        Self {
            figures: clip.map(every_figure).unwrap_or_default(),
            paces,
            colours: PulseColours {
                hurt: black,
                suits: EnumMap::from_array([black, black, black]),
                cinematic_grey: black,
            },
        }
    }

    pub(crate) fn view(&self) -> AppearanceContent<'_> {
        AppearanceContent {
            clips: &self.figures,
            paces: &self.paces,
            pulse_colours: &self.colours,
        }
    }
}
