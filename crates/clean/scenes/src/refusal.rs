#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SceneDataError {
    #[error("the scene has 256 colours")]
    ColourCount,
    #[error("at most 8 letters glow")]
    GlowCount,
    #[error("the stage's wait is 0 to 32,768, or 65,535")]
    StageWait,
    #[error("a cohort holds too many pieces")]
    CohortSize,
    #[error(
        "a burst track must have timed shows, an optional repeat from the first show, and an end"
    )]
    BurstTrackShape,
    #[error(
        "a burst track must have timed shows, an optional repeat from the first show, and an end"
    )]
    BurstTrackShows,
}
