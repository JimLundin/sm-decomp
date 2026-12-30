use crate::discovery::state::{
    DiscoveryState, DropletStage, FlyingFragment, Hatchling, MOST_DROPLETS, MOST_FRAGMENTS,
    PieceId, Pulse, SlimeDroplet, whole_point,
};
use render::sprite::{SpriteColours, SpriteDrawRequest};
use render::{ActorOwner, ActorSet, ColourOwner, OwnerSets, SpriteSet};
use types::Pair;

use crate::discovery::scene::{DiscoveryScene, SpriteRef};
use crate::discovery::{egg, pulse};

const DRAWING_GROUPS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Publication {
    Unpublished,
    Empty,
    Visible {
        scroll: Pair<i32>,
        groups: [PictureGroup; DRAWING_GROUPS],
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureGroup {
    Encounter(Vec<DiscoveryDrawing>),
    Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Shell,
    Baby,
    Fragment(PieceId),
    Droplet(PieceId),
}

const CARET: usize = 0;
const SHELL: usize = 1;
const BABY: usize = 2;
const FIRST_FRAGMENT: usize = 3;
const FIRST_DROPLET: usize = FIRST_FRAGMENT.strict_add(MOST_FRAGMENTS);
const OWNER_COUNT: usize = FIRST_DROPLET.strict_add(MOST_DROPLETS);

impl Figure {
    #[must_use]
    pub fn colour_owner(self) -> Option<ActorOwner> {
        let slot = match self {
            Self::Shell => SHELL,
            Self::Baby => BABY,
            Self::Fragment(PieceId(id)) => FIRST_FRAGMENT.strict_add(usize::from(id)),
            Self::Droplet(PieceId(id)) => FIRST_DROPLET.strict_add(usize::from(id)),
        };
        u16::try_from(slot).ok().map(ActorOwner)
    }
}

pub struct DiscoveryColours {
    pub sets: OwnerSets,
}

impl DiscoveryColours {
    pub const CARET_OWNER: ColourOwner = ColourOwner::Actor(ActorOwner(0));

    #[must_use]
    pub fn new(room: &OwnerSets, caret: SpriteSet) -> Option<Self> {
        let mut scene = [None; OWNER_COUNT];
        *scene.get_mut(CARET)? = Some(ActorSet::Sprite(caret));
        let actors_by_number = scene
            .into_iter()
            .chain(room.actors_by_number.iter().copied())
            .collect();
        Some(Self {
            sets: OwnerSets {
                actors_by_number,
                ..room.clone()
            },
        })
    }

    pub fn assign(&mut self, ActorOwner(slot): ActorOwner, set: SpriteSet) -> Option<ColourOwner> {
        let index = usize::from(slot);
        let entry = self
            .sets
            .actors_by_number
            .get_mut(..OWNER_COUNT)?
            .get_mut(index)?;
        if entry.replace(ActorSet::Sprite(set)).is_some() {
            return None;
        }
        Some(ColourOwner::Actor(ActorOwner(slot)))
    }

    fn room_owner(owner: ColourOwner) -> Option<ColourOwner> {
        match owner {
            ColourOwner::Actor(ActorOwner(id)) => {
                let offset = u16::try_from(OWNER_COUNT).ok()?;
                Some(ColourOwner::Actor(ActorOwner(id.checked_add(offset)?)))
            }
            ColourOwner::Tiles
            | ColourOwner::Beam
            | ColourOwner::Suit
            | ColourOwner::Flashing
            | ColourOwner::Common => Some(owner),
        }
    }

    #[must_use]
    pub fn room_request(request: SpriteDrawRequest) -> Option<SpriteDrawRequest> {
        let colours = match request.colours {
            SpriteColours::Own => SpriteColours::Own,
            SpriteColours::Owner(owner) => SpriteColours::Owner(Self::room_owner(owner)?),
            SpriteColours::JoinedOwner(owner) => {
                SpriteColours::JoinedOwner(Self::room_owner(owner)?)
            }
        };
        Some(SpriteDrawRequest { colours, ..request })
    }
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
