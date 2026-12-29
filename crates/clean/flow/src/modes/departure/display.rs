use crate::modes::departure::cut::StationStage;
use render::CinematicView;
use scenes::cut::CutEnd;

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
enum Publishing {
    OnFinishedWork,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationDisplay {
    pub opening: StationOpening,
    publishing: Publishing,
}

impl StationDisplay {
    pub(crate) const UNCHANGED: Self = Self {
        opening: StationOpening::Keep,
        publishing: Publishing::Never,
    };

    pub(crate) const FLIGHT_OPENS: Self = Self {
        opening: StationOpening::Select(CinematicView::MosaicPage),
        publishing: Publishing::OnFinishedWork,
    };

    const SETUP_OPENS: Self = Self {
        opening: StationOpening::Select(CinematicView::ShipWithSprites),
        publishing: Publishing::OnFinishedWork,
    };

    const RUNNING: Self = Self {
        opening: StationOpening::Keep,
        publishing: Publishing::OnFinishedWork,
    };

    pub(crate) const fn of_station(stage: StationStage) -> Self {
        match stage {
            StationStage::Dark => Self::UNCHANGED,
            StationStage::Setup => Self::SETUP_OPENS,
            StationStage::Running => Self::RUNNING,
        }
    }

    pub fn publication<Picture>(self, end: CutEnd, scene_picture: Picture) -> Publication<Picture> {
        match (self.publishing, end) {
            (Publishing::OnFinishedWork, CutEnd::Finished) => Publication::Publish(scene_picture),
            (Publishing::OnFinishedWork, CutEnd::Unfinished) | (Publishing::Never, _) => {
                Publication::Hold
            }
        }
    }
}
