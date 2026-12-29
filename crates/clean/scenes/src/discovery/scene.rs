use serde::{Deserialize, Serialize};

use crate::discovery::state::{
    DiscoveryState, MOST_DROPLETS, MOST_FRAGMENTS, Offset, PieceId, RoomPoint,
};
use sound::EffectOffer;
use std::collections::BTreeSet;
use types::program::clip::Clip;
use types::program::{Program, Step};

pub type PictureShow = Program<Clip<SpriteRef>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteRef {
    pub drawing: DrawingRef,
    pub palette: PaletteRef,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Track {
    leading: Vec<Offset>,
    last: Offset,
}

impl Track {
    #[must_use]
    pub fn new(mut steps: Vec<Offset>) -> Option<Self> {
        let last = steps.pop()?;
        Some(Self {
            leading: steps,
            last,
        })
    }

    #[must_use]
    pub fn at(&self, step: u16) -> Option<Offset> {
        let index = usize::from(step);
        if index == self.leading.len() {
            Some(self.last)
        } else {
            self.leading.get(index).copied()
        }
    }

    #[must_use]
    pub fn offset_at(&self, step: u16) -> Offset {
        self.at(step).unwrap_or(self.last)
    }

    fn can_run_out(&self) -> bool {
        self.leading.len() < usize::from(u16::MAX)
    }

    fn is_repeatable_descent(&self) -> bool {
        let Offset(last) = self.last;
        u16::try_from(self.leading.len()).is_ok() && last > 0
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct FragmentContent {
    pub sprite: SpriteRef,
    pub anchor: RoomPoint,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct DropletContent {
    pub sprite: SpriteRef,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ShellPictures {
    pub closed: SpriteRef,
    pub hatch: PictureShow,
    pub spent: SpriteRef,
    pub scatter_at: u16,
    pub release_at: u16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct DiscoveryScene {
    pub home: RoomPoint,
    pub shell: ShellPictures,
    pub baby: PictureShow,
    pub fragments: Vec<FragmentContent>,
    pub droplets: Vec<DropletContent>,
    pub splash: PictureShow,
    pub hatch_sound: EffectOffer,
    pub cry_sound: EffectOffer,
}

fn has_valid_ids(ids: &[PieceId], limit: usize) -> bool {
    let distinct: BTreeSet<u8> = ids.iter().map(|&PieceId(id)| id).collect();
    distinct.len() == ids.len() && ids.iter().all(|&PieceId(id)| usize::from(id) < limit)
}

impl DiscoveryScene {
    #[must_use]
    pub fn can_accept_state(&self, state: &DiscoveryState) -> bool {
        has_valid_ids(
            &state
                .fragments
                .as_slice()
                .iter()
                .map(|part| part.identity)
                .collect::<Vec<PieceId>>(),
            self.fragments.len().min(MOST_FRAGMENTS),
        ) && has_valid_ids(
            &state
                .droplets
                .as_slice()
                .iter()
                .map(|part| part.identity)
                .collect::<Vec<PieceId>>(),
            self.droplets.len().min(MOST_DROPLETS),
        )
    }

    pub fn validate_production(&self) -> Result<(), ProductionRefusal> {
        if self.fragments.len() != MOST_FRAGMENTS {
            return Err(ProductionRefusal::FragmentCount);
        }
        if !self.shell.has_reachable_markers() {
            return Err(ProductionRefusal::HatchMarker);
        }
        if self.fragments.iter().any(|part| !part.track.can_run_out()) {
            return Err(ProductionRefusal::FragmentTrack);
        }
        if self
            .droplets
            .iter()
            .any(|part| !part.track.is_repeatable_descent())
        {
            Err(ProductionRefusal::DropletDescent)
        } else if self.droplets.len() > MOST_DROPLETS {
            Err(ProductionRefusal::DropletCount)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionRefusal {
    FragmentCount,
    HatchMarker,
    FragmentTrack,
    DropletDescent,
    DropletCount,
}

impl core::fmt::Display for ProductionRefusal {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::FragmentCount => "discovery fragment count",
            Self::HatchMarker => "discovery hatch marker",
            Self::FragmentTrack => "discovery fragment track",
            Self::DropletDescent => "discovery droplet descent",
            Self::DropletCount => "production discovery exceeds the supported droplet count",
        })
    }
}

fn is_ended_show(steps: &[Step<Clip<SpriteRef>>]) -> bool {
    matches!(steps.last(), Some(Step::End))
        && steps
            .iter()
            .rev()
            .skip(1)
            .all(|step| matches!(step, Step::Show { .. }))
}

impl ShellPictures {
    fn has_reachable_markers(&self) -> bool {
        let latest = self.scatter_at.max(self.release_at);
        is_ended_show(self.hatch.steps()) && crate::clip::at_age(&self.hatch, latest).is_some()
    }
}
