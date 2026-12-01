use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use crate::salted;
use crate::text::{self, Tok};

#[derive(Default)]
pub struct Lexicon {
    pub salt: String,
    pub addresses: HashSet<u64>,
    pub names: HashSet<u64>,
    pub codes: BTreeMap<u32, BTreeMap<u64, u32>>,
    pub fields: HashSet<u64>,
    pub routes: Vec<(usize, u64)>,
}

impl Lexicon {
    pub fn has(&self, set: &HashSet<u64>, item: &str) -> bool {
        set.contains(&salted::hash(&self.salt, item))
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            fs::read_to_string(dir.join(name))
                .map_err(|e| format!("{}: {e}", dir.join(name).display()))
        };
        let parse = |s: &str| u64::from_str_radix(s, 16).map_err(|e| format!("bad hash {s}: {e}"));
        let set = |name: &str| -> Result<HashSet<u64>, String> {
            read(name)?
                .lines()
                .filter(|l| !l.is_empty())
                .map(parse)
                .collect()
        };
        let mut codes: BTreeMap<u32, BTreeMap<u64, u32>> = BTreeMap::new();
        for line in read("codes")?.lines() {
            let mut parts = line.split(' ');
            if let (Some(table), Some(code), Some(h)) = (parts.next(), parts.next(), parts.next()) {
                let table = table
                    .parse()
                    .map_err(|e| format!("bad table {table}: {e}"))?;
                let code = code.parse().map_err(|e| format!("bad code {code}: {e}"))?;
                codes.entry(table).or_default().insert(parse(h)?, code);
            }
        }
        let routes = read("routes")?
            .lines()
            .filter(|l| !l.is_empty())
            .map(|line| {
                let (len, h) = line
                    .split_once(' ')
                    .ok_or_else(|| format!("bad route {line}"))?;
                Ok((
                    len.parse().map_err(|e| format!("bad length {len}: {e}"))?,
                    parse(h)?,
                ))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            salt: read("salt")?.trim().to_owned(),
            addresses: set("addresses")?,
            names: set("names")?,
            codes,
            fields: set("fields")?,
            routes,
        })
    }
}

pub fn enum_variants(toks: &[Tok], name_at: usize) -> Vec<(String, Option<u32>)> {
    let mut i = name_at;
    while toks
        .get(i)
        .is_some_and(|t| t != &Tok::Punct('{') && t != &Tok::Punct(';'))
    {
        i = i.saturating_add(1);
    }
    if toks.get(i) != Some(&Tok::Punct('{')) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut expect = true;
    while let Some(t) = toks.get(i) {
        match t {
            Tok::Punct('{' | '(' | '[') => depth = depth.saturating_add(1),
            Tok::Punct('}' | ')' | ']') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            Tok::Punct(',') if depth == 1 => expect = true,
            Tok::Punct('#') if depth == 1 => {}
            Tok::Ident(name) if depth == 1 && expect => {
                expect = false;
                let code = match (toks.get(i.saturating_add(1)), toks.get(i.saturating_add(2))) {
                    (Some(Tok::Punct('=')), Some(Tok::Num(n))) => text::literal(n),
                    _ => None,
                };
                out.push((name.clone(), code));
            }
            Tok::Ident(_) | Tok::Num(_) | Tok::Punct(_) | Tok::Str => {}
        }
        i = i.saturating_add(1);
    }
    out
}
