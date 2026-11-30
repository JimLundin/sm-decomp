#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCompletion {
    Finished,
    Stalled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicBusy(pub bool);
