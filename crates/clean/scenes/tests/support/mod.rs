use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Support {
    #[default]
    Supported,
    Unsupported,
}
