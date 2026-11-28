//! The warning's art schedule: which of the content's art batches each art run loads.

/// Spec: `WarningSchedule`. The warning's art runs, each with its batches in order.
///
/// It reads the content's batches: the clock's sprite batches in order, and the foreground
/// batches, the lettering's then the doors'.
/// Each sprite batch but the last has a run of its own. The last shares the next run with the
/// first foreground batch, sprite batch first, and each later foreground batch has a run of
/// its own. So `n` sprite batches and `m` foreground batches take `n + m − 1` runs, and
/// `WarningArt` loads run `k`'s batches on the warning's `k`-th art run.
#[must_use]
pub fn warning_schedule<'a, B>(sprites: &'a [B], foreground: &'a [B]) -> Vec<Vec<&'a B>> {
    let (alone_sprites, last_sprite) = sprites.split_at(sprites.len().saturating_sub(1));
    let (first_foreground, alone_foreground) = foreground.split_at(foreground.len().min(1));
    let meeting: Vec<&B> = last_sprite.iter().chain(first_foreground).collect();
    alone_sprites
        .iter()
        .map(|batch| vec![batch])
        .chain((!meeting.is_empty()).then_some(meeting))
        .chain(alone_foreground.iter().map(|batch| vec![batch]))
        .collect()
}
