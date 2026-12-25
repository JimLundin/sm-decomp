#[must_use]
pub fn warning_schedule<'a, B>(sprites: &'a [B], foreground: &'a [B]) -> Vec<Vec<&'a B>> {
    let alone_sprites = match sprites {
        [prefix @ .., _] => prefix,
        [] => sprites,
    };
    let alone_foreground = match foreground {
        [_, suffix @ ..] => suffix,
        [] => foreground,
    };
    let meeting: Vec<&B> = sprites
        .last()
        .into_iter()
        .chain(foreground.first())
        .collect();
    let sprites_only = alone_sprites.iter().map(|batch| vec![batch]);
    let boundary = if meeting.is_empty() {
        None
    } else {
        Some(meeting)
    };
    let foreground_only = alone_foreground.iter().map(|batch| vec![batch]);
    sprites_only
        .chain(boundary)
        .chain(foreground_only)
        .collect()
}
