use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Japanese,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported(pub Language);

pub const fn plays(language: Language) -> Result<(), Unsupported> {
    match language {
        Language::English => Ok(()),
        Language::Japanese => Err(Unsupported(language)),
    }
}
