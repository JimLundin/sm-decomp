use super::Frame;
use crate::replay::{
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
    sprites,
};
use crate::source::WramWord;
use actors::bosses::ridley::fight::ribs::{FightRibs, RibBeat, RibWait};
use game::production::played;
use game::state::video::{Layer, OAM_SPRITES, Video};
use oracle_record::FrameRecord;
use std::ops::Range;

const STRIP_STARTS: [u16; 2] = [0x7220, 0x7320];
const STRIP_WORDS: usize = 32;
const NEXT_BEAT: WramWord = WramWord {
    name: "CERES_RIDLEY_RIBS_NEXT_BEAT",
    offset: 0x780a,
};
const BEAT_WAIT: WramWord = WramWord {
    name: "CERES_RIDLEY_RIBS_WAIT",
    offset: 0x780c,
};

const BEAT_FIELD: &str = "ridley.ribs.beat";
const WAIT_FIELD: &str = "ridley.ribs.wait";
const UPPER_FIELD: &str = "ridley.ribs.upper";
const LOWER_FIELD: &str = "ridley.ribs.lower";

pub(crate) fn decode_clock(wram: &[u8]) -> Result<FightRibs, Outcome> {
    let bad = || data_failure(None, "native ribs beat and wait");
    let beat = match NEXT_BEAT.read(wram).ok().ok_or_else(bad)? {
        0xda71 | 0xda89 => Ok(RibBeat::Closed),
        0xda77 => Ok(RibBeat::Opening),
        0xda7d => Ok(RibBeat::Wide),
        0xda83 => Ok(RibBeat::Closing),
        _ => Err(bad()),
    }?;
    let wait = BEAT_WAIT.read(wram).ok().ok_or_else(bad)?;
    let remaining = u8::try_from(wait)
        .ok()
        .and_then(RibWait::new)
        .ok_or_else(bad)?;
    Ok(FightRibs { beat, remaining })
}

fn span(start: u16) -> Range<usize> {
    let begin = usize::from(start);
    begin..begin + STRIP_WORDS
}

fn clock_fields(state: FightRibs) -> Result<[Observation; 2], Outcome> {
    Ok([
        Observation::encoded(BEAT_FIELD, &state.beat)?,
        Observation::quantity(WAIT_FIELD, i64::from(state.remaining.get())),
    ])
}

fn picture(record: &FrameRecord) -> Result<Vec<sprites::SpriteTile>, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    if display.is_forced_blank()
        || display.brightness == game::state::video::Brightness(0)
        || !(display.main_screen.contains(Layer::Objects)
            || display.sub_screen.contains(Layer::Objects))
    {
        Ok(Vec::new())
    } else {
        Ok(sprites::SpritePicture::published(&record.oam, &display)?.tiles(0..OAM_SPRITES))
    }
}

fn strip(
    field: &str,
    start: u16,
    tiles: &[sprites::SpriteTile],
    vram: &[u16],
) -> Result<Observation, Outcome> {
    let pictures = tiles
        .iter()
        .filter(|tile| span(start).contains(&tile.address))
        .map(|tile| tile_bytes(tile, vram))
        .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
    Ok(Observation {
        field: field.into(),
        bytes: pictures.concat(),
    })
}

fn tile_bytes(tile: &sprites::SpriteTile, vram: &[u16]) -> Result<Vec<u8>, Outcome> {
    Ok(tile
        .pixels(&sprites::read_tile(vram, tile.address)?)
        .collect())
}

pub(crate) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    for start in STRIP_STARTS {
        let words = seed
            .vram
            .get(span(start))
            .ok_or_else(|| data_failure(Some(seed.index), "ribs origin VRAM"))?;
        video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(span(start))
            .ok_or_else(|| data_failure(Some(seed.index), "ribs origin destination"))?
            .copy_from_slice(words);
    }
    Ok(())
}

pub(crate) fn compare(
    frame: Frame<'_>,
    state: &played::State,
    video: &game::state::video::Video,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    if frame
        .witnesses
        .ribs
        .iter()
        .any(|window| window.contains(frame.place))
    {
        compare_ribs(frame, state, video, ObservationLanes { expected, actual })
    } else {
        Ok(())
    }
}

fn compare_ribs(
    frame: Frame<'_>,
    state: &played::State,
    video: &game::state::video::Video,
    ObservationLanes { expected, actual }: ObservationLanes<&mut Vec<Observation>>,
) -> Result<(), Outcome> {
    let record = frame.current;
    let ridley = state
        .station
        .actors
        .last_ridley()
        .ok_or_else(|| data_failure(Some(frame.cut), BEAT_FIELD))?;
    expected.extend(clock_fields(decode_clock(&record.wram)?)?);
    actual.extend(clock_fields(ridley.ribs)?);
    let tiles = picture(record)?;
    for (field, start) in [UPPER_FIELD, LOWER_FIELD].into_iter().zip(STRIP_STARTS) {
        expected.push(strip(field, start, &tiles, &record.vram)?);
        actual.push(strip(field, start, &tiles, video.memory.vram.as_slice())?);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
