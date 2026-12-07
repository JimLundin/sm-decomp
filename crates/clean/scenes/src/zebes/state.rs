use core::num;

use crate::hold::HoldFrames;
use crate::zebes::content::{PixelPoint, PlacedPicture, StarField, ZebesScene};
use enum_map::{Enum, EnumMap};
use render::light::{FadeCount, ScreenLight};
use render::plane::PlanePose;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Fixed, Pair, Parts, bounded_quantity, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpwardSpeed(pub u16);

impl UpwardSpeed {
    pub const AT_REST: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureMotion {
    pub position: Pair<Fixed>,
    pub speed: UpwardSpeed,
}

impl PictureMotion {
    #[must_use]
    pub fn placed(anchor: PixelPoint) -> Self {
        Self {
            position: Pair {
                x: px(num::Wrapping(anchor.x.cast_unsigned())),
                y: px(num::Wrapping(anchor.y.cast_unsigned())),
            },
            speed: UpwardSpeed::AT_REST,
        }
    }

    #[must_use]
    pub fn whole_pixels(self) -> PixelPoint {
        PixelPoint {
            x: self.position.x.pixel().0.cast_signed(),
            y: self.position.y.pixel().0.cast_signed(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum ZebesPicture {
    Planet,
    Stars(StarField),
    English,
    Japanese,
}

impl ZebesPicture {
    #[must_use]
    pub fn content(self, scene: &ZebesScene) -> Option<PlacedPicture> {
        match self {
            Self::Planet => Some(scene.planet.planet),
            Self::Stars(field) => Some(scene.planet.star_fields[field]),
            Self::English => Some(scene.caption.english),
            Self::Japanese => scene.caption.japanese,
        }
    }
}

pub type PlacedPictures = EnumMap<ZebesPicture, Option<PictureMotion>>;

const WIDEST_BLOCK: u16 = 9;
const SINGLE_PIXEL: u16 = 1;
const LAST_BEAT: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZebesView {
    MosaicPage,
    ShipAndSprites,
    SpritesOnly,
}

bounded_quantity! {
    pub struct MosaicWidth(Bounded<u8, SINGLE_PIXEL, WIDEST_BLOCK>) as u8;
}

impl MosaicWidth {
    pub const SINGLE_PIXEL: Self = Self(Bounded::LOWEST);
    pub const WIDEST: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn finer(self) -> Self {
        Self(self.0.saturating_predecessor())
    }
}

bounded_quantity! {
    pub struct QuarterBeat(Bounded<u8, 0, LAST_BEAT>) as u8;
}

impl QuarterBeat {
    pub const ON_BEAT: Self = Self(Bounded::LOWEST);
    pub const AFTER_BEAT: Self = Self(Bounded::constant::<1>());

    #[must_use]
    pub const fn next(self) -> Self {
        match Self::new(self.get().wrapping_add(1)) {
            Some(beat) => beat,
            None => Self::ON_BEAT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionAge(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZebesStage {
    Pending,
    Revealing { fade: FadeCount, beat: QuarterBeat },
    Caption { age: CaptionAge },
    Rightward,
    Banking,
    Leftward,
    Still { hold: HoldFrames },
    Sliding,
    Leaving,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZebesState {
    pub stage: ZebesStage,
    pub view: ZebesView,
    pub light: ScreenLight,
    pub mosaic: MosaicWidth,
    pub pose: PlanePose,
    pub pictures: PlacedPictures,
}

impl ZebesState {
    #[must_use]
    pub fn pending() -> Self {
        Self {
            stage: ZebesStage::Pending,
            view: ZebesView::MosaicPage,
            light: ScreenLight::BLACK,
            mosaic: MosaicWidth::SINGLE_PIXEL,
            pose: PlanePose::CLEARED,
            pictures: PlacedPictures::default(),
        }
    }
}
