use render::{Palette, RowColours};

const HER_BLOCK_FROM: usize = 192;

pub fn with_her_block(colours: &Palette, block: &RowColours) -> Palette {
    let mut colours = colours.clone();
    for (colour, &from_block) in colours.0.iter_mut().skip(HER_BLOCK_FROM).zip(&block.0) {
        *colour = from_block;
    }
    colours
}
