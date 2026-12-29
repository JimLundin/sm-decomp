#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum WorkStart {
    Continues,
    Began,
}

impl WorkStart {
    #[must_use]
    pub const fn has_begun(self) -> bool {
        matches!(self, Self::Began)
    }
}
