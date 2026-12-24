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
    let mut schedule: Vec<Vec<&B>> = alone_sprites.iter().map(|batch| vec![batch]).collect();
    if !meeting.is_empty() {
        schedule.push(meeting);
    }
    schedule.extend(alone_foreground.iter().map(|batch| vec![batch]));
    schedule
}
