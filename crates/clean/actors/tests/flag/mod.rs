use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub(crate) enum RecordedFlag {
    #[default]
    Clear,
    Set,
}

impl RecordedFlag {
    pub(crate) const fn is_set(self) -> bool {
        matches!(self, Self::Set)
    }
}

impl From<bool> for RecordedFlag {
    fn from(set: bool) -> Self {
        if set { Self::Set } else { Self::Clear }
    }
}

impl From<RecordedFlag> for bool {
    fn from(flag: RecordedFlag) -> Self {
        flag.is_set()
    }
}
