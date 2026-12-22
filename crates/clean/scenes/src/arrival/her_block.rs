use render::{Palette, RowColours};

const HER_BLOCK_FROM: usize = 192;

pub(crate) fn with_her_block(colours: &Palette, block: &RowColours) -> Palette {
    let mut changed_colours = colours.clone();
    changed_colours.lay_from(HER_BLOCK_FROM, &block.0);
    changed_colours
}
