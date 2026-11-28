//! A JSON reader for the session's transcript, which the box writes: no other crate reads it,
//! and the workspace takes no JSON crate. Nesting is bounded, so a hostile line can't exhaust
//! the stack.

use std::iter::Peekable;
use std::str::Chars;

/// How deep a value may nest. The CLI's events nest a handful of levels.
const DEPTH: usize = 64;

pub enum Value {
    Null,
    Bool(bool),
    /// A number as written, parsed by the reader that knows what it holds.
    Number(String),
    String(String),
    /// An array, its items read past: no event field the report reads is one.
    Array,
    Object(Vec<(String, Self)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Array | Self::Object(_) => None,
        }
    }

    pub fn number(&self) -> Option<&str> {
        match self {
            Self::Number(n) => Some(n),
            Self::Null | Self::Bool(_) | Self::String(_) | Self::Array | Self::Object(_) => None,
        }
    }

    pub const fn bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Null | Self::Number(_) | Self::String(_) | Self::Array | Self::Object(_) => None,
        }
    }
}

/// The one value `text` holds, or `None` when it holds anything else.
pub fn parse(text: &str) -> Option<Value> {
    let mut chars = text.chars().peekable();
    let value = value(&mut chars, DEPTH)?;
    skip_space(&mut chars);
    chars.peek().is_none().then_some(value)
}

fn skip_space(chars: &mut Peekable<Chars<'_>>) {
    while chars
        .next_if(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
        .is_some()
    {}
}

fn value(chars: &mut Peekable<Chars<'_>>, depth: usize) -> Option<Value> {
    let depth = depth.checked_sub(1)?;
    skip_space(chars);
    match *chars.peek()? {
        '{' => {
            chars.next();
            let mut members = Vec::new();
            skip_space(chars);
            if chars.next_if_eq(&'}').is_some() {
                return Some(Value::Object(members));
            }
            loop {
                skip_space(chars);
                chars.next_if_eq(&'"')?;
                let key = string(chars)?;
                skip_space(chars);
                chars.next_if_eq(&':')?;
                members.push((key, value(chars, depth)?));
                skip_space(chars);
                match chars.next()? {
                    ',' => {}
                    '}' => return Some(Value::Object(members)),
                    _ => return None,
                }
            }
        }
        '[' => {
            chars.next();
            skip_space(chars);
            if chars.next_if_eq(&']').is_some() {
                return Some(Value::Array);
            }
            loop {
                value(chars, depth)?;
                skip_space(chars);
                match chars.next()? {
                    ',' => {}
                    ']' => return Some(Value::Array),
                    _ => return None,
                }
            }
        }
        '"' => {
            chars.next();
            string(chars).map(Value::String)
        }
        't' => word(chars, "true", Value::Bool(true)),
        'f' => word(chars, "false", Value::Bool(false)),
        'n' => word(chars, "null", Value::Null),
        _ => {
            let mut n = String::new();
            while let Some(c) =
                chars.next_if(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))
            {
                n.push(c);
            }
            (!n.is_empty()).then_some(Value::Number(n))
        }
    }
}

fn word(chars: &mut Peekable<Chars<'_>>, word: &str, value: Value) -> Option<Value> {
    word.chars()
        .all(|c| chars.next_if_eq(&c).is_some())
        .then_some(value)
}

/// The rest of a string whose opening quote is read.
fn string(chars: &mut Peekable<Chars<'_>>) -> Option<String> {
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let high = hex4(chars)?;
                    let code = if (0xD800..0xDC00).contains(&high)
                        && chars.next_if_eq(&'\\').is_some()
                        && chars.next_if_eq(&'u').is_some()
                    {
                        let low = hex4(chars)?;
                        0x10000_u32.checked_add(
                            (high.checked_sub(0xD800)? << 10) | low.checked_sub(0xDC00)?,
                        )?
                    } else {
                        high
                    };
                    out.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
}

fn hex4(chars: &mut Peekable<Chars<'_>>) -> Option<u32> {
    (0..4).try_fold(0_u32, |code, _| {
        Some((code << 4) | chars.next()?.to_digit(16)?)
    })
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn it_reads_an_event_s_fields_and_nothing_malformed() {
        let event = parse(
            r#"{"type":"result","result":"done \"ok\"\né😀","n":[1,{"a":null}],"is_error":false,"total_cost_usd":1.5e0}"#,
        )
        .unwrap();
        assert_eq!(
            event.get("type").and_then(super::Value::str),
            Some("result")
        );
        assert_eq!(
            event.get("result").and_then(super::Value::str),
            Some("done \"ok\"\n\u{e9}\u{1f600}")
        );
        assert_eq!(
            event.get("is_error").and_then(super::Value::bool),
            Some(false)
        );
        assert_eq!(
            event.get("total_cost_usd").and_then(super::Value::number),
            Some("1.5e0")
        );
        for bad in [
            r#"{"a":1"#,
            r#"{"a":1} x"#,
            r#"{"a" 1}"#,
            "tru",
            r#""open"#,
            "",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
        assert!(parse(&deep).is_none());
    }
}
