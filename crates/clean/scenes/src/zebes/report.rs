use crate::zebes::content::{DrawingPages, PaletteRef, PixelPoint, SpritePictureRef, ZebesScene};
use render::colour_effects::ColourEffectRef;
use render::plane::{PlaneTransform, transform};

use crate::zebes::state::{MosaicWidth, PictureMotion, ZebesPicture, ZebesState};
use render::CinematicView;
use render::light::ScreenLight;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteDraw {
    pub picture: SpritePictureRef,
    pub palette: PaletteRef,
    pub anchor: PixelPoint,
}

impl SpriteDraw {
    #[must_use]
    pub fn piece_position(self, offset: render::piece::PieceOffset) -> types::Pair<i16> {
        const ROWS: core::ops::Range<i32> = -32..224;
        const PARK: types::Pair<i16> = types::Pair { x: 384, y: 224 };
        let y = i32::from(self.anchor.y).strict_add(i32::from(offset.y()));
        if ROWS.contains(&y) {
            let [_, _, high, low] = y.to_be_bytes();
            let x = types::bounded::add_words(
                self.anchor.x.cast_unsigned(),
                offset.x().cast_unsigned(),
            )
            .value
            .get()
            .cast_signed();
            types::Pair {
                x,
                y: i16::from_be_bytes([high, low]),
            }
        } else {
            PARK
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZebesPublication {
    pub view: CinematicView,
    pub light: ScreenLight,
    pub mosaic: MosaicWidth,
    pub plane: PlaneTransform,
    pub origin: PixelPoint,
    pub sprites: Vec<SpriteDraw>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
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
pub enum EnergyRequest {
    RestoreFull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandingSiteRequest {
    BeginLoad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingHandoff {
    pub health: EnergyRequest,
    pub landing_site: LandingSiteRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requests {
    pub pages: Option<DrawingPages>,
    pub colour_effect: Option<ColourEffectRequest>,
    pub handoff: Option<LandingHandoff>,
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
pub struct ZebesReport {
    pub picture: ZebesPublication,
    pub requests: Requests,
}

fn sprite_draw(
    which: ZebesPicture,
    motion: Option<PictureMotion>,
    scene: &ZebesScene,
) -> Option<SpriteDraw> {
    let placed = motion?;
    let content = which.content(scene)?;
    Some(SpriteDraw {
        picture: content.picture,
        palette: content.palette,
        anchor: placed.whole_pixels(),
    })
}

#[must_use]
pub fn publish(state: &ZebesState, scene: &ZebesScene) -> ZebesPublication {
    let sprites = state
        .pictures
        .iter()
        .filter_map(|(which, &motion)| sprite_draw(which, motion, scene))
        .collect();
    ZebesPublication {
        view: state.view,
        light: state.light,
        mosaic: state.mosaic,
        plane: transform(state.pose),
        origin: scene.pages.ship_origin,
        sprites,
    }
}
