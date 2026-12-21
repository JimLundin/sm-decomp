#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum WorkStart {
    Continues,
    Began,
}

impl WorkStart {
    #[must_use]
    pub const fn began(self) -> bool {
        matches!(self, Self::Began)
    }
}
