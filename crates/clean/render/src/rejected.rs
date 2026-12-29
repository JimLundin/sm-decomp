use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectedContent {
    PieceOffPlane,
    FigureTooLarge,
    UnorderedSpan,
    RepeatedLayer,
    PaletteLength,
}

impl fmt::Display for RejectedContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::PieceOffPlane => "a piece's x offset must be -256 to 255",
            Self::FigureTooLarge => "a figure holds at most 65,535 pieces",
            Self::UnorderedSpan => "a sprite span has ordered endpoints",
            Self::RepeatedLayer => "a frame's order names each layer at most once",
            Self::PaletteLength => "palette must have 256 colours",
        })
    }
}
