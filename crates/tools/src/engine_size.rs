use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

mod elf;

use elf::{Elf, Function, SECTION_HEADER_BYTES};

pub const USAGE: &str = "tools engine-size BINARY BASELINE [--write]";

const LISTED: usize = 10;
const NAME_CHARACTERS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Sizes {
    file: u64,
    stripped: u64,
    text: u64,
    rodata: u64,
    data: u64,
    bss: u64,
}

impl Sizes {
    fn of(elf: &Elf) -> Self {
        let removed = elf.sections.iter().filter(|section| {
            !section.loaded
                && (section.kind == elf::SectionKind::Symbols
                    || section.name == ".strtab"
                    || section.name.starts_with(".debug"))
        });
        let (count, bytes) = removed.fold((0_u64, 0_u64), |(count, bytes), section| {
            (
                count.saturating_add(1),
                bytes.saturating_add(section.file_bytes()),
            )
        });
        let headers = count.saturating_mul(u64::from(SECTION_HEADER_BYTES));
        Self {
            file: elf.file_size,
            stripped: elf.file_size.saturating_sub(bytes).saturating_sub(headers),
            text: elf.section_size(".text"),
            rodata: elf.section_size(".rodata"),
            data: elf.section_size(".data"),
            bss: elf.section_size(".bss"),
        }
    }

    const fn rows(self) -> [(&'static str, u64); 6] {
        [
            ("File", self.file),
            ("Stripped", self.stripped),
            (".text", self.text),
            (".rodata", self.rodata),
            (".data", self.data),
            (".bss", self.bss),
        ]
    }
}

fn change(before: u64, after: u64) -> String {
    if after >= before {
        format!("+{}", after.saturating_sub(before))
    } else {
        format!("-{}", before.saturating_sub(after))
    }
}

fn readable(function: &Function) -> String {
    let name = format!("{:#}", rustc_demangle::demangle(&function.name));
    if name.chars().count() > NAME_CHARACTERS {
        let kept: String = name.chars().take(NAME_CHARACTERS).collect();
        format!("{kept}...")
    } else {
        name
    }
}

/// Built-in types whose inherent methods core defines, such as `<str>::trim`.
const PRIMITIVES: [&str; 17] = [
    "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64",
    "i128", "isize", "f32", "f64",
];

fn crate_of(symbol: &str) -> String {
    let Ok(demangled) = rustc_demangle::try_demangle(symbol) else {
        return "(other)".to_owned();
    };
    let demangled = format!("{demangled:#}");
    let path = demangled.trim_start_matches(['<', '&', '*']);
    let path = path
        .strip_prefix("mut ")
        .or_else(|| path.strip_prefix("const "))
        .unwrap_or(path);
    if path.starts_with(['[', '(']) {
        return "core".to_owned();
    }
    let name: String = path
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    if PRIMITIVES.contains(&name.as_str()) {
        "core".to_owned()
    } else if name.is_empty() {
        "(other)".to_owned()
    } else {
        name
    }
}

fn by_crate(functions: &[Function]) -> Vec<(String, u64)> {
    let mut crates = BTreeMap::<String, u64>::new();
    for function in functions {
        let total = crates.entry(crate_of(&function.name)).or_default();
        *total = total.saturating_add(function.size);
    }
    let mut crates: Vec<_> = crates.into_iter().collect();
    crates.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    crates
}

fn largest(functions: &[Function]) -> Vec<&Function> {
    let mut sorted: Vec<_> = functions.iter().collect();
    sorted.sort_by(|left, right| {
        right
            .size
            .cmp(&left.size)
            .then_with(|| left.name.cmp(&right.name))
    });
    sorted.truncate(LISTED);
    sorted
}

fn report(baseline: Sizes, elf: &Elf) -> String {
    let current = Sizes::of(elf);
    let mut text = String::from(
        "## Engine size\n\n| Bytes | Baseline | This build | Change |\n|---|---:|---:|---:|\n",
    );
    for ((name, before), (_, after)) in baseline.rows().into_iter().zip(current.rows()) {
        let _ = writeln!(
            text,
            "| {name} | {before} | {after} | {} |",
            change(before, after)
        );
    }
    text.push_str("\n### Largest crates by code bytes\n\n| Crate | Bytes |\n|---|---:|\n");
    for (name, size) in by_crate(&elf.functions).into_iter().take(LISTED) {
        let _ = writeln!(text, "| {name} | {size} |");
    }
    text.push_str("\n### Largest functions\n\n| Function | Bytes |\n|---|---:|\n");
    for function in largest(&elf.functions) {
        let _ = writeln!(text, "| `{}` | {} |", readable(function), function.size);
    }
    text
}

pub fn run(args: &[String]) -> Result<String, String> {
    let (binary, baseline, write) = match args {
        [binary, baseline] => (binary, baseline, false),
        [binary, baseline, flag] if flag == "--write" => (binary, baseline, true),
        _ => return Err(USAGE.to_owned()),
    };
    let bytes = std::fs::read(binary).map_err(|error| format!("{binary}: {error}"))?;
    let elf = Elf::parse(&bytes).map_err(|error| format!("{binary}: {error}"))?;
    let recorded = if write {
        let current = Sizes::of(&elf);
        let text = toml::to_string(&current).map_err(|error| error.to_string())?;
        std::fs::write(baseline, text).map_err(|error| format!("{baseline}: {error}"))?;
        current
    } else {
        let text =
            std::fs::read_to_string(baseline).map_err(|error| format!("{baseline}: {error}"))?;
        toml::from_str(&text).map_err(|error| format!("{baseline}: {error}"))?
    };
    Ok(report(recorded, &elf))
}

#[cfg(test)]
mod tests;
