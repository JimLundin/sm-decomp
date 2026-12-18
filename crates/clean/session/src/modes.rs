#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "bool")]
pub enum WorkStart {
    Continues,
    Began,
}

impl From<bool> for WorkStart {
    fn from(began: bool) -> Self {
        if began { Self::Began } else { Self::Continues }
    }
}

impl WorkStart {
    #[must_use]
    pub const fn began(self) -> bool {
        matches!(self, Self::Began)
    }
}
