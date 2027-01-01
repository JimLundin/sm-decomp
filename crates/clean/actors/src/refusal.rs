#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ActorContentError {
    #[error("invalid door show kind or Ridley draw")]
    DoorShow,
    #[error("invalid door program")]
    DoorProgram,
    #[error("invalid Ridley picture programs")]
    RidleyPictures,
    #[error("invalid tail mark")]
    TailMark,
    #[error("invalid remaining turns")]
    RemainingTurns,
    #[error("invalid warning English program")]
    WarningEnglish,
    #[error("invalid warning subtitle program")]
    WarningSubtitle,
    #[error("invalid baby program")]
    BabyProgram,
    #[error("invalid overlay program")]
    OverlayProgram,
    #[error("invalid pad program")]
    PadProgram,
    #[error("invalid vent program")]
    VentProgram,
    #[error("the population holds more Shutter entries than their slots")]
    ShutterCapacity,
}
