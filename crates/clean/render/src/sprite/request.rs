use serde::{Deserialize, Serialize};
use types::Pair;

use super::figure::{SpriteColourRow, SpriteFigure, SpritePicture};
use super::order::{SpriteLayer, SpriteRank};
use crate::budget::Placing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteColours {
    Own,
    Replaced(SpriteColourRow),
    Joined(SpriteColourRow),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteSpan {
    pub from: i16,
    pub to: i16,
}

impl SpriteSpan {
    pub(super) fn holds(self, value: i16) -> bool {
        (self.from..=self.to).contains(&value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteClip {
    Wraps,
    LeavesOut(SpriteSpan),
    Parks,
    Sinks { column_carry: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteWindow {
    pub rows: SpriteSpan,
    pub columns: Option<SpriteSpan>,
}

impl SpriteWindow {
    pub(super) fn keeps(self, place: Pair<i16>) -> bool {
        if !self.rows.holds(place.y) {
            return false;
        }
        let Some(columns) = self.columns else {
            return true;
        };
        columns.holds(place.x)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteDrawRequest<'figure> {
    pub layer: SpriteLayer,
    pub rank: SpriteRank,
    pub figure: &'figure SpriteFigure,
    pub place: Pair<i16>,
    pub colours: SpriteColours,
    pub art_base: SpritePicture,
    pub placing: Placing,
    pub clip: SpriteClip,
    pub window: Option<SpriteWindow>,
}
