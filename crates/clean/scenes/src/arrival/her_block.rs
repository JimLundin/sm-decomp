use render::{Palette, RowColours};

const HER_BLOCK_FROM: usize = 192;

pub fn with_her_block(colours: &Palette, block: &RowColours) -> Palette {
    let mut colours = colours.clone();
    colours.lay_from(HER_BLOCK_FROM, &block.0);
    colours
}
