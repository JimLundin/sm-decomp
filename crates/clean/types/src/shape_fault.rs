#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ShapeError {
    #[error("a cell's column and row are each 0 to 4,095")]
    OutsideGrid,
    #[error("a contact box has ordered edges")]
    UnorderedEdges,
}
