use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneDataFault {
    ColourCount,
    GlowCount,
    StageWait,
    CohortSize,
    BurstTrackShape,
    BurstTrackShows,
}

impl fmt::Display for SceneDataFault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::ColourCount => "the scene has 256 colours",
            Self::GlowCount => "at most 8 letters glow",
            Self::StageWait => "the stage's wait is 0 to 32,768, or 65,535",
            Self::CohortSize => "a cohort holds too many pieces",
            Self::BurstTrackShape | Self::BurstTrackShows => {
                "a burst track must have timed shows, an optional repeat from the first show, and an end"
            }
        })
    }
}
