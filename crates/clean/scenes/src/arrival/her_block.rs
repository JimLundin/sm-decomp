use render::{Palette, RowColours};

const HER_BLOCK_FROM: usize = 192;

pub(crate) fn with_her_block(colours: &Palette, block: &RowColours) -> Palette {
    let mut changed_colours = colours.clone();
    let RowColours(row) = block;
    changed_colours.lay_from(HER_BLOCK_FROM, row);
    changed_colours
}
