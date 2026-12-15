use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
pub enum Support {
    #[default]
    Supported,
    Unsupported,
}

impl From<bool> for Support {
    fn from(unsupported: bool) -> Self {
        if unsupported {
            Self::Unsupported
        } else {
            Self::Supported
        }
    }
}
