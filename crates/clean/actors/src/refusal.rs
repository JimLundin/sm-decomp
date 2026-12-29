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
    #[error("invalid warning subtitle program")]
    WarningSubtitle,
}
