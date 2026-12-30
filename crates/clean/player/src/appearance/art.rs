use render::SpriteSet;
use render::sprite::{SpriteLook, SpritePicture, SpritePriority, SpriteSize};
use types::{Flip, Pair};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtDisplacement(pub i32);

#[derive(serde::Serialize, serde::Deserialize)]
enum AssetSize {
    Small,
    Large,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AssetLook {
    tile: SpritePicture,
    palette: SpriteSet,
    size: AssetSize,
    priority: SpritePriority,
    flip: Flip,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AssetBodyObject<P> {
    position: P,
    style: AssetLook,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "AssetBodyObject<P>", into = "AssetBodyObject<P>")]
pub struct BodyObject<P: Clone> {
    pub position: P,
    pub style: SpriteLook,
}

impl<P: Clone> From<AssetBodyObject<P>> for BodyObject<P> {
    fn from(asset: AssetBodyObject<P>) -> Self {
        let AssetLook {
            tile,
            palette,
            size,
            priority,
            flip,
        } = asset.style;
        Self {
            position: asset.position,
            style: SpriteLook {
                picture: tile,
                colour_row: palette,
                size: match size {
                    AssetSize::Small => SpriteSize::Small,
                    AssetSize::Large => SpriteSize::Large,
                },
                priority,
                flip,
            },
        }
    }
}

impl<P: Clone> From<BodyObject<P>> for AssetBodyObject<P> {
    fn from(object: BodyObject<P>) -> Self {
        let SpriteLook {
            picture,
            colour_row,
            size,
            priority,
            flip,
        } = object.style;
        Self {
            position: object.position,
            style: AssetLook {
                tile: picture,
                palette: colour_row,
                size: match size {
                    SpriteSize::Small => AssetSize::Small,
                    SpriteSize::Large => AssetSize::Large,
                },
                priority,
                flip,
            },
        }
    }
}

pub type BodyPiece = BodyObject<Pair<i32>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChestPiece {
    pub left: i32,
    pub up: i32,
    pub tile: SpritePicture,
    pub palette: SpriteSet,
    pub priority: SpritePriority,
    pub flip: Flip,
}

impl ChestPiece {
    #[must_use]
    pub const fn look(self) -> SpriteLook {
        SpriteLook {
            size: SpriteSize::Small,
            picture: self.tile,
            colour_row: self.palette,
            priority: self.priority,
            flip: self.flip,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StepPicture {
    pub displacement: ArtDisplacement,
    pub upper: Option<Vec<BodyPiece>>,
    pub chest: Option<ChestPiece>,
    pub lower: Option<Vec<BodyPiece>>,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct TilesId(pub u16);

impl TilesId {
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct FrameTiles {
    pub top: TilesId,
    pub bottom: Option<TilesId>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MountedFrame {
    pub picture: Option<StepPicture>,
    pub tiles: Option<FrameTiles>,
}
