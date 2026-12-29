use serde::{Deserialize, Serialize};
use types::Pair;

use super::figure::SpriteFigure;
use super::look::{SpriteArtBase, SpriteColours};
use super::order::{SpriteLayer, SpriteRank};
use crate::budget::Placing;
use crate::rejected::RenderContentError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SpanEndpoints")]
pub struct SpriteSpan {
    from: i16,
    to: i16,
}

impl SpriteSpan {
    #[must_use]
    pub const fn new(from: i16, to: i16) -> Option<Self> {
        if from <= to {
            Some(Self { from, to })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn from(self) -> i16 {
        self.from
    }

    #[must_use]
    pub const fn to(self) -> i16 {
        self.to
    }

    pub(super) fn can_hold(self, value: i16) -> bool {
        (self.from..=self.to).contains(&value)
    }
}

#[derive(Deserialize)]
#[serde(rename = "SpriteSpan")]
struct SpanEndpoints {
    from: i16,
    to: i16,
}

impl TryFrom<SpanEndpoints> for SpriteSpan {
    type Error = RenderContentError;

    fn try_from(span: SpanEndpoints) -> Result<Self, Self::Error> {
        Self::new(span.from, span.to).ok_or(RenderContentError::UnorderedSpan)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteClip {
    Wraps,
    LeavesOut(SpriteSpan),
    Parks,
    Sinks,
    SinksCarryingColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteWindow {
    pub rows: SpriteSpan,
    pub columns: Option<SpriteSpan>,
}

impl SpriteWindow {
    pub(super) fn has_point(self, place: Pair<i16>) -> bool {
        self.rows.can_hold(place.y)
            && match self.columns {
                Some(columns) => columns.can_hold(place.x),
                None => true,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteDrawRequest<'figure> {
    pub layer: SpriteLayer,
    pub rank: SpriteRank,
    pub figure: &'figure SpriteFigure,
    pub place: Pair<i16>,
    pub colours: SpriteColours,
    pub art_base: SpriteArtBase,
    pub placing: Placing,
    pub clip: SpriteClip,
    pub window: Option<SpriteWindow>,
}

impl<'figure> SpriteDrawRequest<'figure> {
    #[must_use]
    pub const fn unclipped(
        layer: SpriteLayer,
        figure: &'figure SpriteFigure,
        place: Pair<i16>,
        placing: Placing,
    ) -> Self {
        Self {
            layer,
            rank: SpriteRank::of::<0>(),
            figure,
            place,
            colours: SpriteColours::Own,
            art_base: SpriteArtBase::ZERO,
            placing,
            clip: SpriteClip::Wraps,
            window: None,
        }
    }
}
