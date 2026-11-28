//! What the other owners tell the scene each frame.

/// T1, the scheduler: whether this scene frame finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCompletion {
    /// The frame finished: the scene's rules run.
    Finished,
    /// The frame stalled: the scene holds its last picture and publishes nothing.
    Stalled,
}

/// U1, the audio service.
pub trait MusicService {
    /// Whether music is still busy, sampled after this frame's audio service.
    fn music_busy(&self) -> bool;
}
