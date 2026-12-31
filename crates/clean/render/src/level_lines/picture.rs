use serde::{Deserialize, Serialize};
use types::{Pair, Px};

use super::back::{BackPreparation, BackScroll, ShaftAnchor, ShaftDeparture};
use super::front::{
    FrontAlignment, FrontDeparture, FrontMode, FrontPicture, FrontPreparation, PassagePicture,
    PlacedLine,
};
use super::lines::LevelLines;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundPicture {
    pub alignment: FrontAlignment,
    pub prepared_front: Pair<Px>,
    pub anchor: Option<ShaftAnchor>,
    pub prepared: Pair<Px>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureCut {
    pub form: FrontPicture,
    pub passage: PassagePicture,
    pub departure: Option<FrontDeparture>,
    pub front: Option<FrontPreparation>,
    pub lines: Option<LevelLines>,
    pub shaft_departure: Option<ShaftDeparture>,
    pub back: Option<BackPreparation>,
}

impl PictureCut {
    #[must_use]
    pub const fn has_tiled_lines(&self) -> bool {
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
    pub source: Pair<i16>,
    pub destination: PlacedLine,
}

impl BackgroundPicture {
    #[must_use]
    pub const fn fresh(initial_front_scroll: Pair<Px>, initial_back_scroll: Pair<Px>) -> Self {
        Self {
            alignment: FrontAlignment::NONE,
            prepared_front: initial_front_scroll,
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
            self.alignment = departure.alignment(self.prepared_front);
        }
        if let Some(front) = cut.front {
            self.prepared_front = front.prepared(self.alignment);
        }
        let Some(offer) = cut.lines.as_ref().filter(|_| cut.has_tiled_lines()) else {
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
        let prepared = self
            .anchor
            .and_then(|anchor| Some(anchor.prepared(cut.back?.shaken_view(cut.form)?)));
        if let Some(ready) = prepared {
            self.prepared = ready;
        }
        BackScroll {
            prepared,
            publishable: self.anchor.map(|_| self.prepared),
        }
    }
}
