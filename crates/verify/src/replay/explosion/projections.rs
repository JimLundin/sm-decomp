use super::super::compare::{Observation, framed};
use super::super::light::ObservedLight;
use super::super::{data_failure, readers::ExpectedCut, result::Outcome};
use super::drawing::ObservedBurst;
use super::drawing::{
    Context, EscapeRoute, FadeSchedule, StationHandoff, backdrop, bytes, context, quantity, timers,
    words,
};
use super::{DESTINATION, FINISHED, FLOW, PENDING, STAGE, byte, word};
use super::{PositionWords, Request, Stage};
use enum_map::EnumMap;
use oracle_record::FrameRecord;
use scenes::explosion::state::{BackdropFrame, BurstGroup};
use scenes::zebes::content::SubtitleChoice;

struct BurstIdentity {
    group: BurstGroup,
    occurrence: u16,
}

#[derive(Default)]
struct BurstSlot(Option<BurstIdentity>);

impl BurstSlot {
    const fn clear(&mut self) {
        self.0 = None;
    }

    fn identify(&mut self, launches: &mut Launches, group: BurstGroup) -> u16 {
        match &self.0 {
            Some(previous) if group == previous.group => previous.occurrence,
            _ => self.launch(launches, group),
        }
    }

    fn launch(&mut self, launches: &mut Launches, group: BurstGroup) -> u16 {
        let occurrence = launches.launch(group);
        self.0 = Some(BurstIdentity { group, occurrence });
        occurrence
    }
}

#[derive(Default)]
struct Launches(EnumMap<BurstGroup, u16>);

impl Launches {
    fn launch(&mut self, group: BurstGroup) -> u16 {
        let count = &mut self.0[group];
        *count = count.saturating_add(1);
        *count
    }
}

#[derive(Default)]
pub(crate) struct Observed {
    slots: [BurstSlot; 13],
    launched: Launches,
    requested: Option<u16>,
}

pub(super) fn phase(record: &FrameRecord) -> Result<Stage, Outcome> {
    match word(record, STAGE)? {
        PENDING => Ok(Stage::Pending),
        0xc2e4 => Ok(Stage::WaitingForMusic),
        0xc2f1 => Ok(Stage::Revealing),
        0xc345 => Ok(Stage::Station),
        0xc5ca => Ok(Stage::Departing),
        0xc610 => Ok(Stage::Holding),
        0xc627 => Ok(Stage::Dimming),
        0xc699 => Ok(Stage::Complete),
        _ => Err(data_failure(Some(record.index), "native station stage")),
    }
}

pub(super) fn sample(group: BurstGroup, picture: u16) -> Option<u16> {
    match group {
        BurstGroup::First | BurstGroup::Middle => {
            picture_number(&[0x97f7, 0x97fe, 0x9805, 0x981b, 0x9831, 0x9847], picture)
        }
        BurstGroup::Last => picture_number(&[0x98d2, 0x98d9, 0x98e0, 0x98e7], picture),
        BurstGroup::Final => {
            picture_number(&[0x98ee, 0x9904, 0x991a, 0x9930, 0x996e, 0x9998], picture)
        }
    }
}

fn picture_number(pictures: &[u16], picture: u16) -> Option<u16> {
    pictures
        .iter()
        .position(|&id| id == picture)
        .and_then(|index| u16::try_from(index.saturating_add(1)).ok())
}

pub(super) struct NativeBurstTrack {
    pub(super) group: BurstGroup,
    age: i32,
}

impl NativeBurstTrack {
    fn waiting(group: BurstGroup, timer: u16) -> Self {
        Self {
            group,
            age: i32::from(timer).saturating_neg(),
        }
    }
}

struct BurstTiming {
    group: BurstGroup,
    first: u16,
    frames: u16,
    pictures: u16,
    repeated: Option<RepeatedBurst>,
    blank: u16,
}

struct RepeatedBurst {
    count: u16,
    frames: u16,
}

impl BurstTiming {
    const FIRST: Self = Self {
        group: BurstGroup::First,
        first: 0xccdf,
        frames: 3,
        pictures: 6,
        repeated: None,
        blank: 0,
    };
    const MIDDLE: Self = Self {
        group: BurstGroup::Middle,
        first: 0xccfd,
        frames: 3,
        pictures: 6,
        repeated: Some(RepeatedBurst {
            count: 6,
            frames: 34,
        }),
        blank: 16,
    };
    const LAST: Self = Self {
        group: BurstGroup::Last,
        first: 0xcd23,
        frames: 5,
        pictures: 4,
        repeated: Some(RepeatedBurst {
            count: 7,
            frames: 28,
        }),
        blank: 8,
    };
    const FINAL: Self = Self {
        group: BurstGroup::Final,
        first: 0xce1f,
        frames: 5,
        pictures: 6,
        repeated: None,
        blank: 0,
    };

    fn track(self, pointer: u16, timer: u16, loops: u16) -> Option<NativeBurstTrack> {
        let index = pointer.checked_sub(self.first)?.checked_div(4)?;
        let repeated = match self.repeated {
            Some(pass) => pass.count.checked_sub(loops)?.checked_mul(pass.frames)?,
            None => 0,
        };
        let elapsed = repeated
            .checked_add(self.frames.checked_mul(index.min(self.pictures))?)?
            .checked_add(if index == self.pictures {
                self.blank
            } else {
                self.frames
            })?;
        Some(NativeBurstTrack {
            group: self.group,
            age: i32::from(elapsed).checked_sub(i32::from(timer))?,
        })
    }
}

pub(super) fn track(pointer: u16, timer: u16, loops: u16) -> Option<NativeBurstTrack> {
    match pointer {
        0xccdb => Some(NativeBurstTrack::waiting(BurstGroup::First, timer)),
        0xccf5 => Some(NativeBurstTrack::waiting(BurstGroup::Middle, timer)),
        0xcd1b => Some(NativeBurstTrack::waiting(BurstGroup::Last, timer)),
        0xce1b => Some(NativeBurstTrack::waiting(BurstGroup::Final, timer)),
        0xccdf..=0xccf3 => BurstTiming::FIRST.track(pointer, timer, loops),
        0xccfd..=0xcd15 => BurstTiming::MIDDLE.track(pointer, timer, loops),
        0xcd23..=0xcd33 => BurstTiming::LAST.track(pointer, timer, loops),
        0xce1f..=0xce33 => BurstTiming::FINAL.track(pointer, timer, loops),
        _ => None,
    }
}

fn native_point(record: &FrameRecord, offset: usize) -> Result<PositionWords, Outcome> {
    Ok(PositionWords {
        x: word(record, 0x1a7dusize.saturating_add(offset))?,
        x_fraction: word(record, 0x1addusize.saturating_add(offset))?,
        y: word(record, 0x1a9dusize.saturating_add(offset))?,
        y_fraction: word(record, 0x1afdusize.saturating_add(offset))?,
    })
}

fn recorded_light(now: &FrameRecord) -> Result<Observation, Outcome> {
    Observation::encoded(
        "explosion.light",
        &ObservedLight::recorded(byte(now, 0x51)?),
    )
}

fn retained_destination(now: &FrameRecord) -> Result<(), Outcome> {
    if word(now, DESTINATION)? != 0x22 || word(now, FLOW)? != 0x22 {
        Err(data_failure(
            Some(now.index),
            "station retained landing destination",
        ))
    } else {
        Ok(())
    }
}

fn recorded_context(now: &FrameRecord, stage: Stage) -> Result<Context, Outcome> {
    Ok(Context {
        finished: word(now, FINISHED)?,
        destination: if word(now, DESTINATION)? == 0x22 {
            EscapeRoute::LandingSite
        } else {
            EscapeRoute::OtherDestination
        },
        maximum: word(now, 0x09c4)?,
        subtitles: if word(now, 0x09e2)? == 0 {
            SubtitleChoice::EnglishOnly
        } else {
            SubtitleChoice::WithJapanese
        },
        handoff: if stage == Stage::Complete {
            StationHandoff::Complete
        } else {
            StationHandoff::InScene
        },
    })
}

impl Observed {
    fn bursts(&mut self, record: &FrameRecord) -> Result<Observation, Outcome> {
        let launched = &mut self.launched;
        let out = self
            .slots
            .iter_mut()
            .enumerate()
            .filter_map(|(rank, slot)| observed_burst(record, rank, slot, launched).transpose())
            .collect::<Result<Vec<ObservedBurst>, Outcome>>()?;
        Observation::encoded("explosion.bursts", &out)
    }

    fn note_request(
        &mut self,
        request: &FrameRecord,
        stage: Stage,
        began: Stage,
    ) -> Result<(), Outcome> {
        if stage == Stage::Pending && (began != Stage::Pending || self.requested.is_none()) {
            self.requested = Some(word(request, FINISHED)?);
        }
        Ok(())
    }

    pub(crate) fn read(
        &mut self,
        prior: &FrameRecord,
        now: &FrameRecord,
    ) -> Result<ExpectedCut, Outcome> {
        let stage = phase(now)?;
        let began = phase(prior)?;
        retained_destination(now)?;
        let request = if began == Stage::Pending { prior } else { now };
        self.note_request(request, stage, began)?;
        let semantics = Vec::from([
            Observation::encoded("explosion.stage", &stage)?,
            recorded_light(now)?,
            context(&recorded_context(now, stage)?)?,
            bytes(
                "health",
                framed(
                    "explosion.health",
                    &super::super::health_tail::decode(&now.wram, Some(now.index))?,
                )?,
            ),
        ])
        .into_iter()
        .chain(self.staged(now, stage)?)
        .collect::<Vec<Observation>>();
        let outputs = outputs(prior, now, began, stage)?;
        Ok(ExpectedCut {
            semantic_count: semantics.len(),
            output_count: outputs.len(),
            fields: semantics.iter().cloned().chain(outputs).collect(),
            semantics,
            replies: 0,
        })
    }

    fn staged(&mut self, now: &FrameRecord, stage: Stage) -> Result<Vec<Observation>, Outcome> {
        if stage == Stage::Pending {
            Ok(Vec::from([self.dark(now)?]))
        } else {
            Ok(scene(now, stage)?
                .into_iter()
                .chain([self.bursts(now)?])
                .collect())
        }
    }

    fn dark(&self, now: &FrameRecord) -> Result<Observation, Outcome> {
        let requested = match self.requested {
            Some(at) => at,
            None => word(now, FINISHED)?,
        };
        Ok(quantity("dark", super::dark_left(now, requested)?))
    }
}

fn observed_burst(
    record: &FrameRecord,
    rank: usize,
    slot: &mut BurstSlot,
    launched: &mut Launches,
) -> Result<Option<ObservedBurst>, Outcome> {
    let offset = 14usize.saturating_sub(rank).saturating_mul(2);
    let pointer = word(record, 0x1b1dusize.saturating_add(offset))?;
    if matches!(pointer, 0 | 0xce39 | 0xce3f | 0xce47) {
        slot.clear();
        Ok(None)
    } else {
        let NativeBurstTrack { group, age } = track(
            pointer,
            word(record, 0x1b5dusize.saturating_add(offset))?,
            word(record, 0x1b7dusize.saturating_add(offset))?,
        )
        .ok_or_else(|| data_failure(Some(record.index), "native station burst track"))?;
        let occurrence = slot.identify(launched, group);
        let picture = match word(record, 0x1a5dusize.saturating_add(offset))? {
            0 => None,
            value => Some(
                sample(group, value)
                    .ok_or_else(|| data_failure(Some(record.index), "native burst picture"))?,
            ),
        };
        Ok(Some(ObservedBurst {
            group,
            occurrence,
            age: i16::try_from(age)
                .map_err(|_| data_failure(Some(record.index), "native burst age"))?,
            picture,
            position: native_point(record, offset)?.words(),
        }))
    }
}

fn recorded_fade(record: &FrameRecord, stage: Stage) -> Result<FadeSchedule, Outcome> {
    Ok(
        if matches!(
            stage,
            Stage::WaitingForMusic | Stage::Revealing | Stage::Dimming
        ) {
            match word(record, 0x0725)? {
                0 => FadeSchedule::NoWait,
                count => FadeSchedule::Wait(count),
            }
        } else {
            FadeSchedule::NoWait
        },
    )
}

fn scene(record: &FrameRecord, stage: Stage) -> Result<[Observation; 3], Outcome> {
    let pose = words(
        "pose",
        Vec::from([
            word(record, 0x198d)?,
            word(record, 0x198f)?,
            word(record, 0x1993)?,
            word(record, 0x1991)?,
            word(record, 0x1997)?,
            word(record, 0x1995)?,
        ]),
    );
    let fade = recorded_fade(record, stage)?;
    let timers = timers(
        word(record, 0x1a51)?,
        fade,
        if stage == Stage::Holding {
            word(record, 0x1a49)?
        } else {
            0
        },
    )?;
    let large = native_point(record, 30)?;
    let small = native_point(record, 2)?;
    let sky = large.words().into_iter().chain(small.words()).collect();
    let frame = match word(record, 0x1a5d)? {
        0x8fe7 => Ok(BackdropFrame::Second),
        0x93d1 => Ok(BackdropFrame::First),
        _ => Err(data_failure(Some(record.index), "native station backdrop")),
    }?;
    Ok([pose, timers, backdrop(sky, frame)?])
}

fn outputs(
    prior: &FrameRecord,
    now: &FrameRecord,
    began: Stage,
    stage: Stage,
) -> Result<Vec<Observation>, Outcome> {
    let flash = if word(prior, 0x18b4)? == 0 && word(now, 0x18b4)? != 0 {
        Some(now)
    } else {
        None
    };
    let setup = if began == Stage::Pending && stage == Stage::WaitingForMusic {
        setup_requests(prior, now)?
    } else {
        Vec::new()
    };
    let music = super::super::music_request::QueueEntry::appended(&prior.wram, &now.wram)?
        .into_iter()
        .map(Request::music)
        .collect::<Result<Vec<Request>, Outcome>>()?;
    let flashed = match flash {
        Some(started) => flash_requests(started)?,
        None => Vec::new(),
    };
    let flight = if stage == Stage::Complete && began != Stage::Complete {
        Some(Request::BeginFlight)
    } else {
        None
    };
    let events = setup
        .into_iter()
        .chain(music)
        .chain(flashed)
        .chain(flight)
        .collect::<Vec<Request>>();
    Ok(Vec::from([Observation::encoded(
        "explosion.requests",
        &events,
    )?]))
}

fn setup_requests(prior: &FrameRecord, now: &FrameRecord) -> Result<Vec<Request>, Outcome> {
    Ok([Request::InstallArt, Request::ReplaceSpacePalette]
        .into_iter()
        .chain(super::colour_requests(prior, now)?)
        .collect())
}

fn flash_requests(now: &FrameRecord) -> Result<Vec<Request>, Outcome> {
    Ok(Vec::from([
        Request::Flash {
            x: word(now, 0x0ce2)?,
            y: word(now, 0x0ce4)?,
        },
        Request::UpperMap,
        Request::LowerMap,
    ]))
}
