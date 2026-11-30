use crate::Pad;
use std::path::Path;

pub fn read(path: &Path) -> Result<Vec<Pad>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse(path, &text)
}

pub fn parse(path: &Path, text: &str) -> Result<Vec<Pad>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(number, line)| {
            u16::from_str_radix(line.trim(), 16)
                .map(Pad)
                .map_err(|error| format!("{}:{}: {error}", path.display(), number + 1))
        })
        .collect()
}

pub fn write(path: &Path, pads: &[Pad]) -> Result<(), String> {
    let text: String = pads.iter().map(|pad| format!("{:04x}\n", pad.0)).collect();
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}
