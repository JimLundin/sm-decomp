#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeFault {
    OutsideGrid,
    UnorderedEdges,
}

impl core::fmt::Display for ShapeFault {
    fn fmt(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        out.write_str(match self {
            Self::OutsideGrid => "a cell's column and row are each 0 to 4,095",
            Self::UnorderedEdges => "a contact box has ordered edges",
        })
    }
}
