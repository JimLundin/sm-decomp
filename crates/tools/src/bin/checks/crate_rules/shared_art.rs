use std::fs;
use std::path::Path;

use crate::literals::{Token, lex};

const COLOUR_OWNERS: [&str; 2] = [
    "crates/clean/render/src/palette.rs",
    "crates/game/src/state/video.rs",
];

fn declarations(text: &str) -> Vec<usize> {
    let tokens = lex(text);
    tokens
        .iter()
        .enumerate()
        .filter_map(|(index, (line, token))| {
            let (Token::Word(keyword), Some(rest)) = (token, tokens.get(index.saturating_add(1)..))
            else {
                return None;
            };
            if keyword != "struct" {
                return None;
            }
            let next = match rest {
                [(_, Token::Word(raw)), (_, Token::Punct('#')), rest @ ..] if raw == "r" => rest,
                rest => rest,
            };
            matches!(next.first(), Some((_, Token::Word(name))) if name == "Colour")
                .then_some(*line)
        })
        .collect()
}

pub(super) fn scan(root: &Path, findings: &mut Vec<String>) -> Result<(), String> {
    let mut files = Vec::new();
    super::rust_files(&root.join("crates"), &mut files)?;
    for file in files {
        let relative = file.strip_prefix(root).unwrap_or(&file);
        if COLOUR_OWNERS.iter().any(|path| relative == Path::new(path)) {
            continue;
        }
        let text =
            fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        for line in declarations(&text) {
            findings.push(format!(
                "{}:{line}: use render::Colour for asset colours",
                relative.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_colour_declarations_are_found() {
        let text = "use render::Colour;\n// struct Colour;\nstruct Colourful;\n\
                    struct /* ... */\nColour(u16);\npub(super) struct r#Colour;";
        assert_eq!(declarations(text), [4, 6]);
    }
}
