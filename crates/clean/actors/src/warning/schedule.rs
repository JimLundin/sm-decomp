pub fn warning_schedule<'a, B>(
    sprites: &'a [B],
    foreground: &'a [B],
) -> impl Iterator<Item = impl Iterator<Item = &'a B>> {
    let alone_sprites = match sprites {
        [prefix @ .., _] => prefix,
        [] => sprites,
    };
    let alone_foreground = match foreground {
        [_, suffix @ ..] => suffix,
        [] => foreground,
    };
    let outgoing = sprites.last();
    let incoming = foreground.first();
    let boundary = match (outgoing, incoming) {
        (None, None) => None,
        _ => Some(turn(outgoing, incoming)),
    };
    let single = |batch| turn(Some(batch), None);
    alone_sprites
        .iter()
        .map(single)
        .chain(boundary)
        .chain(alone_foreground.iter().map(single))
}

fn turn<B>(
    outgoing: Option<B>,
    incoming: Option<B>,
) -> core::iter::Chain<core::option::IntoIter<B>, core::option::IntoIter<B>> {
    outgoing.into_iter().chain(incoming)
}

pub(crate) fn is_ordered<T>(schedule: &[&[super::picture::WarningArtUpdate<'_, T>]]) -> bool {
    use super::picture::WarningSheet;

    let mut runs = schedule.iter().copied();
    let boundary =
        runs.find(|run| !matches!(*run, [sprite] if sprite.sheet == WarningSheet::Sprites));
    matches!(boundary, Some([sprite, foreground])
        if sprite.sheet == WarningSheet::Sprites && foreground.sheet == WarningSheet::Foreground)
        && runs
            .all(|run| matches!(run, [foreground] if foreground.sheet == WarningSheet::Foreground))
        && schedule
            .iter()
            .copied()
            .flatten()
            .all(|batch| !batch.tiles.is_empty())
}
