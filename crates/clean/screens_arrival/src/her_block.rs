//! Her block: the screen's colours 192 to 207, the sixteen her sprite is drawn in.

use types::{Palette, RowColours};

/// The first colour of her block, 192; its sixteen run to 207.
const HER_BLOCK_FROM: usize = 192;

/// The colours with her block set to `block`, in order; every other colour as it was.
pub fn with_her_block(colours: &Palette, block: &RowColours) -> Palette {
    let mut colours = colours.clone();
    for (colour, &from_block) in colours.0.iter_mut().skip(HER_BLOCK_FROM).zip(&block.0) {
        *colour = from_block;
    }
    colours
}
