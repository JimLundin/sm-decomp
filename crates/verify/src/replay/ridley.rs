use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, SlotField, WramWord};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::baby::{Baby, BabyFigure};
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::wings::{FightWings, WingCount};
use actors::bosses::ridley::flight::{HoverRuns, Speed};
use actors::bosses::ridley::phase::{Attack, CoastRuns, FlightPhase, RidleyPhase};
use actors::bosses::ridley::picture_program::{PictureHold, PictureProgramKind, RidleyPicture};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::tail::TailCurl;
use actors::bosses::ridley::tail::flight::{
    FlightTail, LagCount, SwingLag, SwingPace, SwingWay, SwishRuns, TailAngle, TailLength,
    TailMark, TailSegment,
};
use actors::bosses::ridley::wait::RidleyWait;
use actors::bosses::ridley::waking::{ReadyWait, RidleyContent, RoarWait};
use core::num::{NonZeroU16, Wrapping};
use types::program::Step;
use types::{Pair, Px};

const SPECIES: u16 = 0xE13F;
const SLOTS: u16 = 32;

const BABY_LIST: WramWord = WramWord {
    name: "CERES_RIDLEY_BABY_LIST",
    offset: 0x7806,
};
const BABY_RUNS: WramWord = WramWord {
    name: "CERES_RIDLEY_BABY_RUNS",
    offset: 0x7808,
};
const BABY_X: WramWord = WramWord {
    name: "CERES_RIDLEY_BABY_X",
    offset: 0x8804,
};
const BABY_Y: WramWord = WramWord {
    name: "CERES_RIDLEY_BABY_Y",
    offset: 0x8808,
};
const MOVING: WramWord = WramWord {
    name: "CERES_RIDLEY_MOVING",
    offset: 0x7804,
};
const ROARING: WramWord = WramWord {
    name: "CERES_RIDLEY_ROARING",
    offset: 0x781E,
};

const TAIL_CURL: WramWord = WramWord {
    name: "CERES_RIDLEY_TAIL_CURL",
    offset: 0x201E,
};
const TAIL_SEGMENT_X: u16 = 0x202C;
const TAIL_SEGMENT_STRIDE: u16 = 0x14;
const TAIL_SEGMENTS: u16 = 7;
const FLIGHT_LENGTH_CAPS: [u16; 7] = [512, 6144, 6144, 5632, 5632, 4608, 1280];

const INTANGIBLE: u16 = 0x0400;
const BODY_SET_BYTES: u16 = 22;

const BABY_NEW: u16 = 0xBF31;
const FIDGET: [u16; 8] = [
    0xBF35, 0xBF39, 0xBF3D, 0xBF41, 0xBF49, 0xBF4D, 0xBF51, 0xBF55,
];
const GLOW: u16 = 0xBF61;
const GLOW_STRIDE: u16 = 8;
const GLOW_FIGURES: usize = 12;

const ROAR_FIGURES: [u16; 5] = [0xE698, 0xE69E, 0xE6A2, 0xE6A6, 0xE6AC];
const TAKEOFF_FIGURES: [u16; 5] = [0xE925, 0xE92F, 0xE939, 0xE93F, 0xE943];

const HOVER_RUNS: WramWord = WramWord {
    name: "CERES_RIDLEY_HOVER_RUNS",
    offset: 0x7800,
};

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

fn read(wram: &[u8], at: WramWord) -> Result<u16, Outcome> {
    at.read(wram)
        .map_err(|_| data_failure(None, "Ceres Ridley observation"))
}

fn slot_word(wram: &[u8], slot: u16, field: SlotField) -> Result<u16, Outcome> {
    source::ENEMY_DATA
        .word(field, slot)
        .and_then(|field| field.read(wram))
        .map_err(|_| data_failure(None, "Ceres Ridley observation"))
}

fn slot(wram: &[u8]) -> Result<Option<u16>, Outcome> {
    for slot in 0..SLOTS {
        if slot_word(wram, slot, source::ENEMY_SPECIES)? == SPECIES {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

pub(crate) fn placed(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(slot(wram)?.is_some())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shows {
    tangible: u8,
    moving: u8,
    roaring: u8,
}

impl Shows {
    fn of(ridley: &CeresRidley, content: &RidleyContent) -> Self {
        let phase = ridley.phase;
        Self {
            tangible: u8::from(phase.tangible() || flyby_holds_body(phase)),
            moving: u8::from(phase.moving() || flyby_holds_body(phase)),
            roaring: u8::from(ridley.roaring(content)),
        }
    }
}

const fn flyby_holds_body(phase: RidleyPhase) -> bool {
    matches!(
        phase,
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::FlyingPast(_)
                | actors::bosses::ridley::getaway::progress::GetawayState::WarningReady
        )
    )
}

pub(crate) fn seed(wram: &[u8], content: &RidleyContent) -> Result<Option<CeresRidley>, Outcome> {
    let Some(slot) = slot(wram)? else {
        return Ok(None);
    };
    let cut = Cut::read(wram, slot)?;
    let seen = presentation(wram, slot, cut.phase, content)?;
    let picture = seen
        .picture
        .map(|picture| picture.restore(content))
        .transpose()?;
    let baby = match seen.baby_figure {
        Some((figure, runs)) => {
            Baby::from_legacy(figure, runs, seen.baby_position, &content.baby_program)
                .ok_or_else(|| unsupported("Ceres baby runs observation"))?
        }
        None => Baby::NEW,
    };
    let ridley = CeresRidley {
        clock: actors::clock::ActorClock {
            count: slot_word(wram, slot, source::ENEMY_FRAME_COUNTER)?,
            shake: slot_word(wram, slot, source::ENEMY_SHAKE_TIMER)?,
        },
        wings: fight_wings(wram)?,
        ribs: super::played::ridley_ribs::decode_clock(wram)?,
        phase: cut.phase,
        look: if picture.is_none() { seen.look } else { None },
        position: cut.position,
        fraction: cut.fraction,
        speed: cut.speed,
        picture,
        hover_runs: cut.hover_runs,
        baby,
        flight_tail: cut.flight_tail,
        curl: cut.curl,
    };
    ridley
        .restore(content)
        .map(Some)
        .ok_or_else(|| unsupported("Ceres Ridley seed state"))
}

struct Cut {
    phase: RidleyPhase,
    position: Pair<Px>,
    fraction: Pair<u8>,
    speed: Pair<Speed>,
    hover_runs: HoverRuns,
    flight_tail: Option<FlightTail>,
    curl: TailCurl,
}

impl Cut {
    fn read(wram: &[u8], slot: u16) -> Result<Self, Outcome> {
        let phase = phase(wram, slot)?;
        let [_, speed_x, speed_y, ..] = source::ENEMY_AI_VARIABLES;
        let fraction = |field| match slot_word(wram, slot, field)?.to_be_bytes() {
            [high, 0] => Ok(high),
            [_, _] => Err(unsupported("Ceres Ridley fraction observation")),
        };
        Ok(Self {
            phase,
            position: Pair {
                x: Wrapping(slot_word(wram, slot, source::ENEMY_X_POS)?),
                y: Wrapping(slot_word(wram, slot, source::ENEMY_Y_POS)?),
            },
            fraction: Pair {
                x: fraction(source::ENEMY_X_SUBPOS)?,
                y: fraction(source::ENEMY_Y_SUBPOS)?,
            },
            speed: Pair {
                x: Wrapping(slot_word(wram, slot, speed_x)?.cast_signed()),
                y: Wrapping(slot_word(wram, slot, speed_y)?.cast_signed()),
            },
            hover_runs: u8::try_from(read(wram, HOVER_RUNS)?)
                .ok()
                .and_then(HoverRuns::new)
                .ok_or_else(|| unsupported("Ceres Ridley hover observation"))?,
            flight_tail: if has_flown(phase) {
                Some(flight_tail(wram)?)
            } else {
                None
            },
            curl: u8::try_from(read(wram, TAIL_CURL)?)
                .ok()
                .and_then(TailCurl::new)
                .ok_or_else(|| unsupported("Ceres Ridley tail curl observation"))?,
        })
    }

    const fn of(ridley: &CeresRidley) -> Self {
        Self {
            phase: ridley.phase,
            position: ridley.position,
            fraction: ridley.fraction,
            speed: ridley.speed,
            hover_runs: ridley.hover_runs,
            flight_tail: ridley.flight_tail,
            curl: ridley.curl,
        }
    }
}

const fn has_flown(phase: RidleyPhase) -> bool {
    !matches!(
        phase,
        RidleyPhase::Holding
            | RidleyPhase::Waiting { .. }
            | RidleyPhase::Awake
            | RidleyPhase::EyeFading { .. }
            | RidleyPhase::BodyFading { .. }
            | RidleyPhase::ReadyToRoar { .. }
            | RidleyPhase::Roaring { .. }
    )
}

fn presentation(
    wram: &[u8],
    slot: u16,
    phase: RidleyPhase,
    content: &RidleyContent,
) -> Result<Presentation, Outcome> {
    let program = if matches!(phase, RidleyPhase::Roaring { .. }) {
        Some(PictureProgramKind::Roar)
    } else if has_flown(phase) {
        Some(PictureProgramKind::Takeoff)
    } else {
        None
    };
    let picture = program
        .map(|kind| picture(wram, slot, kind, content))
        .transpose()?;
    let baby_figure = baby_figure(wram)?;
    let baby_position = baby_figure
        .map(|_| {
            Ok(Pair {
                x: Wrapping(read(wram, BABY_X)?),
                y: Wrapping(read(wram, BABY_Y)?),
            })
        })
        .transpose()?;
    Ok(Presentation {
        flags: Shows {
            tangible: u8::from(slot_word(wram, slot, source::ENEMY_PROPERTIES)? & INTANGIBLE == 0),
            moving: u8::from(read(wram, MOVING)? == 1),
            roaring: u8::from(read(wram, ROARING)? != 0),
        },
        look: read_look(wram, slot)?,
        picture,
        baby_figure,
        baby_position,
    })
}

fn read_look(wram: &[u8], slot: u16) -> Result<Option<RidleyLook>, Outcome> {
    Ok(match slot_word(wram, slot, source::ENEMY_SPRITEMAP)? {
        0x804F => None,
        0xE983 => Some(RidleyLook::Rest),
        0xE9C7 => Some(RidleyLook::Open),
        0xE9E9 => Some(RidleyLook::Wide),
        0xEA4F => Some(RidleyLook::TakeOff1),
        0xEA71 => Some(RidleyLook::TakeOff2),
        _ => return Err(unsupported("Ceres Ridley look observation")),
    })
}

fn fight_wings(wram: &[u8]) -> Result<FightWings, Outcome> {
    let clock = |name, offset| {
        let value = read(wram, WramWord { name, offset })?;
        u8::try_from(value).map_err(|_| unsupported("Ceres Ridley wing clock observation"))
    };
    Ok(FightWings {
        beat: WingBeat::new(clock("CERES_RIDLEY_WING_BEAT", 0x780e)?)
            .ok_or_else(|| unsupported("Ceres Ridley wing beat observation"))?,
        remaining: WingCount::new(clock("CERES_RIDLEY_WING_REMAINING", 0x7812)?)
            .ok_or_else(|| unsupported("Ceres Ridley wing count observation"))?,
    })
}

fn tail_segments(wram: &[u8], phase: RidleyPhase) -> Result<Vec<Tail>, Outcome> {
    (0..TAIL_SEGMENTS)
        .map(|segment| {
            if !phase.tail_at_rest() && !phase.moving() && !flyby_holds_body(phase) {
                return Ok(None);
            }
            let x = TAIL_SEGMENT_X.wrapping_add(segment.wrapping_mul(TAIL_SEGMENT_STRIDE));
            let word = |offset| {
                read(
                    wram,
                    WramWord {
                        name: "CERES_RIDLEY_TAIL_SEGMENT",
                        offset,
                    },
                )
            };
            Ok(Some(Pair {
                x: Wrapping(word(x)?),
                y: Wrapping(word(x.wrapping_add(2))?),
            }))
        })
        .collect()
}

type Tail = Option<Pair<Px>>;

fn modelled_tail_segments(ridley: &CeresRidley) -> Vec<Tail> {
    if let Some(tail) = ridley.flight_tail {
        return tail.places().map(Some).into();
    }
    (0..TAIL_SEGMENTS).map(|_| ridley.tail()).collect()
}

fn flight_tail(wram: &[u8]) -> Result<FlightTail, Outcome> {
    let bad = || unsupported("Ceres Ridley flight tail observation");
    let word = |offset| {
        read(
            wram,
            WramWord {
                name: "CERES_RIDLEY_FLIGHT_TAIL",
                offset,
            },
        )
    };
    let pace = match word(0x2014)? {
        1 => SwingPace::Slow,
        2 => SwingPace::Quick,
        8 => SwingPace::Whip,
        _ => return Err(bad()),
    };
    let mark = word(0x201A)?;
    let mark = if mark.cast_signed() < 0 {
        None
    } else {
        Some(TailMark::new(TailAngle(mark)).ok_or_else(bad)?)
    };
    if word(0x201C)?.cast_signed() >= 0 {
        return Err(bad());
    }
    let swish = u8::try_from(word(0x781C)?)
        .ok()
        .and_then(SwishRuns::new)
        .ok_or_else(bad)?;
    let segments = (0..TAIL_SEGMENTS)
        .zip(FLIGHT_LENGTH_CAPS)
        .map(|(index, cap)| {
            let base = 0x2020_u16.wrapping_add(index.wrapping_mul(TAIL_SEGMENT_STRIDE));
            let get = |offset| word(base.wrapping_add(offset));
            let lag = match get(2)? {
                u16::MAX => SwingLag::Passed,
                count => SwingLag::Counting(
                    u8::try_from(count)
                        .ok()
                        .and_then(LagCount::new)
                        .ok_or_else(bad)?,
                ),
            };
            let length = get(6)?;
            if length > cap {
                return Err(bad());
            }
            let stretching = match get(8)? {
                0 => false,
                3072 => true,
                _ => return Err(bad()),
            };
            Ok(TailSegment {
                swing: (get(0)?.cast_signed() < 0).into(),
                lag,
                way: if get(4)?.cast_signed() < 0 {
                    SwingWay::Ahead
                } else {
                    SwingWay::Back
                },
                length: TailLength::new(length).ok_or_else(bad)?,
                stretch: stretching.into(),
                angle: TailAngle(get(10)?),
                place: Pair {
                    x: Wrapping(get(12)?),
                    y: Wrapping(get(14)?),
                },
                offset: Pair {
                    x: get(16)?.cast_signed(),
                    y: get(18)?.cast_signed(),
                },
            })
        })
        .collect::<Result<Vec<_>, Outcome>>()?
        .try_into()
        .map_err(|_| bad())?;
    Ok(FlightTail {
        pace,
        mark,
        swish,
        segments,
    })
}

fn phase(wram: &[u8], slot: u16) -> Result<RidleyPhase, Outcome> {
    let [function, .., count, wait] = source::ENEMY_AI_VARIABLES;
    let count = slot_word(wram, slot, count)?;
    let wait = slot_word(wram, slot, wait)?;
    Ok(match slot_word(wram, slot, function)? {
        0xA35B => RidleyPhase::Holding,
        0xA377 => RidleyPhase::Waiting {
            wait: RidleyWait::new(wait).ok_or_else(wait_unsupported)?,
        },
        0xA389 => match NonZeroU16::new(count) {
            None => RidleyPhase::Awake,
            Some(steps) if count < 0x8000 => RidleyPhase::EyeFading { steps },
            Some(_) => return Err(unsupported("Ceres Ridley eye observation")),
        },
        0xA3DF if count % BODY_SET_BYTES == 0 => RidleyPhase::BodyFading {
            sets: count / BODY_SET_BYTES,
            runs: runs(wait)?,
        },
        0xA3DF => return Err(unsupported("Ceres Ridley body observation")),
        0xA455 => RidleyPhase::ReadyToRoar {
            wait: ReadyWait::new(runs(wait)?).ok_or_else(wait_unsupported)?,
        },
        0xA478 => RidleyPhase::Roaring {
            wait: RoarWait::new(runs(wait)?).ok_or_else(wait_unsupported)?,
        },
        0xA354 => RidleyPhase::InFlight(FlightPhase::TakingOff),
        0xA6AF => RidleyPhase::InFlight(FlightPhase::Rising),
        0xA6C8 => RidleyPhase::InFlight(FlightPhase::Slowing),
        0xA6E8 => RidleyPhase::InFlight(FlightPhase::Hovering),
        0xA782 => RidleyPhase::Attacking(Attack::Fireballs),
        0xA83C => RidleyPhase::Attacking(Attack::Lunge),
        0xA88D => RidleyPhase::Attacking(Attack::Swoop),
        0xA971 => RidleyPhase::Retreating,
        0xA9A0 => {
            RidleyPhase::CoastingAbove(CoastRuns::new(runs(wait)?).ok_or_else(wait_unsupported)?)
        }
        code @ (0xAA11 | 0xAA4F | 0xC04E | 0xAA50) => return getaway(wram, code),
        0xBD9A => RidleyPhase::FakeRetreat,
        _ => return Err(unsupported("Ceres Ridley phase observation")),
    })
}

fn getaway(wram: &[u8], code: u16) -> Result<RidleyPhase, Outcome> {
    use actors::bosses::ridley::getaway::progress::{
        FlybyBabyBeat, FlybyBeats, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState,
    };
    let get = |offset| {
        read(
            wram,
            WramWord {
                name: "Ceres Ridley flyby state",
                offset,
            },
        )
    };
    let bad = || unsupported("Ceres Ridley flyby observation");
    if matches!(code, 0xc04e | 0xaa50) {
        return Ok(RidleyPhase::Getaway(GetawayState::WarningReady));
    }
    let baby = match get(0x802c)? {
        0 => FlybyBabyBeat::First,
        1 => FlybyBabyBeat::ToThird,
        2 => FlybyBabyBeat::Third,
        3 => FlybyBabyBeat::ToFirst,
        _ => return Err(bad()),
    };
    let wings = match get(0x802e)? {
        0 => FlybyWingBeat::First,
        1 => FlybyWingBeat::Second,
        _ => return Err(bad()),
    };
    let beats = FlybyBeats { baby, wings };
    let state = if code == 0xaa11 {
        GetawayState::GetawayReady(beats)
    } else {
        let count = get(0x8026)?;
        if !count.is_multiple_of(2) {
            return Err(bad());
        }
        GetawayState::FlyingPast(FlybyProgress {
            shown: core::num::NonZeroUsize::new(usize::from(count / 2)).ok_or_else(bad)?,
            scroll: Pair {
                x: get(0x8028)?.cast_signed(),
                y: get(0x802a)?.cast_signed(),
            },
            turn: FlybyTurn(get(0x7814)?),
            beats,
        })
    };
    Ok(RidleyPhase::Getaway(state))
}

fn wait_unsupported() -> Outcome {
    unsupported("Ceres Ridley wait observation")
}

fn runs(wait: u16) -> Result<u8, Outcome> {
    u8::try_from(wait).map_err(|_| wait_unsupported())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PictureReading {
    program: PictureProgramKind,
    figure: usize,
    runs: Option<u16>,
}

impl PictureReading {
    fn restore(self, content: &RidleyContent) -> Result<RidleyPicture, Outcome> {
        let progress = content
            .picture_program(self.program)
            .progress_at_figure(self.figure, self.runs)
            .ok_or_else(|| unsupported("Ceres Ridley picture observation"))?;
        Ok(RidleyPicture {
            program: self.program,
            progress,
        })
    }
}

fn picture(
    wram: &[u8],
    slot: u16,
    program: PictureProgramKind,
    content: &RidleyContent,
) -> Result<PictureReading, Outcome> {
    let (labels, dependency) = match program {
        PictureProgramKind::Roar => (ROAR_FIGURES, "Ceres Ridley roar observation"),
        PictureProgramKind::Takeoff => (TAKEOFF_FIGURES, "Ceres Ridley take-off observation"),
    };
    let bad = || unsupported(dependency);
    let list = slot_word(wram, slot, source::ENEMY_INSTRUCTION)?;
    let index = labels
        .iter()
        .position(|&label| label == list)
        .ok_or_else(bad)?;
    let figure = index.saturating_add(1);
    let runs = if figure == labels.len() {
        None
    } else {
        let hold = content
            .picture_program(program)
            .rows()
            .0
            .iter()
            .filter_map(|row| match row {
                Step::Show { hold, .. } => Some(*hold),
                Step::Goto(_)
                | Step::Repeat { .. }
                | Step::Signal(_)
                | Step::Spawn(_)
                | Step::Family(_)
                | Step::End => None,
            })
            .nth(index);
        let Some(PictureHold::Timed(authored)) = hold else {
            return Err(bad());
        };
        let remaining = slot_word(wram, slot, source::ENEMY_INSTRUCTION_TIMER)?;
        if remaining == 0 {
            return Err(bad());
        }
        Some(
            authored
                .get()
                .checked_sub(remaining)
                .ok_or_else(bad)?
                .saturating_add(1),
        )
    };
    Ok(PictureReading {
        program,
        figure,
        runs,
    })
}

fn baby_figure(wram: &[u8]) -> Result<Option<(BabyFigure, u16)>, Outcome> {
    let list = read(wram, BABY_LIST)?;
    if list == BABY_NEW {
        return Ok(None);
    }
    let figure = FIDGET
        .iter()
        .position(|&entry| entry == list)
        .map(BabyFigure::Fidget)
        .or_else(|| {
            let offset = list.checked_sub(GLOW)?;
            let place = usize::from(offset / GLOW_STRIDE);
            if offset % GLOW_STRIDE == 0 && place < GLOW_FIGURES {
                Some(BabyFigure::Glow(place))
            } else {
                None
            }
        })
        .ok_or_else(|| unsupported("Ceres baby routine observation"))?;
    Ok(Some((figure, read(wram, BABY_RUNS)?)))
}

fn phase_code(phase: RidleyPhase) -> (i64, u16, u8, u16) {
    match phase {
        RidleyPhase::Holding => (0, 0, 0, 0),
        RidleyPhase::Waiting { wait } => (1, 0, 0, wait.runs()),
        RidleyPhase::Awake => (2, 0, 0, 0),
        RidleyPhase::EyeFading { steps } => (3, steps.get(), 0, 0),
        RidleyPhase::BodyFading { sets, runs } => (4, sets, runs, 0),
        RidleyPhase::ReadyToRoar { wait } => (5, 0, 0, u16::from(wait.runs())),
        RidleyPhase::Roaring { wait } => (6, 0, 0, u16::from(wait.runs())),
        RidleyPhase::InFlight(FlightPhase::TakingOff) => (7, 0, 0, 0),
        RidleyPhase::InFlight(FlightPhase::Rising) => (8, 0, 0, 0),
        RidleyPhase::InFlight(FlightPhase::Slowing) => (9, 0, 0, 0),
        RidleyPhase::InFlight(FlightPhase::Hovering) => (10, 0, 0, 0),
        RidleyPhase::Attacking(Attack::Fireballs) => (11, 0, 0, 0),
        RidleyPhase::Attacking(Attack::Lunge) => (12, 0, 0, 0),
        RidleyPhase::Attacking(Attack::Swoop) => (13, 0, 0, 0),
        RidleyPhase::Retreating => (14, 0, 0, 0),
        RidleyPhase::FakeRetreat => (15, 0, 0, 0),
        RidleyPhase::CoastingAbove(runs) => (16, 0, runs.runs(), 0),
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::GetawayReady(_),
        ) => (17, 0, 0, 0),
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::FlyingPast(_),
        ) => (18, 0, 0, 0),
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::WarningReady,
        ) => (19, 0, 0, 0),
    }
}

#[derive(Clone, Copy)]
struct Presentation {
    flags: Shows,
    look: Option<RidleyLook>,
    picture: Option<PictureReading>,
    baby_figure: Option<(BabyFigure, u16)>,
    baby_position: Option<Pair<Px>>,
}

pub(crate) fn expected(wram: &[u8], content: &RidleyContent) -> Result<Vec<Observation>, Outcome> {
    let Some(slot) = slot(wram)? else {
        return Ok(absent());
    };
    let cut = Cut::read(wram, slot)?;
    let seen = presentation(wram, slot, cut.phase, content)?;
    let tail = tail_segments(wram, cut.phase)?;
    let mut fields = observations(&cut, seen, &tail);
    if (cut.phase.tail_at_rest() || cut.phase.moving())
        && let Some(flight) = cut.flight_tail
    {
        fields.extend(places(&flight.segments.map(|segment| segment.place)));
    }
    Ok(fields)
}

pub(crate) fn actual(ridley: Option<&CeresRidley>, content: &RidleyContent) -> Vec<Observation> {
    let Some(ridley) = ridley else {
        return absent();
    };
    let picture = ridley.picture.and_then(|picture| {
        let (figure, runs) = content
            .picture_program(picture.program)
            .figure_runs(picture.progress)?;
        Some(PictureReading {
            program: picture.program,
            figure,
            runs,
        })
    });
    let baby = ridley.baby;
    let program = &content.baby_program;
    let presentation = Presentation {
        flags: Shows::of(ridley, content),
        look: ridley.look(content),
        picture,
        baby_figure: baby
            .showing(program)
            .map(|show| show.figure)
            .zip(baby.runs_shown(program)),
        baby_position: baby.position,
    };
    observations(
        &Cut::of(ridley),
        presentation,
        &modelled_tail_segments(ridley),
    )
}

fn absent() -> Vec<Observation> {
    vec![Observation::quantity("ridley.placed", 0)]
}

fn observations(cut: &Cut, seen: Presentation, tail: &[Tail]) -> Vec<Observation> {
    let mut fields = Vec::from([Observation::quantity("ridley.placed", 1)]);
    let (phase, count, runs, wait) = phase_code(cut.phase);
    let picture_code = |program| {
        seen.picture
            .filter(|picture| picture.program == program)
            .map(|picture| {
                (
                    i64::try_from(picture.figure).unwrap_or(i64::MAX),
                    picture.runs.unwrap_or(0),
                )
            })
            .unwrap_or_default()
    };
    let (figure, figure_runs) = picture_code(PictureProgramKind::Roar);
    let (takeoff, takeoff_runs) = picture_code(PictureProgramKind::Takeoff);
    let look = match seen.look {
        None => 0,
        Some(RidleyLook::Rest) => 1,
        Some(RidleyLook::Open) => 2,
        Some(RidleyLook::Wide) => 3,
        Some(RidleyLook::TakeOff1) => 4,
        Some(RidleyLook::TakeOff2) => 5,
    };
    let (routine, baby_runs) = match seen.baby_figure {
        None => (0, 0),
        Some((BabyFigure::Fidget(index), runs)) => (index.saturating_add(10), runs),
        Some((BabyFigure::Glow(index), runs)) => (index.saturating_add(20), runs),
    };
    let place = |position: Option<Pair<Px>>| {
        let Some(at) = position else { return -1 };
        (i64::from(at.x.0) << 16) | i64::from(at.y.0)
    };
    fields.extend(
        [
            ("ridley.phase", phase),
            ("ridley.count", i64::from(count)),
            ("ridley.runs", i64::from(runs)),
            ("ridley.wait", i64::from(wait)),
            ("ridley.figure", figure),
            ("ridley.figure.runs", i64::from(figure_runs)),
            ("ridley.look", look),
            ("ridley.tangible", i64::from(seen.flags.tangible)),
            ("ridley.moving", i64::from(seen.flags.moving)),
            ("ridley.roaring", i64::from(seen.flags.roaring)),
            ("ridley.position", place(Some(cut.position))),
            (
                "ridley.fraction",
                (i64::from(cut.fraction.x) << 8) | i64::from(cut.fraction.y),
            ),
            ("ridley.speed.x", i64::from(cut.speed.x.0)),
            ("ridley.speed.y", i64::from(cut.speed.y.0)),
            ("ridley.takeoff.figure", takeoff),
            ("ridley.takeoff.runs", i64::from(takeoff_runs)),
            ("ridley.hover.runs", i64::from(cut.hover_runs.get())),
            (
                "ridley.baby.routine",
                i64::try_from(routine).unwrap_or(i64::MAX),
            ),
            ("ridley.baby.runs", i64::from(baby_runs)),
            ("ridley.baby.position", place(seen.baby_position)),
            ("ridley.tail.curl", i64::from(cut.curl.get())),
        ]
        .map(|(field, value)| Observation::quantity(field, value)),
    );
    fields.extend(
        tail.iter().enumerate().map(|(segment, &at)| {
            Observation::quantity(format!("ridley.tail.{segment}"), place(at))
        }),
    );
    if let Some(tail) = &cut.flight_tail {
        observe_flight_tail(&mut fields, tail);
    }
    fields
}

fn mark_angle(tail: &FlightTail) -> i64 {
    let Some(mark) = tail.mark else { return -1 };
    i64::from(mark.angle().0)
}

fn observe_flight_tail(fields: &mut Vec<Observation>, tail: &FlightTail) {
    let swing_pace = match tail.pace {
        SwingPace::Slow => 1,
        SwingPace::Quick => 2,
        SwingPace::Whip => 8,
    };
    fields.extend([
        Observation::quantity("ridley.tail.pace", swing_pace),
        Observation::quantity("ridley.tail.mark", mark_angle(tail)),
        Observation::quantity("ridley.tail.swish", i64::from(tail.swish.get())),
    ]);
    for (index, segment) in tail.segments.iter().enumerate() {
        let lag = match segment.lag {
            SwingLag::Passed => -1,
            SwingLag::Counting(count) => i64::from(count.get()),
        };
        fields.extend(
            [
                ("swinging", i64::from(bool::from(segment.swing))),
                ("lag", lag),
                ("ahead", i64::from(segment.way == SwingWay::Ahead)),
                ("length", i64::from(segment.length.subpixels())),
                ("stretching", i64::from(bool::from(segment.stretch))),
                ("angle", i64::from(segment.angle.0)),
                ("offset.x", i64::from(segment.offset.x)),
                ("offset.y", i64::from(segment.offset.y)),
            ]
            .map(|(field, value)| {
                Observation::quantity(format!("ridley.tail.{index}.{field}"), value)
            }),
        );
    }
}

pub(crate) fn places(
    published: &[Pair<Px>; actors::bosses::ridley::tail::flight::TAIL_SEGMENTS],
) -> impl Iterator<Item = Observation> + '_ {
    published.iter().enumerate().map(|(index, Pair { x, y })| {
        Observation::quantity(
            format!("ridley.tail.place.{index}"),
            (i64::from(x.0) << 16) | i64::from(y.0),
        )
    })
}

#[cfg(test)]
mod tests;
