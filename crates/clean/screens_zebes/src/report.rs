use types::colour_effects::ColourEffectRef;
use types::zebes::{
    Brightness, DrawingPages, FlightView, MosaicWidth, PaletteRef, PixelPoint, SpritePictureRef,
    ZebesScene, ZebesState,
};

use crate::plane::{self, PlaneTransform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteDraw {
    pub picture: SpritePictureRef,
    pub palette: PaletteRef,
    pub anchor: PixelPoint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedPicture {
    pub view: FlightView,
    pub light: Brightness,
    pub mosaic: MosaicWidth,
    pub plane: PlaneTransform,
    pub sprites: Vec<SpriteDraw>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartingPalette {
    ColoursOnScreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourEffectRequest {
    ReplaceActive {
        accent: ColourEffectRef,
        starting_palette: StartingPalette,
    },
    CaptionBrightens(ColourEffectRef),
    CaptionDims(ColourEffectRef),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreFullEnergy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeginLandingSiteLoad;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handoff {
    pub health: RestoreFullEnergy,
    pub landing_site: BeginLandingSiteLoad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requests {
    pub pages: Option<DrawingPages>,
    pub colour_effect: Option<ColourEffectRequest>,
    pub handoff: Option<Handoff>,
}

impl Requests {
    pub const NONE: Self = Self {
        pages: None,
        colour_effect: None,
        handoff: None,
    };

    #[must_use]
    pub const fn colour_effect(request: ColourEffectRequest) -> Self {
        Self {
            colour_effect: Some(request),
            ..Self::NONE
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub picture: PublishedPicture,
    pub requests: Requests,
}

#[must_use]
pub fn publish(state: &ZebesState, scene: &ZebesScene) -> PublishedPicture {
    let sprites = state
        .pictures
        .iter()
        .filter_map(|(which, motion)| {
            let placed = (*motion)?;
            let content = scene.picture(which)?;
            Some(SpriteDraw {
                picture: content.picture,
                palette: content.palette,
                anchor: PixelPoint {
                    x: placed.position.x.pixel,
                    y: placed.position.y.pixel,
                },
            })
        })
        .collect();
    PublishedPicture {
        view: state.view,
        light: state.light,
        mosaic: state.mosaic,
        plane: plane::transform(state.pose, scene.pages.ship_origin),
        sprites,
    }
}
