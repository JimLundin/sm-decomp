use types::options::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedLanguage(pub Language);

pub const fn plays(language: Language) -> Result<(), UnsupportedLanguage> {
    match language {
        Language::English => Ok(()),
        Language::Japanese => Err(UnsupportedLanguage(language)),
    }
}
