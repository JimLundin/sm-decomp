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
    use super::picture::WarningSheet::{Foreground, Sprites};
    let mut joined = false;
    for &run in schedule {
        if run.iter().any(|batch| batch.tiles.is_empty()) {
            return false;
        }
        match (joined, run) {
            (false, [sprite]) if sprite.sheet == Sprites => {}
            (false, [sprite, foreground])
                if sprite.sheet == Sprites && foreground.sheet == Foreground =>
            {
                joined = true;
            }
            (true, [foreground]) if foreground.sheet == Foreground => {}
            _ => return false,
        }
    }
    joined
}
