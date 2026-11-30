//! Rule 5 forms that span Rust tokens.

use std::{fs, path::Path};

use crate::literals::{Token, lex};

type Located = (usize, Token);

fn hex_width(number: &str) -> Option<usize> {
    Some(
        number
            .strip_prefix("0x")?
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == '_')
            .filter(|c| *c != '_')
            .count(),
    )
}

fn split_address(tokens: &[Located]) -> bool {
    matches!(
        tokens,
        [(_, Token::Number(bank)), (_, Token::Punct(',')), (_, Token::Number(offset)), ..]
        if hex_width(bank) == Some(2) && hex_width(offset) == Some(4)
    )
}

fn literal_address_fields(tokens: &[Located]) -> bool {
    let mut depth = 0_usize;
    for (index, (_, token)) in tokens.iter().enumerate() {
        match token {
            Token::Punct('{' | '(' | '[') => depth = depth.saturating_add(1),
            Token::Punct('}') if depth == 0 => return false,
            Token::Punct('}' | ')' | ']') => depth = depth.saturating_sub(1),
            Token::Word(name) if depth == 0 && matches!(name.as_str(), "bank" | "offset") => {
                if let Some([_, (_, Token::Punct(':')), value @ ..]) = tokens.get(index..)
                    && matches!(
                        value.iter().find(|(_, token)| *token != Token::Punct('(')),
                        Some((_, Token::Number(_)))
                    )
                {
                    return true;
                }
            }
            Token::Word(_)
            | Token::Number(_)
            | Token::TupleIndex
            | Token::Lifetime
            | Token::Punct(_) => {}
        }
    }
    false
}

fn address_constructor(tokens: &[Located]) -> bool {
    let [(_, Token::Word(name)), (_, Token::Punct('{')), fields @ ..] = tokens else {
        return false;
    };
    matches!(name.as_str(), "BusAddress" | "RomAddress") && literal_address_fields(fields)
}

fn raw_wram(tokens: &[Located]) -> bool {
    let [(_, Token::Word(name)), (_, Token::Punct(':')), ty @ ..] = tokens else {
        return false;
    };
    if !name
        .split('_')
        .any(|part| part.eq_ignore_ascii_case("wram"))
    {
        return false;
    }
    let mut ty = ty;
    if let [(_, Token::Punct(':')), (_, Token::Punct(':')), rest @ ..] = ty {
        ty = rest;
    }
    while let [
        (_, Token::Word(_)),
        (_, Token::Punct(':')),
        (_, Token::Punct(':')),
        rest @ ..,
    ] = ty
    {
        ty = rest;
    }
    let ty = match ty {
        [(_, Token::Word(option)), (_, Token::Punct('<')), inner @ ..] if option == "Option" => {
            inner
        }
        _ => ty,
    };
    let [(_, Token::Punct('&')), inner @ ..] = ty else {
        return false;
    };
    let modifiers = inner
        .iter()
        .take_while(|(_, token)| {
            matches!(token, Token::Lifetime) || matches!(token, Token::Word(word) if word == "mut")
        })
        .count();
    let inner = inner.get(modifiers..).unwrap_or_default();
    matches!(
        inner,
        [(_, Token::Punct('[')), (_, Token::Word(byte)), (_, Token::Punct(']' | ';')), ..]
        if byte == "u8"
    )
}

fn findings(text: &str) -> impl Iterator<Item = (usize, &'static str)> {
    let tokens = lex(text);
    let mut found = Vec::new();
    let mut delimiters = Vec::new();
    for (index, (line, token)) in tokens.iter().enumerate() {
        let rest = tokens.get(index..).unwrap_or_default();
        if address_constructor(rest) || (delimiters.last() != Some(&'[') && split_address(rest)) {
            found.push((*line, "split SNES address literal"));
        } else if raw_wram(rest) {
            found.push((*line, "raw WRAM slice"));
        }
        if let Token::Punct(delimiter @ ('(' | '[' | '{')) = token {
            delimiters.push(*delimiter);
        } else if matches!(token, Token::Punct(')' | ']' | '}')) {
            delimiters.pop();
        }
    }
    found.into_iter()
}

pub(super) fn scan(root: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for krate in super::ADDRESSED {
        let directory = root.join("crates").join(krate);
        if !directory.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        super::rust_files(&directory, &mut files)?;
        for file in files {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let shown = file.strip_prefix(root).unwrap_or(&file).display();
            for (line, finding) in findings(&text) {
                out.push(format!("rule 5 (no {finding}): {shown}:{line}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
