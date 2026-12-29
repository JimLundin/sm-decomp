use crate::replay::{compare::Observation, data_failure, read_le_word, result::Outcome};
use actors::bosses::ridley::getaway::progress::{FlybyBabyBeat, FlybyWingBeat};
use data::assets::ridley_flyby::MAP_SIDE;
use game::state::video::{BgMode, CgramWord, Mode7Select, Registers, SCROLL_BITS, Video};
use oracle_record::FrameRecord;

mod picture;
pub(super) use picture::Picture;

const FLYBY_COLOURS: std::ops::Range<usize> = 81..96;

const PHASE: usize = 0x0fa8;
const READY: u16 = 0xaa11;
const FLYING: u16 = 0xaa4f;
const WARNING: u16 = 0xc04e;
const WARNING_PHASE: usize = 0x0fb2;

const TILES: [core::ops::Range<usize>; 8] = [
    0x504..0x506,
    0x584..0x586,
    0x00b..0x00f,
    0x080..0x08e,
    0x100..0x10e,
    0x181..0x18d,
    0x201..0x210,
    0x280..0x290,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Ready {
        baby: BabyBeat,
        wings: WingBeat,
    },
    Flying {
        shown: u16,
        scroll: [i16; 2],
        turn: u16,
        baby: BabyBeat,
        wings: WingBeat,
    },
    Warning,
}

pub(super) fn state(record: &FrameRecord) -> Result<Option<State>, Outcome> {
    let read = |at| word(&record.wram, at);
    Ok(match read(PHASE)? {
        READY => Some(State::Ready {
            baby: BabyBeat::read(read(0x802c)?),
            wings: WingBeat::read(read(0x802e)?),
        }),
        FLYING => Some(State::Flying {
            shown: read(0x8026)? / 2,
            scroll: [signed(read(0x8028)?), signed(read(0x802a)?)],
            turn: read(0x7814)?,
            baby: BabyBeat::read(read(0x802c)?),
            wings: WingBeat::read(read(0x802e)?),
        }),
        WARNING if read(WARNING_PHASE)? == 0 => Some(State::Warning),
        _ => None,
    })
}

pub(super) struct Expected {
    pub(super) picture: Picture,
    pub(super) fields: Vec<Observation>,
}

pub(super) fn expected(
    previous: &FrameRecord,
    current: &FrameRecord,
    own: State,
) -> Result<Expected, Outcome> {
    let display = display(current)?;
    let picture = Picture::read(current, &display)?;
    let read = |at| word(&current.wram, at);
    let mut fields = owned(own)?;
    fields.extend(plane(&display, affine_scroll(current)?)?);
    if matches!(own, State::Flying { .. }) {
        fields.push(Observation::quantity(
            "ridley.flyby.zoom",
            i64::from(read(0x8020)?),
        ));
    }
    let push = if read(0x0a5a)? == 0xe12e && word(&previous.wram, 0x0a5a)? != 0xe12e {
        PushOffer::Push
    } else {
        PushOffer::Unchanged
    };
    fields.push(push.observation()?);
    fields.extend(picture.tiles(&current.vram)?);
    fields.push(picture.colours(&current.cgram)?);
    let before = byte(&previous.wram, 0x0647)?;
    let after = byte(&current.wram, 0x0647)?;
    let sound = if before != after
        && byte(
            &current.wram,
            0x0666_usize.saturating_add(usize::from(before)),
        )? == 0x4e
    {
        SoundOffer::Flyby
    } else {
        SoundOffer::Quiet
    };
    fields.push(sound.observation()?);
    Ok(Expected { picture, fields })
}

pub(super) fn display(record: &FrameRecord) -> Result<Registers, Outcome> {
    let published = crate::ppu::registers(&record.ppu);
    Ok(Registers {
        mode: BgMode(byte(&record.wram, 0x07ec)?),
        ..published
    })
}

#[derive(serde::Serialize)]
pub(in crate::replay::played) enum PushOffer {
    Unchanged,
    Push,
}

impl PushOffer {
    pub(in crate::replay::played) fn observation(&self) -> Result<Observation, Outcome> {
        Observation::encoded("ridley.flyby.push", self)
    }
}

#[derive(serde::Serialize)]
pub(in crate::replay::played) enum SoundOffer {
    Quiet,
    Flyby,
}

impl SoundOffer {
    pub(in crate::replay::played) fn observation(&self) -> Result<Observation, Outcome> {
        Observation::encoded("ridley.flyby.sound", self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) enum BabyBeat {
    Beat(FlybyBabyBeat),
    Unrecognized(u16),
}

impl BabyBeat {
    const fn read(word: u16) -> Self {
        match word {
            0 => Self::Beat(FlybyBabyBeat::First),
            1 => Self::Beat(FlybyBabyBeat::ToThird),
            2 => Self::Beat(FlybyBabyBeat::Third),
            3 => Self::Beat(FlybyBabyBeat::ToFirst),
            other => Self::Unrecognized(other),
        }
    }
}

#[derive(serde::Serialize)]
enum Phase {
    Ready,
    Flying,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) enum WingBeat {
    Beat(FlybyWingBeat),
    Unrecognized(u16),
}

impl WingBeat {
    const fn read(word: u16) -> Self {
        match word {
            0 => Self::Beat(FlybyWingBeat::First),
            1 => Self::Beat(FlybyWingBeat::Second),
            other => Self::Unrecognized(other),
        }
    }
}

struct Pose {
    phase: Phase,
    shown: u16,
    scroll: [i16; 2],
    turn: u16,
    baby: BabyBeat,
    wings: WingBeat,
}

impl Pose {
    const fn stationary(phase: Phase, baby: BabyBeat, wings: WingBeat) -> Self {
        Self {
            phase,
            shown: 0,
            scroll: [0, 0],
            turn: 0,
            baby,
            wings,
        }
    }

    const fn at(state: State) -> Self {
        match state {
            State::Ready { baby, wings } => Self::stationary(Phase::Ready, baby, wings),
            State::Flying {
                shown,
                scroll,
                turn,
                baby,
                wings,
            } => Self {
                phase: Phase::Flying,
                shown,
                scroll,
                turn,
                baby,
                wings,
            },
            State::Warning => Self::stationary(
                Phase::Warning,
                BabyBeat::Beat(FlybyBabyBeat::First),
                WingBeat::Beat(FlybyWingBeat::First),
            ),
        }
    }
}

pub(super) fn owned(state: State) -> Result<Vec<Observation>, Outcome> {
    let Pose {
        phase,
        shown,
        scroll,
        turn,
        baby,
        wings,
    } = Pose::at(state);
    Ok(Vec::from([
        Observation::encoded("ridley.flyby.phase", &phase)?,
        Observation::quantity("ridley.flyby.shown", i64::from(shown)),
        words("ridley.flyby.position", scroll.map(bits)),
        Observation::quantity("ridley.flyby.turn", i64::from(turn)),
        Observation::encoded("ridley.flyby.baby", &baby)?,
        Observation::encoded("ridley.flyby.wings", &wings)?,
    ]))
}

fn affine_scroll(record: &FrameRecord) -> Result<[u16; 2], Outcome> {
    Ok([word(&record.wram, 0xb1)?, word(&record.wram, 0xb3)?])
}

#[derive(serde::Serialize)]
enum RoomPicture {
    Flyby,
    Room,
    Unrecognized(u8),
}

impl RoomPicture {
    const fn read(mode: BgMode) -> Self {
        let BgMode(bits) = mode;
        if mode.is_mode7() {
            Self::Flyby
        } else {
            match BgMode(bits & 15) {
                BgMode::TILED => Self::Room,
                BgMode(value) => Self::Unrecognized(value),
            }
        }
    }
}

#[derive(serde::Serialize)]
enum OutsidePicture {
    Wrap,
    Transparent,
    TileZero,
}

#[derive(serde::Serialize)]
struct Aperture {
    outside: OutsidePicture,
    flip: types::Flip,
}

impl Aperture {
    const fn read(select: u8) -> Self {
        let outside = match select & 0xc0 {
            0x80 => OutsidePicture::Transparent,
            0xc0 => OutsidePicture::TileZero,
            _ => OutsidePicture::Wrap,
        };
        let flip = match select & 3 {
            1 => types::Flip::Across,
            2 => types::Flip::Down,
            3 => types::Flip::Both,
            _ => types::Flip::None,
        };
        Self { outside, flip }
    }
}

fn plane(display: &Registers, affine_scroll: [u16; 2]) -> Result<Vec<Observation>, Outcome> {
    let picture = RoomPicture::read(display.mode);
    let [scroll, ..] = display.scroll;
    let plane = Observation::encoded("ridley.flyby.plane", &picture)?;
    let affine = match picture {
        RoomPicture::Flyby => Some(AffinePlane::read(display, affine_scroll)?),
        RoomPicture::Room | RoomPicture::Unrecognized(_) => None,
    };
    let position: Vec<u16> = [scroll.x & SCROLL_BITS, scroll.y & SCROLL_BITS]
        .into_iter()
        .chain(affine.iter().flat_map(|flyby| flyby.offsets))
        .collect();
    Ok(std::iter::once(plane)
        .chain(affine.into_iter().flat_map(|flyby| flyby.fields))
        .chain([words("ridley.flyby.scroll", position)])
        .collect())
}

struct AffinePlane {
    offsets: [u16; 2],
    fields: [Observation; 3],
}

impl AffinePlane {
    fn read(display: &Registers, affine_scroll: [u16; 2]) -> Result<Self, Outcome> {
        let Mode7Select(select) = display.mode7.select;
        Ok(Self {
            offsets: offsets(affine_scroll, display.mode7.centre).map(bits),
            fields: [
                Observation::encoded("ridley.flyby.aperture", &Aperture::read(select))?,
                words(
                    "ridley.flyby.pivot",
                    display.mode7.centre.map(|axis| bits(axis) & 0x1fff),
                ),
                words("ridley.flyby.coefficients", display.mode7.matrix.map(bits)),
            ],
        })
    }
}

pub(super) fn latched_plane(video: &Video) -> Result<Vec<Observation>, Outcome> {
    let [scroll, ..] = video.batch.registers.scroll;
    plane(&video.committed, [scroll.x, scroll.y])
}

pub(super) fn published(video: &Video, picture: &Picture) -> Result<Vec<Observation>, Outcome> {
    let mut fields = latched_plane(video)?;
    fields.extend(picture.tiles(video.memory.vram.as_slice())?);
    fields.push(picture.colours(&video.memory.cgram.map(|CgramWord(word)| word))?);
    Ok(fields)
}

pub(super) fn seed_tiles(vram: &mut [u16], seed: &FrameRecord) -> Result<(), Outcome> {
    let bad = || data_failure(Some(seed.index), "Ridley flyby origin VRAM");
    for range in TILES {
        vram.get_mut(range.clone())
            .ok_or_else(bad)?
            .copy_from_slice(seed.vram.get(range).ok_or_else(bad)?);
    }
    Ok(())
}

fn offsets(scroll: [u16; 2], centre: [i16; 2]) -> [i16; 2] {
    let clip = |position: u16, pivot: i16| {
        let difference = ((position << 3).cast_signed() >> 3).wrapping_sub((pivot << 3) >> 3);
        if difference & 0x2000 == 0 {
            difference & 0x03ff
        } else {
            difference | !0x03ff
        }
    };
    let [x, y] = scroll;
    let [centre_x, centre_y] = centre;
    [clip(x, centre_x), clip(y, centre_y)]
}

pub(crate) fn words(field: &str, values: impl IntoIterator<Item = u16>) -> Observation {
    Observation {
        field: field.into(),
        bytes: values.into_iter().flat_map(u16::to_le_bytes).collect(),
    }
}

const fn signed(word: u16) -> i16 {
    i16::from_le_bytes(word.to_le_bytes())
}

const fn bits(word: i16) -> u16 {
    u16::from_le_bytes(word.to_le_bytes())
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    read_le_word(wram, at).ok_or_else(|| data_failure(None, "Ridley flyby observation"))
}

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "Ridley flyby observation"))
}
