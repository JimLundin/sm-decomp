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
