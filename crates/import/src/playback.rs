use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use core::num::NonZeroU16;
use data::assets::playback::{PadHold, ScenePad};
use scenes::playback::{PadAction, PadSample};

pub fn import(rom: Lorom<'_>) -> Result<ScenePad, Refused> {
    let read = Reader::new(rom, "intro battle input");
    Ok(ScenePad {
        battle: timeline(read, 0x8694, 17, Stop::AnyInput)?,
        approach: timeline(
            read.record("discovery approach input"),
            0x860d,
            2,
            Stop::WalkingLeft,
        )?,
        watch: timeline(
            read.record("discovery watch input"),
            0x8623,
            5,
            Stop::WalkingLeft,
        )?,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    AnyInput,
    WalkingLeft,
}

fn timeline(
    read: Reader<'_>,
    start: u16,
    entries: u16,
    stop: Stop,
) -> Result<Vec<PadHold>, Refused> {
    let mut holds = Vec::with_capacity(usize::from(entries));

    for entry in 0..entries {
        let at = Place {
            bank: 0x91,
            offset: start.wrapping_add(entry.wrapping_mul(6)),
        };
        let stop_at_entry = if stop == Stop::WalkingLeft && entry == entries.saturating_sub(1) {
            Stop::WalkingLeft
        } else {
            Stop::AnyInput
        };
        holds.push(read_hold(read, at, stop_at_entry)?);
    }

    Ok(holds)
}

fn read_hold(read: Reader, at: Place, stop: Stop) -> Result<PadHold, Refused> {
    let bytes = read.array(at)?;
    let [d0, d1, h0, h1, p0, p1] = bytes;
    let turns = NonZeroU16::new(u16::from_le_bytes([d0, d1]))
        .filter(|turns| turns.get() < 0x8000)
        .ok_or_else(|| read.refused(Why::Range))?;
    let sample = sample(u16::from_le_bytes([h0, h1]), u16::from_le_bytes([p0, p1]))
        .ok_or_else(|| read.refused(Why::Layout))?;
    if stop == Stop::WalkingLeft && sample.held != PadSample::walking_left().held {
        Err(read.refused(Why::Layout))
    } else {
        Ok(PadHold { turns, sample })
    }
}

struct PadBinding {
    bit: u16,
    action: PadAction,
}

const BINDINGS: [PadBinding; 4] = [
    PadBinding {
        bit: 0x0200,
        action: PadAction::Left,
    },
    PadBinding {
        bit: 0x0080,
        action: PadAction::Jump,
    },
    PadBinding {
        bit: 0x0040,
        action: PadAction::Fire,
    },
    PadBinding {
        bit: 0x0010,
        action: PadAction::AimUp,
    },
];

fn sample(held: u16, pressed: u16) -> Option<PadSample> {
    let supported = BINDINGS.iter().fold(0, |mask, binding| mask | binding.bit);
    if (held & !supported) != 0 || (pressed & !held) != 0 {
        None
    } else {
        Some(PadSample {
            held: actions(held),
            pressed: actions(pressed),
        })
    }
}

fn actions(bits: u16) -> types::Set<PadAction> {
    BINDINGS
        .into_iter()
        .filter(|binding| bits & binding.bit != 0)
        .map(|binding| binding.action)
        .collect()
}
