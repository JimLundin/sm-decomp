#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum CutEnd {
    Finished,
    Unfinished,
}

impl CutEnd {
    #[must_use]
    pub const fn is_unfinished(self) -> bool {
        matches!(self, Self::Unfinished)
    }
}
