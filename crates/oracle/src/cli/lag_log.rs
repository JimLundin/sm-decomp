const MAGIC: &[u8; 8] = b"SMLAGLOG";
const VERSION: u16 = 2;
const RECORD: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LagFrame {
    pub frame_counter: u16,
    pub nmi_counter: u16,
    pub input: FrameInput,
    pub game_state: u16,
    pub room: u16,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameInput {
    Read,
    Unread,
}

pub(super) fn check_coverage(rows: usize, frames: std::ops::Range<usize>) -> Result<(), String> {
    if !frames.is_empty() && rows < frames.end {
        Err(format!(
            "lag log ends at movie frame {rows}, need frame {}",
            frames.end
        ))
    } else {
        Ok(())
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Vec<LagFrame>, String> {
    let body = bytes
        .strip_prefix(MAGIC.as_slice())
        .ok_or("not an lsnes lag log")?;
    let (&version, frames_bytes) = body.split_first_chunk::<2>().ok_or("no version")?;
    let recorded_version = u16::from_le_bytes(version);
    if recorded_version == VERSION {
        Ok(())
    } else {
        Err(format!(
            "lag log version {recorded_version}, this oracle reads {VERSION}"
        ))
    }?;
    let (records, rest) = frames_bytes.as_chunks::<RECORD>();
    match (rest, records) {
        ([], [_, ..]) => Ok(()),
        ([], []) => Err("no frames".to_owned()),
        ([_, ..], _) => Err(format!("{} bytes after the last whole record", rest.len())),
    }?;
    records
        .iter()
        .zip(1u32..)
        .map(|(record, frame)| decode(record, frame))
        .collect()
}

fn decode(record: &[u8; RECORD], expected: u32) -> Result<LagFrame, String> {
    let &[
        f0,
        f1,
        f2,
        f3,
        c0,
        c1,
        n0,
        n1,
        l0,
        l1,
        g0,
        g1,
        r0,
        r1,
        x0,
        x1,
        y0,
        y1,
    ] = record;
    if u32::from_le_bytes([f0, f1, f2, f3]) == expected {
        let input = match &[l0, l1] {
            b"RD" => Ok(FrameInput::Read),
            b"LG" => Ok(FrameInput::Unread),
            _ => Err(format!("record {expected}: unknown input tag")),
        }?;
        Ok(LagFrame {
            frame_counter: u16::from_le_bytes([c0, c1]),
            nmi_counter: u16::from_le_bytes([n0, n1]),
            input,
            game_state: u16::from_le_bytes([g0, g1]),
            room: u16::from_le_bytes([r0, r1]),
            x: u16::from_le_bytes([x0, x1]),
            y: u16::from_le_bytes([y0, y1]),
        })
    } else {
        Err(format!("record {expected}: not movie frame {expected}"))
    }
}
