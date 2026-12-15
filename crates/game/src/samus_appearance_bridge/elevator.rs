pub use data::assets::samus::body::Standing as Art;

use crate::state::video::StandingStrips;

pub(crate) fn accepts(art: &Art, strips: StandingStrips) -> bool {
    let (Some(upper), Some(lower)) = (strips.upper_first, strips.lower_first) else {
        return false;
    };
    [
        Some(upper),
        strips.upper_second,
        Some(lower),
        strips.lower_second,
    ]
    .into_iter()
    .flatten()
    .all(|strip| {
        (1..=128).contains(&strip.words)
            && art.uploads.get(&strip).map(|bytes| bytes.len())
                == Some(usize::from(strip.words).wrapping_mul(2))
    })
}
