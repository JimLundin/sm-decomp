use crate::flashback::state::Animation;

pub fn advanced<S: Copy>(clip: Animation<S>, next: impl FnOnce(S) -> Animation<S>) -> Animation<S> {
    clip.hold.counted_down().map_or_else(
        || next(clip.step),
        |hold| Animation {
            step: clip.step,
            hold,
        },
    )
}
