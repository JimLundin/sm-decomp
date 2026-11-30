use types::Pair;
use types::discovery::{DiscoveryState, DropletStage, Hatchling, PieceId, Pulse};

use crate::room::RoomFigure;
use crate::scene::{DiscoveryScene, SpriteRef};
use crate::{egg, pulse};

const DRAWING_GROUPS: usize = 2;

/// The result of picture publication for this cut, not a saved picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Publication {
    /// The cut did not finish; it produced no new picture.
    Unpublished,
    /// A finished cut whose picture omits both drawing groups.
    Empty,
    /// Ordered room-space drawings and the scroll to subtract from their anchors.
    Visible {
        scroll: Pair<i32>,
        groups: [PictureGroup; DRAWING_GROUPS],
    },
}

/// Drawings are in foreground order both within and between groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureGroup {
    Encounter(Vec<Drawing>),
    Room(Vec<RoomFigure>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Shell,
    Baby,
    Fragment(PieceId),
    Droplet(PieceId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub figure: Figure,
    pub sprite: SpriteRef,
    pub anchor: Pair<i32>,
}

impl Drawing {
    #[must_use]
    pub const fn on_screen(&self, scroll: Pair<i32>) -> Pair<i32> {
        Pair {
            x: self.anchor.x.wrapping_sub(scroll.x),
            y: self.anchor.y.wrapping_sub(scroll.y),
        }
    }
}

#[must_use]
pub fn drawings(state: &DiscoveryState, scene: &DiscoveryScene) -> Vec<Drawing> {
    let unseen = matches!(
        state.baby,
        Some(Hatchling {
            pulse: Pulse::Unseen,
            ..
        })
    );
    let shell = egg::picture(state.egg, &scene.shell)
        .filter(|_| !unseen)
        .map(|sprite| Drawing {
            figure: Figure::Shell,
            sprite,
            anchor: scene.home.whole(),
        });
    let baby = state.baby.and_then(|baby| {
        pulse::picture(baby.pulse, &scene.baby).map(|sprite| Drawing {
            figure: Figure::Baby,
            sprite,
            anchor: baby.place.whole(),
        })
    });
    let fragments = state.fragments.as_slice().iter().filter_map(|fragment| {
        let content = scene.fragments.get(usize::from(fragment.identity.0))?;
        Some(Drawing {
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
        Some(Drawing {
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
