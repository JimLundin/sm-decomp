//! Code the engine holds twice: a run of tokens in the engine's crates that repeats elsewhere in
//! them, with its names read as placeholders and its numbers as written, so a copy with renamed
//! fields still counts. A change fails when it adds such a clone of at least `SHORTEST` tokens,
//! or a new copy of one main already holds. The clones main holds are its baseline: they shrink
//! as the design issues of `docs/architecture/engine.md` land, and `checks clones --list` prints
//! them.
//!
//! The engine is the code that ends up in the app binary, as `tools volume` counts it: the `src/`
//! of each workspace crate `cargo tree -p app` lists, test files (`tests.rs`, `tests/`) left out. Comments, strings, attributes and `use` items are left out
//! too: they repeat by nature and say nothing about a repeated shape.
//!
//! The standards pin jscpd for duplication, in their release tier (MODEL §1 decision 40). It
//! compares tokens exactly, so a copy with renamed fields passes it: on main at `399288b20` it
//! finds 15 exact clones in the engine, where this check finds 31 families, among them the
//! screens' stage machines in `types`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use crate::changes;
use crate::literals::{Token, lex, test_file};

/// The crates the app binary links: `cargo tree` with the arguments `tools volume` gives it.
const BINARY: [&str; 10] = [
    "tree",
    "--locked",
    "--prefix",
    "none",
    "--format",
    "{p}",
    "-p",
    "app",
    "-e",
    "normal,build",
];

/// The source folders of the workspace crates a `cargo tree` listing names under `root`, each
/// once, relative to `root`.
pub fn sources(listing: &str, root: &Path) -> Vec<String> {
    let mut found: Vec<String> = listing
        .lines()
        .filter_map(|line| {
            let path = line.split_once(" (")?.1.split_once(')')?.0;
            let relative = Path::new(path).strip_prefix(root).ok()?;
            Some(format!("{}/src", relative.display()))
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The source folders of the crates in the app binary, from `cargo tree` run in `root`.
fn engine(root: &Path) -> Result<Vec<String>, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let output = Command::new("cargo")
        .current_dir(&root)
        .args(BINARY)
        .output()
        .map_err(|e| format!("cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let found = sources(&String::from_utf8_lossy(&output.stdout), &root);
    if found.iter().any(|source| source == "crates/app/src") {
        Ok(found)
    } else {
        Err(format!(
            "cargo tree lists no crates/app under {}",
            root.display()
        ))
    }
}

/// The shortest clone the check names, in tokens, about 10 to 20 lines. Measured on main at
/// `399288b20`: from this length every family found is a block written twice, such as a stage
/// machine, and below it serde impls and module lists start to count.
pub const SHORTEST: usize = 100;

/// A window repeated more often than this is boilerplate the language repeats, such as a run of
/// match arms of one shape, rather than a copy of a mechanism.
const MOST_PLACES: usize = 64;

const KEYWORDS: [&str; 39] = [
    "as", "break", "const", "continue", "crate", "else", "enum", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
    "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "dyn", "Some", "None", "Ok", "Err",
];

/// One token as the check compares it: a keyword, a number or punctuation as written, and any
/// other name as a name. Numbers stay as written, so a table of different values is not a copy.
fn shape(token: &Token) -> String {
    match token {
        Token::Word(word) if KEYWORDS.contains(&word.as_str()) => word.clone(),
        Token::Word(_) => "N".to_owned(),
        Token::Number(number) => number.clone(),
        Token::TupleIndex => "0".to_owned(),
        Token::Lifetime => "'".to_owned(),
        Token::Punct(c) => c.to_string(),
    }
}

/// The tokens of one file without its attributes and `use` items, each with its line.
fn code(text: &str, shapes: &mut Shapes) -> (Vec<usize>, Vec<u32>) {
    let tokens = lex(text);
    let mut kept = (
        Vec::with_capacity(tokens.len()),
        Vec::with_capacity(tokens.len()),
    );
    let mut at = 0_usize;
    while let Some((line, token)) = tokens.get(at) {
        let next = tokens.get(at.saturating_add(1)).map(|(_, token)| token);
        if *token == Token::Punct('#') && matches!(next, Some(Token::Punct('[' | '!'))) {
            at = past_brackets(&tokens, at);
        } else if *token == Token::Word("use".to_owned()) {
            while let Some((_, token)) = tokens.get(at) {
                at = at.saturating_add(1);
                if *token == Token::Punct(';') {
                    break;
                }
            }
        } else {
            kept.0.push(*line);
            kept.1.push(shapes.number(token));
            at = at.saturating_add(1);
        }
    }
    kept
}

/// The index after an attribute that starts at `at`: past its closing `]`.
fn past_brackets(tokens: &[(usize, Token)], at: usize) -> usize {
    let mut depth = 0_usize;
    let mut next = at;
    while let Some((_, token)) = tokens.get(next) {
        next = next.saturating_add(1);
        if *token == Token::Punct('[') {
            depth = depth.saturating_add(1);
        } else if *token == Token::Punct(']') {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                break;
            }
        }
    }
    next
}

/// The engine's files as the check reads them: each path, the line of each token and the
/// tokens as numbers shared across every tree the check reads.
#[derive(Default)]
pub struct Tree {
    files: Vec<File>,
}

struct File {
    path: String,
    lines: Vec<usize>,
    tokens: Vec<u32>,
}

/// The numbers of token shapes, shared by the trees one run compares.
#[derive(Default)]
pub struct Shapes {
    numbers: HashMap<String, u32>,
}

impl Shapes {
    fn number(&mut self, token: &Token) -> u32 {
        let next = u32::try_from(self.numbers.len()).unwrap_or(u32::MAX);
        *self.numbers.entry(shape(token)).or_insert(next)
    }
}

impl Tree {
    pub fn add(&mut self, shapes: &mut Shapes, path: &str, text: &str) {
        if test_file(path) {
            return;
        }
        let (lines, tokens) = code(text, shapes);
        self.files.push(File {
            path: path.to_owned(),
            lines,
            tokens,
        });
    }
}

/// One place a clone sits: its file, first and last line.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub path: String,
    pub first: usize,
    pub last: usize,
}

/// One repeated run of tokens and every place it sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repeat {
    pub tokens: Vec<u32>,
    pub places: Vec<Place>,
}

fn window_hash(tokens: &[u32]) -> u64 {
    tokens
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &token| {
            (hash ^ u64::from(token)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// A token's place: its file and its index there.
type At = (usize, usize);

/// Each two places whose next `shortest` tokens are equal, the first place first.
fn equal_windows(tree: &Tree, shortest: usize) -> HashSet<(At, At)> {
    let mut windows: HashMap<u64, Vec<At>> = HashMap::new();
    for (file, found) in tree.files.iter().enumerate() {
        for (start, window) in found.tokens.windows(shortest).enumerate() {
            windows
                .entry(window_hash(window))
                .or_default()
                .push((file, start));
        }
    }
    let window = |(file, start): At| {
        tree.files
            .get(file)
            .and_then(|found| found.tokens.get(start..start.saturating_add(shortest)))
    };
    let mut pairs = HashSet::new();
    for starts in windows
        .values()
        .filter(|starts| starts.len() <= MOST_PLACES)
    {
        for (index, &one) in starts.iter().enumerate() {
            for &other in starts.iter().skip(index.saturating_add(1)) {
                if window(one) == window(other) {
                    pairs.insert((one, other));
                }
            }
        }
    }
    pairs
}

impl Tree {
    /// The lines of `count` tokens from `at`.
    fn place(&self, (file, start): At, count: usize) -> Option<Place> {
        let file = self.files.get(file)?;
        Some(Place {
            path: file.path.clone(),
            first: *file.lines.get(start)?,
            last: *file
                .lines
                .get(start.saturating_add(count).saturating_sub(1))?,
        })
    }
}

/// Every run of at least `shortest` tokens that sits in two places that do not overlap. A run
/// that overlaps its own copy repeats a row, as a table does, and the rows it spans hold no
/// clone.
pub fn clones(tree: &Tree, shortest: usize) -> Vec<Repeat> {
    let pairs = equal_windows(tree, shortest);
    let mut found: HashMap<Vec<u32>, HashSet<Place>> = HashMap::new();
    let mut rows = Vec::new();
    for &(one, other) in &pairs {
        let before = |(file, start): At| start.checked_sub(1).map(|start| (file, start));
        if let (Some(a), Some(b)) = (before(one), before(other))
            && pairs.contains(&(a, b))
        {
            continue;
        }
        let mut length = 0_usize;
        while pairs.contains(&(
            (one.0, one.1.saturating_add(length)),
            (other.0, other.1.saturating_add(length)),
        )) {
            length = length.saturating_add(1);
        }
        let span = length.saturating_add(shortest).saturating_sub(1);
        if one.0 == other.0 && one.1.saturating_add(span) > other.1 {
            rows.extend(tree.place(one, other.1.saturating_sub(one.1).saturating_add(span)));
            continue;
        }
        let Some(tokens) = tree
            .files
            .get(one.0)
            .and_then(|file| file.tokens.get(one.1..one.1.saturating_add(span)))
        else {
            continue;
        };
        let places = found.entry(tokens.to_vec()).or_default();
        places.extend(
            [one, other]
                .into_iter()
                .filter_map(|at| tree.place(at, span)),
        );
    }
    let within = |place: &Place| {
        rows.iter()
            .any(|row| row.path == place.path && row.first <= place.first && place.last <= row.last)
    };
    let mut clones: Vec<Repeat> = found
        .into_iter()
        .map(|(tokens, places)| {
            let mut places: Vec<Place> = places.into_iter().collect();
            places.sort();
            Repeat { tokens, places }
        })
        .filter(|clone| !clone.places.iter().all(within))
        .collect();
    clones.sort_by(|a, b| a.places.cmp(&b.places));
    clones
}

/// Whether main already holds this clone: a clone at the base whose run holds this one's and
/// sits in as many places.
fn held(clone: &Repeat, base: &[Repeat]) -> bool {
    base.iter().any(|old| {
        old.places.len() >= clone.places.len()
            && old
                .tokens
                .windows(clone.tokens.len())
                .any(|window| window == clone.tokens)
    })
}

/// Clones whose places overlap, as one: each place the union of the overlapping places in one
/// file, and the length of its longest clone.
#[derive(Debug, PartialEq, Eq)]
pub struct Family {
    pub tokens: usize,
    pub places: Vec<Place>,
}

fn overlap(one: &Place, other: &Place) -> bool {
    one.path == other.path
        && ((one.first..=one.last).contains(&other.first)
            || (other.first..=other.last).contains(&one.first))
}

/// The clones as families, longest first. A family in one place is a run of rows of one shape,
/// such as a table, and is left out: rows are the shape the engine wants.
pub fn families(clones: &[Repeat]) -> Vec<Family> {
    let mut families: Vec<Family> = Vec::new();
    for clone in clones {
        let mut joined = Family {
            tokens: clone.tokens.len(),
            places: clone.places.clone(),
        };
        let (touching, apart): (Vec<Family>, Vec<Family>) =
            families.into_iter().partition(|family| {
                family
                    .places
                    .iter()
                    .any(|place| joined.places.iter().any(|mine| overlap(place, mine)))
            });
        for family in touching {
            joined.tokens = joined.tokens.max(family.tokens);
            joined.places.extend(family.places);
        }
        joined.places = merged(joined.places);
        families = apart;
        families.push(joined);
    }
    families.retain(|family| family.places.len() > 1);
    families.sort_by(|a, b| {
        b.tokens
            .cmp(&a.tokens)
            .then_with(|| a.places.cmp(&b.places))
    });
    families
}

/// Places with every overlapping pair in one file joined.
fn merged(mut places: Vec<Place>) -> Vec<Place> {
    places.sort();
    let mut joined: Vec<Place> = Vec::new();
    for place in places {
        match joined.last_mut() {
            Some(last) if overlap(last, &place) => last.last = last.last.max(place.last),
            _ => joined.push(place),
        }
    }
    joined
}

fn named(places: &[Place]) -> String {
    places
        .iter()
        .map(|place| format!("{}:{}-{}", place.path, place.first, place.last))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The clones the working tree holds that the base does not, a line per family.
pub fn findings(now: &[Repeat], base: &[Repeat]) -> Vec<String> {
    let new: Vec<Repeat> = now
        .iter()
        .filter(|clone| !held(clone, base))
        .cloned()
        .collect();
    families(&new)
        .iter()
        .map(|family| {
            format!(
                "clone: {} tokens written {} times: {}; write the shape once, as a function or \
                 as rows of the shared mechanism docs/architecture/engine.md names",
                family.tokens,
                family.places.len(),
                named(&family.places)
            )
        })
        .collect()
}

/// The clone families a tree holds, one per line: the check's baseline.
pub fn listed(clones: &[Repeat]) -> Vec<String> {
    families(clones)
        .iter()
        .map(|family| format!("{} tokens: {}", family.tokens, named(&family.places)))
        .collect()
}

fn working_tree(root: &Path, engine: &[String], shapes: &mut Shapes) -> Result<Tree, String> {
    let mut tree = Tree::default();
    for directory in engine {
        let mut files = Vec::new();
        crate::crate_rules::rust_files(&root.join(directory), &mut files)?;
        for file in files {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let shown = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string();
            tree.add(shapes, &shown, &text);
        }
    }
    Ok(tree)
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let crates = engine(root)?;
    let mut shapes = Shapes::default();
    let now = clones(&working_tree(root, &crates, &mut shapes)?, SHORTEST);
    let mut was = Tree::default();
    let folders: Vec<&str> = crates.iter().map(String::as_str).collect();
    for (path, text) in changes::files_at(root, &base, &folders)? {
        was.add(&mut shapes, &path, &text);
    }
    Ok(findings(&now, &clones(&was, SHORTEST)))
}

/// Prints the working tree's clones and passes: the baseline a landing compares against.
pub fn list(root: &Path) -> Result<Vec<String>, String> {
    let mut shapes = Shapes::default();
    let crates = engine(root)?;
    let found = listed(&clones(
        &working_tree(root, &crates, &mut shapes)?,
        SHORTEST,
    ));
    let mut out = std::io::stdout();
    writeln!(
        out,
        "{} clone families of at least {SHORTEST} tokens",
        found.len()
    )
    .and_then(|()| found.iter().try_for_each(|line| writeln!(out, "{line}")))
    .map_err(|e| format!("stdout: {e}"))?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests;
