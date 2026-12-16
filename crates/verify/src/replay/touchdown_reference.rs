use super::{
    Sources, data_failure, failure_text, movement, readers::record, result::Outcome, row_cache,
};
use crate::source::{
    JOYPAD1_LASTKEYS, JOYPAD1_NEWKEYS, SAMUS_POSE, SAMUS_PREV_MOVEMENT_TYPE2, SAMUS_X_POS,
    SAMUS_X_SUBPOS, SAMUS_Y_POS, SAMUS_Y_SPEED, SAMUS_Y_SUBPOS, SAMUS_Y_SUBSPEED,
};
use serde::Serialize;
use std::fs::File;
use std::io::Write as _;
use std::path::Path;

#[derive(Serialize)]
struct Motion {
    x_fp16: u32,
    y_fp16: u32,
    vertical_speed_fp16: u32,
}

impl Motion {
    fn read(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            x_fp16: movement::fixed(wram, SAMUS_X_POS, SAMUS_X_SUBPOS)?.0,
            y_fp16: movement::fixed(wram, SAMUS_Y_POS, SAMUS_Y_SUBPOS)?.0,
            vertical_speed_fp16: movement::fixed(wram, SAMUS_Y_SPEED, SAMUS_Y_SUBSPEED)?.0,
        })
    }
}

#[derive(Serialize)]
struct Entry {
    held: u16,
    pressed: u16,
    pose: u16,
    previous_action: u8,
    motion: Motion,
}

impl Entry {
    fn read(wram: &[u8], cut: u64) -> Result<Self, Outcome> {
        let fail = |_| data_failure(Some(cut), "touchdown predecessor observations");
        Ok(Self {
            held: JOYPAD1_LASTKEYS.read(wram).map_err(fail)?,
            pressed: JOYPAD1_NEWKEYS.read(wram).map_err(fail)?,
            pose: SAMUS_POSE.read(wram).map_err(fail)?,
            previous_action: SAMUS_PREV_MOVEMENT_TYPE2.read(wram).map_err(fail)?,
            motion: Motion::read(wram)?,
        })
    }
}

#[derive(Serialize)]
struct Reference {
    preceding: Entry,
    endpoint: Motion,
}

fn read(sources: &Sources, row: &str, cut: u64) -> Result<Reference, Outcome> {
    let preceding = cut
        .checked_sub(1)
        .ok_or_else(|| data_failure(Some(cut), "touchdown requires a preceding cut"))?;
    let mut cache = row_cache(sources, row, cut)?;
    let before = record(&mut cache, preceding)?;
    let after = record(&mut cache, cut)?;
    Ok(Reference {
        preceding: Entry::read(&before.wram, preceding)?,
        endpoint: Motion::read(&after.wram)?,
    })
}

pub fn write(sources: &Sources, row: &str, cut: u64, output: &Path) -> Result<(), String> {
    let reference = read(sources, row, cut).map_err(|error| failure_text(&error))?;
    let text =
        toml::to_string(&reference).map_err(|_| "touchdown reference encoding".to_owned())?;
    File::create_new(output)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|error| format!("touchdown reference file: {error}"))
}
