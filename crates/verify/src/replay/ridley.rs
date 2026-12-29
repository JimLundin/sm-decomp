use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, SlotField, WramWord};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::baby::{Baby, BabyFigure};
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::wings::{FightWings, WingCount};
use actors::bosses::ridley::flight::{HoverRuns, Speed};
use actors::bosses::ridley::getaway::progress::{FlybyBeats, GetawayState};
use actors::bosses::ridley::phase::{Attack, FlightPhase, RidleyPhase};
use actors::bosses::ridley::picture_program::{
    FigureRuns, PictureHold, PictureProgramKind, PictureProgress, RidleyPicture,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::tail::TailCurl;
use actors::bosses::ridley::tail::flight::{
    FlightTail, LagCount, SwingLag, SwingPace, SwingWay, SwishRuns, TailAngle, TailLength,
    TailMark, TailSegment, TailStretch, TailSwing,
};
use actors::bosses::ridley::wait::RidleyWait;
use actors::bosses::ridley::waking::RemainingTurns;
use actors::bosses::ridley::waking::RidleyContent;
use core::num::{NonZeroU16, Wrapping};
use types::program::{At, Cursor, Frames, Step, StepIndex};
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
#[derive(Clone, Copy)]
struct SegmentCap {
    segment: u16,
    cap: u16,
}

const FLIGHT_LENGTH_CAPS: [SegmentCap; 7] = [
    SegmentCap {
        segment: 0,
        cap: 512,
    },
    SegmentCap {
        segment: 1,
        cap: 6144,
    },
    SegmentCap {
        segment: 2,
        cap: 6144,
    },
    SegmentCap {
        segment: 3,
        cap: 5632,
    },
    SegmentCap {
        segment: 4,
        cap: 5632,
    },
    SegmentCap {
        segment: 5,
        cap: 4608,
    },
    SegmentCap {
        segment: 6,
        cap: 1280,
    },
];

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
        .and_then(|descriptor| descriptor.read(wram))
        .map_err(|_| data_failure(None, "Ceres Ridley observation"))
}

pub(super) fn slot(wram: &[u8]) -> Result<Option<u16>, Outcome> {
    (0..SLOTS)
        .map(|slot| ridley_at(wram, slot))
        .find_map(Result::transpose)
        .transpose()
}

fn ridley_at(wram: &[u8], slot: u16) -> Result<Option<u16>, Outcome> {
    if slot_word(wram, slot, source::ENEMY_SPECIES)? == SPECIES {
        Ok(Some(slot))
    } else {
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shows {
    contact: BodyContact,
    motion: BodyMotion,
    roar: RoarActivity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum BodyContact {
    Intangible,
    Tangible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum BodyMotion {
    Still,
    Moving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum RoarActivity {
    Quiet,
    Roaring,
}

impl Shows {
    fn of(ridley: &CeresRidley, content: &RidleyContent) -> Self {
        let phase = ridley.phase;
        Self {
            contact: if phase.is_tangible() || has_flyby_body(phase) {
                BodyContact::Tangible
            } else {
                BodyContact::Intangible
            },
            motion: if phase.is_moving() || has_flyby_body(phase) {
                BodyMotion::Moving
            } else {
                BodyMotion::Still
            },
            roar: if ridley.is_roaring(content) {
                RoarActivity::Roaring
            } else {
                RoarActivity::Quiet
            },
        }
    }
}

const fn has_flyby_body(phase: RidleyPhase) -> bool {
    matches!(
        phase,
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::FlyingPast(_)
                | actors::bosses::ridley::getaway::progress::GetawayState::WarningReady
        )
    )
}

fn observed_cursor(index: StepIndex, hold: Frames, runs: u16) -> Option<Cursor> {
    let remaining = hold.get().checked_sub(runs.checked_sub(1)?)?;
    Some(Cursor {
        at: At::On(index),
        hold: Frames::new(remaining)?,
        counter: None,
    })
}

fn read_baby(
    content: &RidleyContent,
    BabyReading { figure, runs }: BabyReading,
    position: Option<Pair<Px>>,
) -> Result<Baby, Outcome> {
    let bad = || unsupported("Ceres baby runs observation");
    let program = &content.baby_program;
    let step = figure.step(program).ok_or_else(bad)?;
    let Some(&Step::Show { hold, .. }) = program.rows().step(step) else {
        return Err(bad());
    };
    Ok(Baby {
        cursor: Some(observed_cursor(step, hold, runs).ok_or_else(bad)?),
        position,
    })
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
        Some(reading) => read_baby(content, reading, seen.baby_position)?,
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
        look: match picture {
            None => seen.look,
            Some(_) => None,
        },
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
    let picture = picture_program(phase)
        .map(|kind| picture(wram, slot, kind, content))
        .transpose()?;
    let baby_figure = baby_figure(wram)?;
    let baby_position = baby_figure.map(|_| baby_place(wram)).transpose()?;
    Ok(Presentation {
        flags: Shows {
            contact: if slot_word(wram, slot, source::ENEMY_PROPERTIES)? & INTANGIBLE == 0 {
                BodyContact::Tangible
            } else {
                BodyContact::Intangible
            },
            motion: if read(wram, MOVING)? == 1 {
                BodyMotion::Moving
            } else {
                BodyMotion::Still
            },
            roar: if read(wram, ROARING)? == 0 {
                RoarActivity::Quiet
            } else {
                RoarActivity::Roaring
            },
        },
        look: read_look(wram, slot)?,
        picture,
        baby_figure,
        baby_position,
    })
}

const fn picture_program(phase: RidleyPhase) -> Option<PictureProgramKind> {
    if matches!(phase, RidleyPhase::Roaring { .. }) {
        Some(PictureProgramKind::Roar)
    } else {
        takeoff_program(phase)
    }
}

const fn takeoff_program(phase: RidleyPhase) -> Option<PictureProgramKind> {
    if has_flown(phase) {
        Some(PictureProgramKind::Takeoff)
    } else {
        None
    }
}

fn baby_place(wram: &[u8]) -> Result<Pair<Px>, Outcome> {
    Ok(Pair {
        x: Wrapping(read(wram, BABY_X)?),
        y: Wrapping(read(wram, BABY_Y)?),
    })
}

fn read_look(wram: &[u8], slot: u16) -> Result<Option<RidleyLook>, Outcome> {
    match slot_word(wram, slot, source::ENEMY_SPRITEMAP)? {
        0x804F => Ok(None),
        0xE983 => Ok(Some(RidleyLook::Rest)),
        0xE9C7 => Ok(Some(RidleyLook::Open)),
        0xE9E9 => Ok(Some(RidleyLook::Wide)),
        0xEA4F => Ok(Some(RidleyLook::TakeOff1)),
        0xEA71 => Ok(Some(RidleyLook::TakeOff2)),
        _ => Err(unsupported("Ceres Ridley look observation")),
    }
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

fn tail_segments(wram: &[u8], phase: RidleyPhase) -> Result<Vec<Option<Pair<Px>>>, Outcome> {
    (0..TAIL_SEGMENTS)
        .map(|segment| tail_segment(wram, phase, segment))
        .collect()
}

fn tail_segment(
    wram: &[u8],
    phase: RidleyPhase,
    segment: u16,
) -> Result<Option<Pair<Px>>, Outcome> {
    if phase.is_tail_resting() || phase.is_moving() || has_flyby_body(phase) {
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
    } else {
        Ok(None)
    }
}

fn modelled_tail_segments(ridley: &CeresRidley) -> Vec<Option<Pair<Px>>> {
    match ridley.flight_tail {
        Some(tail) => tail.places().map(Some).into(),
        None => (0..TAIL_SEGMENTS).map(|_| ridley.tail()).collect(),
    }
}

fn flight_tail_unsupported() -> Outcome {
    unsupported("Ceres Ridley flight tail observation")
}

fn flight_word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    read(
        wram,
        WramWord {
            name: "CERES_RIDLEY_FLIGHT_TAIL",
            offset,
        },
    )
}

fn flight_tail(wram: &[u8]) -> Result<FlightTail, Outcome> {
    let bad = flight_tail_unsupported;
    let pace = match flight_word(wram, 0x2014)? {
        1 => Ok(SwingPace::Slow),
        2 => Ok(SwingPace::Quick),
        8 => Ok(SwingPace::Whip),
        _ => Err(bad()),
    }?;
    let mark = flight_word(wram, 0x201A)?;
    let normalized_mark = if mark.cast_signed() < 0 {
        None
    } else {
        Some(TailMark::new(TailAngle(mark)).ok_or_else(bad)?)
    };
    if flight_word(wram, 0x201C)?.cast_signed() < 0 {
        swinging_tail(wram, pace, normalized_mark)
    } else {
        Err(bad())
    }
}

fn swinging_tail(
    wram: &[u8],
    pace: SwingPace,
    mark: Option<TailMark>,
) -> Result<FlightTail, Outcome> {
    let bad = flight_tail_unsupported;
    let swish = u8::try_from(flight_word(wram, 0x781C)?)
        .ok()
        .and_then(SwishRuns::new)
        .ok_or_else(bad)?;
    let segments = FLIGHT_LENGTH_CAPS
        .into_iter()
        .map(|SegmentCap { segment, cap }| flight_segment(wram, segment, cap))
        .collect::<Result<Vec<TailSegment>, Outcome>>()?
        .try_into()
        .map_err(|_| bad())?;
    Ok(FlightTail {
        pace,
        mark,
        swish,
        segments,
    })
}

fn swing_lag(word: u16) -> Result<SwingLag, Outcome> {
    match word {
        u16::MAX => Ok(SwingLag::Passed),
        count => Ok(SwingLag::Counting(
            u8::try_from(count)
                .ok()
                .and_then(LagCount::new)
                .ok_or_else(flight_tail_unsupported)?,
        )),
    }
}

fn flight_segment(wram: &[u8], index: u16, cap: u16) -> Result<TailSegment, Outcome> {
    let bad = flight_tail_unsupported;
    let base = 0x2020_u16.wrapping_add(index.wrapping_mul(TAIL_SEGMENT_STRIDE));
    let get = |offset| flight_word(wram, base.wrapping_add(offset));
    let lag = swing_lag(get(2)?)?;
    let length = Some(get(6)?)
        .filter(|&length| length <= cap)
        .ok_or_else(bad)?;
    let stretch = match get(8)? {
        0 => Ok(TailStretch::Restoring),
        3072 => Ok(TailStretch::Growing),
        _ => Err(bad()),
    }?;
    Ok(TailSegment {
        swing: if get(0)?.cast_signed() < 0 {
            TailSwing::Swinging
        } else {
            TailSwing::Holding
        },
        lag,
        way: if get(4)?.cast_signed() < 0 {
            SwingWay::Ahead
        } else {
            SwingWay::Back
        },
        length: TailLength::new(length).ok_or_else(bad)?,
        stretch,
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
}

fn phase(wram: &[u8], slot: u16) -> Result<RidleyPhase, Outcome> {
    let [function, .., count, wait] = source::ENEMY_AI_VARIABLES;
    let words = AiWords {
        count: slot_word(wram, slot, count)?,
        wait: slot_word(wram, slot, wait)?,
    };
    phase_of(wram, slot_word(wram, slot, function)?, words)
}

#[derive(Clone, Copy)]
struct AiWords {
    count: u16,
    wait: u16,
}

fn phase_of(
    wram: &[u8],
    function: u16,
    AiWords {
        count: count_word,
        wait: wait_word,
    }: AiWords,
) -> Result<RidleyPhase, Outcome> {
    match function {
        0xA35B => Ok(RidleyPhase::Holding),
        0xA377 => Ok(RidleyPhase::Waiting {
            wait: RidleyWait::new(wait_word).ok_or_else(wait_unsupported)?,
        }),
        0xA389 => match NonZeroU16::new(count_word) {
            None => Ok(RidleyPhase::Awake),
            Some(steps) if steps.get() < 0x8000 => Ok(RidleyPhase::EyeFading { steps }),
            Some(_) => Err(unsupported("Ceres Ridley eye observation")),
        },
        0xA3DF => body_fading(count_word, wait_word),
        0xA455 => Ok(RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::new(runs(wait_word)?).ok_or_else(wait_unsupported)?,
        }),
        0xA478 => Ok(RidleyPhase::Roaring {
            wait: RemainingTurns::new(runs(wait_word)?).ok_or_else(wait_unsupported)?,
        }),
        0xA354 => Ok(RidleyPhase::InFlight(FlightPhase::TakingOff)),
        0xA6AF => Ok(RidleyPhase::InFlight(FlightPhase::Rising)),
        0xA6C8 => Ok(RidleyPhase::InFlight(FlightPhase::Slowing)),
        0xA6E8 => Ok(RidleyPhase::InFlight(FlightPhase::Hovering)),
        0xA782 => Ok(RidleyPhase::Attacking(Attack::Fireballs)),
        0xA83C => Ok(RidleyPhase::Attacking(Attack::Lunge)),
        0xA88D => Ok(RidleyPhase::Attacking(Attack::Swoop)),
        0xA971 => Ok(RidleyPhase::Retreating),
        0xA9A0 => Ok(RidleyPhase::CoastingAbove(
            RemainingTurns::new(runs(wait_word)?).ok_or_else(wait_unsupported)?,
        )),
        code @ (0xAA11 | 0xAA4F | 0xC04E | 0xAA50) => getaway(wram, code),
        0xBD9A => Ok(RidleyPhase::FakeRetreat),
        _ => Err(unsupported("Ceres Ridley phase observation")),
    }
}

fn body_fading(count: u16, wait: u16) -> Result<RidleyPhase, Outcome> {
    if count.is_multiple_of(BODY_SET_BYTES) {
        Ok(RidleyPhase::BodyFading {
            sets: count / BODY_SET_BYTES,
            runs: runs(wait)?,
        })
    } else {
        Err(unsupported("Ceres Ridley body observation"))
    }
}

fn getaway(wram: &[u8], code: u16) -> Result<RidleyPhase, Outcome> {
    if matches!(code, 0xc04e | 0xaa50) {
        Ok(RidleyPhase::Getaway(GetawayState::WarningReady))
    } else {
        flyby(wram, code)
    }
}

fn flyby_word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    read(
        wram,
        WramWord {
            name: "Ceres Ridley flyby state",
            offset,
        },
    )
}

fn flyby_unsupported() -> Outcome {
    unsupported("Ceres Ridley flyby observation")
}

fn flyby_beats(wram: &[u8]) -> Result<FlybyBeats, Outcome> {
    use actors::bosses::ridley::getaway::progress::{FlybyBabyBeat, FlybyWingBeat};
    let baby = match flyby_word(wram, 0x802c)? {
        0 => Ok(FlybyBabyBeat::First),
        1 => Ok(FlybyBabyBeat::ToThird),
        2 => Ok(FlybyBabyBeat::Third),
        3 => Ok(FlybyBabyBeat::ToFirst),
        _ => Err(flyby_unsupported()),
    }?;
    let wings = match flyby_word(wram, 0x802e)? {
        0 => Ok(FlybyWingBeat::First),
        1 => Ok(FlybyWingBeat::Second),
        _ => Err(flyby_unsupported()),
    }?;
    Ok(FlybyBeats { baby, wings })
}

fn flyby(wram: &[u8], code: u16) -> Result<RidleyPhase, Outcome> {
    use actors::bosses::ridley::getaway::progress::{FlybyProgress, FlybyTurn};
    let get = |offset| flyby_word(wram, offset);
    let beats = flyby_beats(wram)?;
    let state = if code == 0xaa11 {
        GetawayState::GetawayReady(beats)
    } else {
        let count = get(0x8026)?;
        GetawayState::FlyingPast(FlybyProgress {
            shown: Some(count)
                .filter(|steps| steps.is_multiple_of(2))
                .and_then(|steps| core::num::NonZeroUsize::new(usize::from(steps / 2)))
                .ok_or_else(flyby_unsupported)?,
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
    fn modelled(picture: RidleyPicture, content: &RidleyContent) -> Option<Self> {
        let FigureRuns { figure, runs } = content
            .picture_program(picture.program)
            .figure_runs(picture.progress)?;
        Some(Self {
            program: picture.program,
            figure,
            runs,
        })
    }

    fn restore(self, content: &RidleyContent) -> Result<RidleyPicture, Outcome> {
        let bad = || unsupported("Ceres Ridley picture observation");
        let PictureStep { index, hold } = picture_hold(
            content,
            self.program,
            self.figure.checked_sub(1).ok_or_else(bad)?,
        )
        .ok_or_else(bad)?;
        let progress = match (hold, self.runs) {
            (PictureHold::Timed(authored), Some(runs)) => observed_cursor(index, authored, runs)
                .map(PictureProgress::Timed)
                .ok_or_else(bad),
            (PictureHold::Settled, None) => Ok(PictureProgress::Settled),
            (PictureHold::Timed(_), None) | (PictureHold::Settled, Some(_)) => Err(bad()),
        }?;
        Ok(RidleyPicture {
            program: self.program,
            progress,
        })
    }
}

struct PictureStep {
    index: StepIndex,
    hold: PictureHold,
}

fn picture_hold(
    content: &RidleyContent,
    program: PictureProgramKind,
    index: usize,
) -> Option<PictureStep> {
    content
        .picture_program(program)
        .rows()
        .steps()
        .iter()
        .enumerate()
        .filter_map(|(step, row)| match row {
            &Step::Show { hold, .. } => Some(PictureStep {
                index: StepIndex(step),
                hold,
            }),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
        .nth(index)
}

fn picture(
    wram: &[u8],
    slot: u16,
    program: PictureProgramKind,
    content: &RidleyContent,
) -> Result<PictureReading, Outcome> {
    let labels = match program {
        PictureProgramKind::Roar => ROAR_FIGURES,
        PictureProgramKind::Takeoff => TAKEOFF_FIGURES,
    };
    let dependency = match program {
        PictureProgramKind::Roar => "Ceres Ridley roar observation",
        PictureProgramKind::Takeoff => "Ceres Ridley take-off observation",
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
        let Some(PictureStep {
            hold: PictureHold::Timed(authored),
            ..
        }) = picture_hold(content, program, index)
        else {
            return Err(bad());
        };
        Some(timed_runs(wram, slot, authored, dependency)?)
    };
    Ok(PictureReading {
        program,
        figure,
        runs,
    })
}

fn timed_runs(wram: &[u8], slot: u16, authored: Frames, dependency: &str) -> Result<u16, Outcome> {
    let bad = || unsupported(dependency);
    let remaining =
        core::num::NonZeroU16::new(slot_word(wram, slot, source::ENEMY_INSTRUCTION_TIMER)?)
            .ok_or_else(bad)?;
    Ok(authored
        .get()
        .checked_sub(remaining.get())
        .ok_or_else(bad)?
        .saturating_add(1))
}

#[derive(Clone, Copy)]
struct BabyReading {
    figure: BabyFigure,
    runs: u16,
}

fn baby_figure(wram: &[u8]) -> Result<Option<BabyReading>, Outcome> {
    let list = read(wram, BABY_LIST)?;
    if list == BABY_NEW {
        Ok(None)
    } else {
        baby_reading(wram, list).map(Some)
    }
}

fn glow_figure(list: u16) -> Option<BabyFigure> {
    let offset = list.checked_sub(GLOW)?;
    let place = usize::from(offset / GLOW_STRIDE);
    if offset % GLOW_STRIDE == 0 && place < GLOW_FIGURES {
        Some(BabyFigure::Glow(place))
    } else {
        None
    }
}

fn baby_reading(wram: &[u8], list: u16) -> Result<BabyReading, Outcome> {
    let figure = FIDGET
        .iter()
        .position(|&entry| entry == list)
        .map(BabyFigure::Fidget)
        .or_else(|| glow_figure(list))
        .ok_or_else(|| unsupported("Ceres baby routine observation"))?;
    Ok(BabyReading {
        figure,
        runs: read(wram, BABY_RUNS)?,
    })
}

#[derive(serde::Serialize)]
enum PhaseKind {
    Holding,
    Waiting,
    Awake,
    EyeFading,
    BodyFading,
    ReadyToRoar,
    Roaring,
    InFlight(FlightPhase),
    Attacking(Attack),
    Retreating,
    FakeRetreat,
    CoastingAbove,
    GetawayReady,
    FlyingPast,
    WarningReady,
}

struct PhaseFields {
    kind: PhaseKind,
    count: u16,
    runs: u8,
    wait: u16,
}

impl PhaseFields {
    const fn new(kind: PhaseKind) -> Self {
        Self {
            kind,
            count: 0,
            runs: 0,
            wait: 0,
        }
    }
}

fn phase_fields(phase: RidleyPhase) -> PhaseFields {
    match phase {
        RidleyPhase::Holding => PhaseFields::new(PhaseKind::Holding),
        RidleyPhase::Waiting { wait } => PhaseFields {
            wait: wait.runs(),
            ..PhaseFields::new(PhaseKind::Waiting)
        },
        RidleyPhase::Awake => PhaseFields::new(PhaseKind::Awake),
        RidleyPhase::EyeFading { steps } => PhaseFields {
            count: steps.get(),
            ..PhaseFields::new(PhaseKind::EyeFading)
        },
        RidleyPhase::BodyFading { sets, runs } => PhaseFields {
            count: sets,
            runs,
            ..PhaseFields::new(PhaseKind::BodyFading)
        },
        RidleyPhase::ReadyToRoar { wait } => PhaseFields {
            wait: u16::from(wait.runs()),
            ..PhaseFields::new(PhaseKind::ReadyToRoar)
        },
        RidleyPhase::Roaring { wait } => PhaseFields {
            wait: u16::from(wait.runs()),
            ..PhaseFields::new(PhaseKind::Roaring)
        },
        RidleyPhase::InFlight(flight) => PhaseFields::new(PhaseKind::InFlight(flight)),
        RidleyPhase::Attacking(attack) => PhaseFields::new(PhaseKind::Attacking(attack)),
        RidleyPhase::Retreating => PhaseFields::new(PhaseKind::Retreating),
        RidleyPhase::FakeRetreat => PhaseFields::new(PhaseKind::FakeRetreat),
        RidleyPhase::CoastingAbove(runs) => PhaseFields {
            runs: runs.runs(),
            ..PhaseFields::new(PhaseKind::CoastingAbove)
        },
        RidleyPhase::Getaway(GetawayState::GetawayReady(_)) => {
            PhaseFields::new(PhaseKind::GetawayReady)
        }
        RidleyPhase::Getaway(GetawayState::FlyingPast(_)) => {
            PhaseFields::new(PhaseKind::FlyingPast)
        }
        RidleyPhase::Getaway(GetawayState::WarningReady) => {
            PhaseFields::new(PhaseKind::WarningReady)
        }
    }
}

#[derive(Clone, Copy)]
struct Presentation {
    flags: Shows,
    look: Option<RidleyLook>,
    picture: Option<PictureReading>,
    baby_figure: Option<BabyReading>,
    baby_position: Option<Pair<Px>>,
}

#[derive(serde::Serialize)]
pub(super) enum Placement {
    Absent,
    Placed,
}

impl Placement {
    pub(super) const fn of<T>(actor: Option<&T>) -> Self {
        match actor {
            None => Self::Absent,
            Some(_) => Self::Placed,
        }
    }

    pub(super) fn observation(&self) -> Result<Observation, Outcome> {
        Observation::encoded("ridley.placed", self)
    }
}

pub(crate) fn expected(wram: &[u8], content: &RidleyContent) -> Result<Vec<Observation>, Outcome> {
    let slot = slot(wram)?;
    let placed = Placement::of(slot.as_ref()).observation()?;
    let Some(index) = slot else {
        return Ok(Vec::from([placed]));
    };
    let cut = Cut::read(wram, index)?;
    let seen = presentation(wram, index, cut.phase, content)?;
    let tail = tail_segments(wram, cut.phase)?;
    let flown = if cut.phase.is_tail_resting() || cut.phase.is_moving() {
        cut.flight_tail
    } else {
        None
    };
    let mut fields = observations(placed, &cut, seen, &tail)?;
    if let Some(flight) = flown {
        fields.extend(places(&flight.segments.map(|segment| segment.place)));
    }
    Ok(fields)
}

pub(crate) fn actual(
    ridley: Option<&CeresRidley>,
    content: &RidleyContent,
) -> Result<Vec<Observation>, Outcome> {
    let placed = Placement::of(ridley).observation()?;
    let Some(actor) = ridley else {
        return Ok(Vec::from([placed]));
    };
    let picture = actor
        .picture
        .and_then(|picture| PictureReading::modelled(picture, content));
    let baby = actor.baby;
    let program = &content.baby_program;
    let presentation = Presentation {
        flags: Shows::of(actor, content),
        look: actor.look(content),
        picture,
        baby_figure: baby
            .showing(program)
            .map(|show| show.figure)
            .zip(baby.runs_shown(program))
            .map(|(figure, runs)| BabyReading { figure, runs }),
        baby_position: baby.position,
    };
    observations(
        placed,
        &Cut::of(actor),
        presentation,
        &modelled_tail_segments(actor),
    )
}

fn observations(
    placed: Observation,
    cut: &Cut,
    seen: Presentation,
    tail: &[Option<Pair<Px>>],
) -> Result<Vec<Observation>, Outcome> {
    let shown = phase_observations(cut, seen)?;
    let body = body_observations(cut, seen)?;
    let segments = tail
        .iter()
        .enumerate()
        .map(|(segment, at)| Observation::encoded(&format!("ridley.tail.{segment}"), at))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let flight = cut
        .flight_tail
        .as_ref()
        .map(flight_tail_observations)
        .transpose()?
        .unwrap_or_default();
    Ok(Vec::from_iter(
        core::iter::once(placed)
            .chain(shown)
            .chain(body)
            .chain(segments)
            .chain(flight),
    ))
}

fn shown_picture(seen: Presentation, program: PictureProgramKind) -> Option<PictureReading> {
    seen.picture.filter(|picture| picture.program == program)
}

fn phase_observations(cut: &Cut, seen: Presentation) -> Result<[Observation; 10], Outcome> {
    let PhaseFields {
        kind: phase,
        count,
        runs,
        wait,
    } = phase_fields(cut.phase);
    let roar = shown_picture(seen, PictureProgramKind::Roar);
    let quantity = Observation::quantity;
    Ok([
        Observation::encoded("ridley.phase", &phase)?,
        quantity("ridley.count", i64::from(count)),
        quantity("ridley.runs", i64::from(runs)),
        quantity("ridley.wait", i64::from(wait)),
        Observation::encoded(
            "ridley.figure",
            &roar.map(|roar_picture| roar_picture.figure),
        )?,
        quantity(
            "ridley.figure.runs",
            i64::from(
                roar.and_then(|roar_picture| roar_picture.runs)
                    .unwrap_or_default(),
            ),
        ),
        Observation::encoded("ridley.look", &seen.look)?,
        Observation::encoded("ridley.tangible", &seen.flags.contact)?,
        Observation::encoded("ridley.moving", &seen.flags.motion)?,
        Observation::encoded("ridley.roaring", &seen.flags.roar)?,
    ])
}

fn body_observations(cut: &Cut, seen: Presentation) -> Result<[Observation; 11], Outcome> {
    let takeoff = shown_picture(seen, PictureProgramKind::Takeoff);
    let routine = seen.baby_figure.map(|reading| reading.figure);
    let baby_runs = seen
        .baby_figure
        .map(|reading| reading.runs)
        .unwrap_or_default();
    let quantity = Observation::quantity;
    let Pair {
        x: Wrapping(speed_x),
        y: Wrapping(speed_y),
    } = cut.speed;
    Ok([
        quantity("ridley.position", position(cut.position)),
        quantity(
            "ridley.fraction",
            (i64::from(cut.fraction.x) << 8) | i64::from(cut.fraction.y),
        ),
        quantity("ridley.speed.x", i64::from(speed_x)),
        quantity("ridley.speed.y", i64::from(speed_y)),
        Observation::encoded(
            "ridley.takeoff.figure",
            &takeoff.map(|takeoff_picture| takeoff_picture.figure),
        )?,
        quantity(
            "ridley.takeoff.runs",
            i64::from(
                takeoff
                    .and_then(|takeoff_picture| takeoff_picture.runs)
                    .unwrap_or_default(),
            ),
        ),
        quantity("ridley.hover.runs", i64::from(cut.hover_runs.get())),
        Observation::encoded("ridley.baby.routine", &routine)?,
        quantity("ridley.baby.runs", i64::from(baby_runs)),
        Observation::encoded("ridley.baby.position", &seen.baby_position)?,
        quantity("ridley.tail.curl", i64::from(cut.curl.get())),
    ])
}

fn position(
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }: Pair<Px>,
) -> i64 {
    (i64::from(x) << 16) | i64::from(y)
}

fn flight_tail_observations(tail: &FlightTail) -> Result<Vec<Observation>, Outcome> {
    let header = [
        Observation::encoded("ridley.tail.pace", &tail.pace)?,
        Observation::encoded("ridley.tail.mark", &tail.mark)?,
        Observation::quantity("ridley.tail.swish", i64::from(tail.swish.get())),
    ];
    let segments = tail
        .segments
        .iter()
        .enumerate()
        .map(|(index, segment)| segment_observations(index, segment))
        .collect::<Result<Vec<[Observation; 8]>, Outcome>>()?;
    Ok(Vec::from_iter(
        header.into_iter().chain(segments.into_iter().flatten()),
    ))
}

fn segment_observations(index: usize, segment: &TailSegment) -> Result<[Observation; 8], Outcome> {
    let field = |name| format!("ridley.tail.{index}.{name}");
    let TailAngle(angle) = segment.angle;
    Ok([
        Observation::encoded(&field("swinging"), &segment.swing)?,
        Observation::encoded(&field("lag"), &segment.lag)?,
        Observation::encoded(&field("ahead"), &segment.way)?,
        Observation::quantity(&field("length"), i64::from(segment.length.subpixels())),
        Observation::encoded(&field("stretching"), &segment.stretch)?,
        Observation::quantity(&field("angle"), i64::from(angle)),
        Observation::quantity(&field("offset.x"), i64::from(segment.offset.x)),
        Observation::quantity(&field("offset.y"), i64::from(segment.offset.y)),
    ])
}

pub(crate) fn places(
    published: &[Pair<Px>; actors::bosses::ridley::tail::flight::TAIL_SEGMENTS],
) -> impl Iterator<Item = Observation> + '_ {
    published
        .iter()
        .copied()
        .enumerate()
        .map(|(index, at)| tail_place(index, at))
}

fn tail_place(index: usize, at: Pair<Px>) -> Observation {
    Observation::quantity(&format!("ridley.tail.place.{index}"), position(at))
}

#[cfg(test)]
mod tests;
