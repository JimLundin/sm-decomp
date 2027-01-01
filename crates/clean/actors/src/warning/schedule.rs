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
    if schedule
        .iter()
        .any(|run| run.is_empty() || run.iter().any(|update| update.tiles.is_empty()))
    {
        return false;
    }
    let Some(join) = schedule.iter().position(|run| {
        run.iter()
            .any(|update| update.sheet == WarningSheet::Foreground)
    }) else {
        return false;
    };
    schedule
        .iter()
        .take(join.saturating_add(1))
        .all(|run| matches!(run.first(), Some(first) if first.sheet == WarningSheet::Sprites))
}
