use crate::discovery::state::{
    DiscoveryState, DropletStage, FlyingFragment, Hatchling, PieceId, Pulse, SlimeDroplet,
    whole_point,
};
use types::Pair;

use crate::discovery::scene::{DiscoveryScene, SpriteRef};
use crate::discovery::{egg, pulse};

const DRAWING_GROUPS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Publication<F> {
    Unpublished,
    Empty,
    Visible {
        scroll: Pair<i32>,
        groups: [PictureGroup<F>; DRAWING_GROUPS],
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureGroup<F> {
    Encounter(Vec<DiscoveryDrawing>),
    Room(F),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Shell,
    Baby,
    Fragment(PieceId),
    Droplet(PieceId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveryDrawing {
    pub figure: Figure,
    pub sprite: SpriteRef,
    pub anchor: Pair<i32>,
}

impl DiscoveryDrawing {
    #[must_use]
    pub const fn on_screen(&self, scroll: Pair<i32>) -> Pair<i32> {
        Pair {
            x: self.anchor.x.wrapping_sub(scroll.x),
            y: self.anchor.y.wrapping_sub(scroll.y),
        }
    }
}

#[must_use]
pub(crate) fn drawings(state: &DiscoveryState, scene: &DiscoveryScene) -> Vec<DiscoveryDrawing> {
    let shell = match state.baby {
        Some(Hatchling {
            pulse: Pulse::Unseen,
            ..
        }) => None,
        _ => egg::picture(state.egg, &scene.shell).map(|sprite| DiscoveryDrawing {
            figure: Figure::Shell,
            sprite,
            anchor: whole_point(scene.home),
        }),
    };
    let baby = state.baby.and_then(|baby| baby_drawing(baby, scene));
    let fragments = state
        .fragments
        .as_slice()
        .iter()
        .filter_map(|fragment| fragment_drawing(fragment, scene));
    let droplets = state
        .droplets
        .as_slice()
        .iter()
        .filter_map(|droplet| droplet_drawing(droplet, scene));
    shell
        .into_iter()
        .chain(baby)
        .chain(fragments)
        .chain(droplets)
        .collect()
}

fn baby_drawing(baby: Hatchling, scene: &DiscoveryScene) -> Option<DiscoveryDrawing> {
    pulse::picture(baby.pulse, &scene.baby).map(|sprite| DiscoveryDrawing {
        figure: Figure::Baby,
        sprite,
        anchor: whole_point(baby.place),
    })
}

fn fragment_drawing(fragment: &FlyingFragment, scene: &DiscoveryScene) -> Option<DiscoveryDrawing> {
    let content = fragment.fragment_content(&scene.fragments)?;
    Some(DiscoveryDrawing {
        figure: Figure::Fragment(fragment.identity),
        sprite: content.sprite,
        anchor: whole_point(fragment.place),
    })
}

fn droplet_drawing(droplet: &SlimeDroplet, scene: &DiscoveryScene) -> Option<DiscoveryDrawing> {
    let sprite = match droplet.stage {
        DropletStage::Falling { .. } => scene.droplet_content(droplet)?.sprite,
        DropletStage::Splashing { show } => scene.splash.showing(show).copied()?,
    };
    Some(DiscoveryDrawing {
        figure: Figure::Droplet(droplet.identity),
        sprite,
        anchor: whole_point(droplet.place),
    })
}
