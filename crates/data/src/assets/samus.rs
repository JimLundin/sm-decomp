//! Samus's sprite sheet and animation clips, a clip for each pose as the player sees it.
//!
//! Each frame draws sprites of the sheet: her top and bottom
//! halves, placed from her position, and the graphics they upload (docs/architecture/assets.md).

pub mod body;
pub mod key;
pub mod map;
pub mod palettes;

use crate::dma::BusAddress;
use crate::pose::PoseId;
use crate::spritemap::{SpriteAttributes, Spritemap};
use core::num::NonZeroU16;
use key::{Dress, Pose, Worn, shown_as};
use serde::{Deserialize, Serialize};

/// A sprite list in [`SamusAssets`]'s pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpriteId(pub u16);

/// A tile upload in [`SamusAssets`]'s pool.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct TilesId(pub u16);

/// The graphics a frame's half uploads before it is drawn: two parts, each to its own place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileUpload {
    /// The first part's bytes.
    pub first: Vec<u8>,
    /// The second part's bytes.
    pub second: Vec<u8>,
}

/// What a frame uploads: its top half's graphics and, when it has them, its bottom half's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameTiles {
    /// The top half's.
    pub top: TilesId,
    /// The bottom half's.
    pub bottom: Option<TilesId>,
}

/// One frame of a pose's animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Frame {
    /// Her top half's sprites, drawn first; `None` draws nothing.
    pub top: Option<SpriteId>,
    /// Her bottom half's sprites, when the frame draws that half.
    pub bottom: Option<SpriteId>,
    /// Whether the chest sprite is drawn before the bottom half.
    pub chest: bool,
    /// Pixels the sprites' origin sits below her position (negative is above).
    pub origin_y: i16,
    /// The graphics it uploads; `None` uploads nothing.
    pub tiles: Option<FrameTiles>,
}

/// A frame of a clip, by its place in the clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameNumber(pub u16);

/// A pose's picture sequence, shown in a dress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoseArt<Shown = Frame> {
    /// The pose it shows.
    pub key: Pose,
    /// The dress variant it is.
    pub worn: Worn,
    /// Its frames, in order; the animation's frame number indexes them.
    pub frames: Vec<Shown>,
}

/// The single sprite her first suit's facing-the-screen pose adds before her bottom half.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Chest {
    /// Pixels left of her position.
    pub left: u16,
    /// Pixels above her position.
    pub up: u16,
    /// Its tile and attributes.
    pub attributes: SpriteAttributes,
}

/// The four wall-jump dust looks and their display durations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallJumpDustArt {
    /// The sprite attributes in playback order.
    pub looks: [SpriteAttributes; 4],
    /// Drawing visits spent on each look.
    pub visits: [NonZeroU16; 4],
}

/// Her sprite sheet: every sprite list and every graphics upload, once, for the clips to
/// name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpriteSheet {
    /// The sprite lists, each sprite with its offset, size, tile, palette, priority and flips.
    pub sprites: Vec<Spritemap>,
    /// The graphics uploads.
    pub uploads: Vec<TileUpload>,
}

impl SpriteSheet {
    /// The sprite list `id` names.
    #[must_use]
    pub fn sprite(&self, id: SpriteId) -> Option<&Spritemap> {
        self.sprites.get(usize::from(id.0))
    }

    /// The upload `id` names.
    #[must_use]
    pub fn upload(&self, id: TilesId) -> Option<&TileUpload> {
        self.uploads.get(usize::from(id.0))
    }
}

/// The frames of a pose outside her domain (shinespark, grapple, knockback, drained, the
/// elevator's), by the original's pose id until that pose's domain gives it a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unkeyed {
    /// The original's pose.
    pub id: PoseId,
    /// Its frames, as a clip's.
    pub frames: Vec<Frame>,
}

/// Samus's sprite sheet and animation clips.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SamusAssets<Shown = Frame> {
    /// The sheet the clips draw from.
    pub sheet: SpriteSheet,
    /// One clip per pose and dress that has its own sprites.
    pub clips: Vec<PoseArt<Shown>>,
    /// The poses outside her domain.
    pub unkeyed: Vec<Unkeyed>,
    /// The DMA source for each upload in the sheet, in `TilesId` order.
    pub upload_sources: Vec<BusAddress>,
    /// The chest sprite.
    pub chest: Chest,
}

impl<Shown> SamusAssets<Shown> {
    /// The clip that shows `key` in `dress`, by its nearest pose's where it has none of its
    /// own; `None` for a pose no sprite shows.
    #[must_use]
    pub fn clip(&self, key: Pose, dress: Dress) -> Option<&PoseArt<Shown>> {
        self.clips.get(self.clip_index(key, dress)?)
    }

    /// The place in [`Self::clips`] of the clip [`Self::clip`] gives.
    #[must_use]
    pub fn clip_index(&self, key: Pose, dress: Dress) -> Option<usize> {
        let shown = shown_as(key);
        self.clips
            .iter()
            .position(|clip| clip.key == shown && clip.worn.holds(dress))
    }

    /// The frames of `id`, a pose outside her domain.
    #[must_use]
    pub fn unkeyed(&self, id: PoseId) -> Option<&Unkeyed> {
        self.unkeyed.iter().find(|pose| pose.id == id)
    }
}

#[cfg(test)]
mod tests;
