use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Japanese,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedLanguage(pub Language);

pub const fn plays(language: Language) -> Result<(), UnsupportedLanguage> {
    match language {
        Language::English => Ok(()),
        Language::Japanese => Err(UnsupportedLanguage(language)),
    }
}
