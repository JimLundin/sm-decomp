use crate::flashback::state::ClipProgress;

pub fn advanced<S: Copy>(
    clip: ClipProgress<S>,
    next: impl FnOnce(S) -> ClipProgress<S>,
) -> ClipProgress<S> {
    clip.hold.counted_down().map_or_else(
        || next(clip.step),
        |hold| ClipProgress {
            step: clip.step,
            hold,
        },
    )
}
