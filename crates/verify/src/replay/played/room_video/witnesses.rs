use super::super::rows::RowLocation;
use super::super::witnesses::RowWindow;
use game::state::video::OAM_SPRITES;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoomVideoWitnesses {
    pub(crate) shaft_transform: RowWindow,
    pub(crate) overlay_placement: RowWindow,
    pub(crate) shaft_backdrop: RowWindow,
    pub(crate) calm_sprites: RowWindow,
    pub(crate) ridley_sprites: RowWindow,
    pub(crate) platform: Vec<RowWindow>,
    pub(crate) overlay_pieces: u8,
    pictures: Vec<Point>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Point {
    row: String,
    cut: u64,
    picture: Picture,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Picture {
    Prepare,
    Publish,
    FirstEffect { lane: Lane, slot: u8 },
    Overlay { slot: u8 },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Lane {
    Prepared,
    Published,
}

impl RoomVideoWitnesses {
    #[cfg(test)]
    pub(crate) fn with_overlay_pieces(self, overlay_pieces: u8) -> Self {
        Self {
            overlay_pieces,
            ..self
        }
    }

    pub(crate) fn picture(&self, place: RowLocation<&str>) -> Option<&Picture> {
        let RowLocation { row, local_cut } = place;
        self.pictures
            .iter()
            .find(|point| point.row == row && point.cut == local_cut)
            .map(|point| &point.picture)
    }

    pub(crate) fn is_valid(&self) -> bool {
        let count = usize::from(self.overlay_pieces);
        (1..=OAM_SPRITES).contains(&count)
            && !self.platform.is_empty()
            && !self.pictures.is_empty()
            && self
                .platform
                .iter()
                .chain([
                    &self.shaft_transform,
                    &self.overlay_placement,
                    &self.shaft_backdrop,
                    &self.calm_sprites,
                    &self.ridley_sprites,
                ])
                .all(RowWindow::is_valid)
            && self
                .pictures
                .iter()
                .all(|point| !point.row.is_empty() && point.picture.is_within_oam(count))
            && has_distinct_places(&self.pictures)
    }
}

fn has_distinct_places(pictures: &[Point]) -> bool {
    pictures
        .iter()
        .enumerate()
        .all(|(at, point)| is_new_place(pictures, at, point))
}

fn is_new_place(pictures: &[Point], at: usize, point: &Point) -> bool {
    pictures
        .iter()
        .take(at)
        .all(|earlier| earlier.row != point.row || earlier.cut != point.cut)
}

impl Picture {
    fn is_within_oam(self, count: usize) -> bool {
        self.oam_end(count) <= OAM_SPRITES
    }

    fn oam_end(self, count: usize) -> usize {
        match self {
            Self::Prepare | Self::Publish => 0,
            Self::FirstEffect { slot, .. } => usize::from(slot).saturating_add(1),
            Self::Overlay { slot } => usize::from(slot).saturating_add(count),
        }
    }
}
