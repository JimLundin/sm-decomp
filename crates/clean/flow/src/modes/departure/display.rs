use crate::modes::departure::cut::{StationStage, flight_carries};
use render::CinematicView;
use rooms::NamedStart;
use scenes::cut::CutEnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationPhase {
    Stage(StationStage),
    HandedOff(NamedStart),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationOpening {
    Keep,
    Select(CinematicView),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication<Picture> {
    Publish(Picture),
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationDisplay<Picture> {
    pub opening: StationOpening,
    pub publication: Publication<Picture>,
}

pub fn station_display<Picture>(
    phase: StationPhase,
    end: CutEnd,
    scene_picture: Picture,
) -> StationDisplay<Picture> {
    match phase {
        StationPhase::Stage(StationStage::Setup) => shown(
            StationOpening::Select(CinematicView::ShipAndSprites),
            end,
            scene_picture,
        ),
        StationPhase::Stage(StationStage::Running) => {
            shown(StationOpening::Keep, end, scene_picture)
        }
        StationPhase::HandedOff(destination) if flight_carries(destination) => shown(
            StationOpening::Select(CinematicView::MosaicPage),
            end,
            scene_picture,
        ),
        StationPhase::Stage(StationStage::Dark) | StationPhase::HandedOff(_) => StationDisplay {
            opening: StationOpening::Keep,
            publication: Publication::Hold,
        },
    }
}

fn shown<Picture>(
    opening: StationOpening,
    end: CutEnd,
    scene_picture: Picture,
) -> StationDisplay<Picture> {
    let publication = match end {
        CutEnd::Finished => Publication::Publish(scene_picture),
        CutEnd::Unfinished => Publication::Hold,
    };
    StationDisplay {
        opening,
        publication,
    }
}
