#[must_use]
pub fn warning_schedule<'a, B>(sprites: &'a [B], foreground: &'a [B]) -> Vec<Vec<&'a B>> {
    let (alone_sprites, last_sprite) = sprites
        .split_at_checked(sprites.len().saturating_sub(1))
        .unwrap_or((sprites, &[]));
    let (first_foreground, alone_foreground) = foreground
        .split_at_checked(foreground.len().min(1))
        .unwrap_or((&[], foreground));
    let meeting: Vec<&B> = last_sprite.iter().chain(first_foreground).collect();
    let mut schedule: Vec<Vec<&B>> = alone_sprites.iter().map(|batch| vec![batch]).collect();
    if !meeting.is_empty() {
        schedule.push(meeting);
    }
    schedule.extend(alone_foreground.iter().map(|batch| vec![batch]));
    schedule
}
