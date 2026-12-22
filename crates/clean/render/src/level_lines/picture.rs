use serde::{Deserialize, Serialize};
use types::{Pair, Px};

use super::back::{BackPreparation, BackScroll, ShaftAnchor, ShaftDeparture};
use super::front::{
    FrontAlignment, FrontDeparture, FrontMode, FrontPicture, PassagePicture, PlacedLine,
};
use super::lines::{LevelLines, RoomBlock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundPicture {
    pub alignment: FrontAlignment,
    pub anchor: Option<ShaftAnchor>,
    pub prepared: Pair<Px>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureCut {
    pub form: FrontPicture,
    pub passage: PassagePicture,
    pub departure: Option<FrontDeparture>,
    pub lines: Option<LevelLines>,
    pub shaft_departure: Option<ShaftDeparture>,
    pub back: Option<BackPreparation>,
}

impl PictureCut {
    #[must_use]
    pub const fn shows_tiled_lines(&self) -> bool {
        matches!(FrontMode::of(self.form, self.passage), FrontMode::Tiled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureRequest {
    pub front_lines: Vec<FrontLine>,
    pub back: BackScroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontLine {
    pub source: RoomBlock,
    pub destination: PlacedLine,
}

impl BackgroundPicture {
    #[must_use]
    pub const fn fresh(initial_back_scroll: Pair<Px>) -> Self {
        Self {
            alignment: FrontAlignment::NONE,
            anchor: None,
            prepared: initial_back_scroll,
        }
    }

    pub fn step(&mut self, cut: &PictureCut) -> PictureRequest {
        PictureRequest {
            front_lines: self.front(cut),
            back: self.back(cut),
        }
    }

    fn front(&mut self, cut: &PictureCut) -> Vec<FrontLine> {
        if let Some(departure) = cut.departure {
            self.alignment = departure.alignment();
        }
        let Some(offer) = cut.lines.as_ref().filter(|_| cut.shows_tiled_lines()) else {
            return Vec::new();
        };
        offer
            .lines
            .iter()
            .map(|&line| FrontLine {
                source: line.first_block,
                destination: self.alignment.placed(line, offer.service_view),
            })
            .collect()
    }

    fn back(&mut self, cut: &PictureCut) -> BackScroll {
        if let Some(departure) = cut.shaft_departure {
            self.anchor = Some(departure.anchor());
        }
        let prepared = self.anchor.and_then(|anchor| {
            let shaken_view = cut.back?.shaken_view(cut.form)?;
            Some(anchor.prepared(shaken_view))
        });
        if let Some(prepared) = prepared {
            self.prepared = prepared;
        }
        BackScroll {
            prepared,
            publishable: self.anchor.map(|_| self.prepared),
        }
    }
}
