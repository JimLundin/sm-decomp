#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderContentError {
    #[error("a piece's x offset must be -256 to 255")]
    PieceOffPlane,
    #[error("a figure holds at most 65,535 pieces")]
    FigureTooLarge,
    #[error("a sprite span has ordered endpoints")]
    UnorderedSpan,
    #[error("a frame's order names each layer at most once")]
    RepeatedLayer,
    #[error("palette must have 256 colours")]
    PaletteLength,
    #[error("invalid sprite table size")]
    InvalidTable,
}
