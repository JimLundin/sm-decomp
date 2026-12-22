use enum_map::{Enum, EnumMap};
use render::sprite::SpriteFigure;
use types::{Pair, Side};

use crate::bosses::ridley::baby::BabyLook;
use crate::bosses::ridley::fight::WingBeat;
use crate::bosses::ridley::fight::picture::TailTipLook;
use crate::bosses::ridley::roar::RidleyLook;
use crate::population::contact::FigureContactReactions;

pub use crate::bosses::ridley::fight::WING_BEATS;
pub use crate::bosses::ridley::fight::picture::TIP_LOOKS;

static EMPTY_FIGURE: SpriteFigure = SpriteFigure::EMPTY;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BodyPart {
    pub offset: Pair<i16>,
    pub figure: SpriteFigure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum LinkFigure {
    Base,
    Middle,
    Outer,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WingFigures {
    pub left: [SpriteFigure; WING_BEATS],
    pub right: [SpriteFigure; WING_BEATS],
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RidleyArt {
    pub tips: [SpriteFigure; TIP_LOOKS],
    pub links: EnumMap<LinkFigure, SpriteFigure>,
    pub wings: WingFigures,
    pub babies: EnumMap<BabyLook, SpriteFigure>,
    pub door: SpriteFigure,
    pub bodies: EnumMap<RidleyLook, Vec<BodyPart>>,
    pub body_reactions: Option<FigureContactReactions>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFigure {
    Tip(TailTipLook),
    Link(LinkFigure),
    Wings { facing: Side, beat: WingBeat },
    Baby(BabyLook),
    Door,
}

impl RidleyArt {
    #[must_use]
    pub fn figure(&self, figure: PictureFigure) -> &SpriteFigure {
        let shown_figure = match figure {
            PictureFigure::Tip(look) => self.tips.get(usize::from(look.get())),
            PictureFigure::Link(link) => Some(&self.links[link]),
            PictureFigure::Wings { facing, beat } => {
                let beats = match facing {
                    Side::Left => &self.wings.left,
                    Side::Right => &self.wings.right,
                };
                beats.get(usize::from(beat.get()))
            }
            PictureFigure::Baby(look) => Some(&self.babies[look]),
            PictureFigure::Door => Some(&self.door),
        };
        shown_figure.unwrap_or(&EMPTY_FIGURE)
    }
}
