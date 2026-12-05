use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::salted;

#[derive(Default)]
pub struct Lexicon {
    pub salt: String,
    pub addresses: HashSet<u64>,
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
            routes,
        })
    }
}
