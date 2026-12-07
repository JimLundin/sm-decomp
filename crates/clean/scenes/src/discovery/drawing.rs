use crate::discovery::state::{
    DiscoveryState, DropletStage, Hatchling, PieceId, Pulse, RoomPointParts,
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
pub fn drawings(state: &DiscoveryState, scene: &DiscoveryScene) -> Vec<DiscoveryDrawing> {
    let unseen = matches!(
        state.baby,
        Some(Hatchling {
            pulse: Pulse::Unseen,
            ..
        })
    );
    let shell = egg::picture(state.egg, &scene.shell)
        .filter(|_| !unseen)
        .map(|sprite| DiscoveryDrawing {
            figure: Figure::Shell,
            sprite,
            anchor: scene.home.whole(),
        });
    let baby = state.baby.and_then(|baby| {
        pulse::picture(baby.pulse, &scene.baby).map(|sprite| DiscoveryDrawing {
            figure: Figure::Baby,
            sprite,
            anchor: baby.place.whole(),
        })
    });
    let fragments = state.fragments.as_slice().iter().filter_map(|fragment| {
        let content = scene.fragments.get(usize::from(fragment.identity.0))?;
        Some(DiscoveryDrawing {
            figure: Figure::Fragment(fragment.identity),
            sprite: content.sprite,
            anchor: fragment.place.whole(),
        })
    });
    let droplets = state.droplets.as_slice().iter().filter_map(|droplet| {
        let sprite = match droplet.stage {
            DropletStage::Falling { .. } => {
                scene.droplets.get(usize::from(droplet.identity.0))?.sprite
            }
            DropletStage::Splashing { age } => scene.splash.picture_at(age)?,
        };
        Some(DiscoveryDrawing {
            figure: Figure::Droplet(droplet.identity),
            sprite,
            anchor: droplet.place.whole(),
        })
    });
    shell
        .into_iter()
        .chain(baby)
        .chain(fragments)
        .chain(droplets)
        .collect()
}
