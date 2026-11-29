//! What the other owners tell the scene each frame.

/// T1, the scheduler: whether this scene frame finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCompletion {
    /// The frame finished: the scene's rules run.
    Finished,
    /// The frame stalled: the scene holds its last picture and publishes nothing.
    Stalled,
}

/// U1's reply, given with each cut: whether a song request still waits in the audio queue after
/// the audio service of this frame. Spec: `StationAwaitsMusic` reads it while the scene waits for
/// the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicBusy(pub bool);
