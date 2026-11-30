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
