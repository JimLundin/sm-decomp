use super::compare::Observation;
use super::index::{Borrowed, Case};
use super::intro_sources::{self, Join};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader,
};
use super::result::Outcome;
use super::{Sources, data_failure, read_le_word};
use game::production::playback::{
    Authority, CrossfadeCount, Cut, CutReport, Handoff, SceneStart, TurnReadings, WholeX, buttons,
};
use game::production::{Production, Rules, SceneContent};

use game::{IntroState, ModeState};
use import::rom::{Lorom, RomAddress};
use scenes::playback::{PadSample, ScenePhase, TimelinePlace, TimelineProgress};

const SAMUS_POSE_UPDATE: u32 = 0x91_eb88;

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Some(Join::Playback { segments }) = &case.intro_join else {
        return Err(data_failure(None, "intro playback sources"));
    };
    let lock = super::read_lock(sources)?;
    let rom = super::cartridge::open(&sources.rom)?;
    let assets = super::cartridge::from_rom(&rom)?;
    let mut records = intro_sources::origin(case, sources, &lock)?;
    let prior = &records.seed;
    let window = case.cache_window()?;
    let &first = window.cuts.start();
    let origin = window.origin;
    if super::played::intro::intro_mode(&prior.wram)?.is_none()
        || Phase::native(&prior.wram)? != Phase::Off
        || Pad::retained(&prior.wram)? != Pad::NEUTRAL
        || word(&prior.wram, 0x1a57)? != 0
    {
        Err(data_failure(
            Some(origin),
            "prior page with no demo or actors",
        ))
    } else {
        let production = demo_production(assets.scenes.demo, origin)?;
        records.rows.require_watch(SAMUS_POSE_UPDATE);
        let native = NativeTimelines::read(rom.lorom())?;
        let Tapes { inputs, expected } = native.recorded(records, segments, window.cuts.clone())?;
        Ok(AdmittedCase {
            production,
            inputs: InputReader::Playback(CutTape::new(first, inputs)),
            expected: ExpectedReader::RecordedCuts(CutTape::new(first, expected)),
            actual: ActualReader::Playback,
            schedule: window.cuts.collect(),
        })
    }
}

fn demo_production(
    demo: data::assets::playback::ScenePad,
    origin: u64,
) -> Result<Production, Outcome> {
    let playback = demo
        .try_into()
        .map_err(|_| data_failure(Some(origin), "playback timeline"))?;
    admit_playback(playback).map_err(|_| data_failure(Some(origin), "playback origin admission"))
}

fn admit_playback(
    content: game::production::playback::Content,
) -> Result<Production, game::production::AdmissionFault> {
    Production::admit_scene(
        ModeState::Intro(IntroState::Playback(ScenePhase::Off)),
        SceneContent::Playback(content),
        Rules::default(),
    )
}

pub(crate) fn room_entry_phase(ram: &[u8]) -> Result<ScenePhase, Outcome> {
    let place = TimelinePlace::at_start();
    match Phase::native(ram)? {
        Phase::Battle => Ok(ScenePhase::Battle(place)),
        Phase::Approach => Ok(ScenePhase::Approach(place)),
        Phase::Off | Phase::Watch | Phase::Locked | Phase::Released => {
            Err(data_failure(None, "native intro room entry phase"))
        }
    }
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiscoveryExit {
    Released,
    NoRelease,
}

#[cfg(test)]
pub(crate) fn discovery_exit(before: &[u8], after: &[u8]) -> Result<DiscoveryExit, Outcome> {
    if Phase::native(before)? == Phase::Watch && Phase::native(after)? == Phase::Released {
        Ok(DiscoveryExit::Released)
    } else {
        Ok(DiscoveryExit::NoRelease)
    }
}

#[cfg(test)]
pub(crate) fn released_pose_proposal(ram: &[u8]) -> Result<Option<player::pose::Pose>, Outcome> {
    if Phase::native(ram)? == Phase::Released {
        match word(ram, 0x0a28)? {
            u16::MAX => Ok(None),
            pose => data::assets::samus::map::key_of(data::pose::PoseId(pose))
                .map(Some)
                .ok_or_else(|| data_failure(None, "native release pose proposal")),
        }
    } else {
        Ok(None)
    }
}

fn word(ram: &[u8], at: usize) -> Result<u16, Outcome> {
    read_le_word(ram, at).ok_or_else(|| data_failure(None, "intro replay WRAM word"))
}

fn scene_start(placement: u16) -> Result<SceneStart, Outcome> {
    match placement {
        155 => Ok(SceneStart::Battle),
        376 => Ok(SceneStart::Discovery),
        _ => Err(data_failure(None, "intro scene entry placement")),
    }
}

fn stimulus(before: &[u8], after: &[u8]) -> Result<Cut, Outcome> {
    let start = if word(before, 0x1a57)? == 0 && word(after, 0x1a57)? != 0 {
        Some(scene_start(word(after, 0x0af6)?)?)
    } else {
        None
    };
    let actor = if word(before, 0x1a57)? != 0 && word(before, 0x1a51)? != word(after, 0x1a51)? {
        Some(TurnReadings {
            samus_x: WholeX(word(before, 0x0af6)?),
            crossfade: CrossfadeCount(word(after, 0x1a4b)?),
        })
    } else {
        None
    };
    Ok(Cut { start, actor })
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Pad {
    held: i64,
    fresh: i64,
}

impl Pad {
    const NEUTRAL: Self = Self { held: 0, fresh: 0 };

    fn actual(sample: PadSample) -> Self {
        let types::Buttons(held) = buttons(sample.held);
        let types::Buttons(fresh) = buttons(sample.pressed);
        Self {
            held: i64::from(held),
            fresh: i64::from(fresh),
        }
    }

    fn retained(ram: &[u8]) -> Result<Self, Outcome> {
        let held = word(ram, 0x0a84)?;
        let fresh = word(ram, 0x0a86)?;
        if held != word(ram, 0x0a8c)? || fresh != word(ram, 0x0a8e)? || fresh & !held != 0 {
            Err(data_failure(None, "native retained pad pairs"))
        } else {
            Ok(Self {
                held: native_buttons(held)?,
                fresh: native_buttons(fresh)?,
            })
        }
    }
}

struct NativeButton {
    mask: u16,
    control: types::Buttons,
}

fn native_buttons(word: u16) -> Result<i64, Outcome> {
    if word & !0x02d0 == 0 {
        Ok(NATIVE_BUTTONS
            .into_iter()
            .filter(|binding| word & binding.mask != 0)
            .map(
                |NativeButton {
                     control: types::Buttons(bits),
                     ..
                 }| i64::from(bits),
            )
            .sum())
    } else {
        Err(data_failure(None, "native recorded pad button"))
    }
}

const NATIVE_BUTTONS: [NativeButton; 4] = [
    NativeButton {
        mask: 0x0200,
        control: types::button::LEFT,
    },
    NativeButton {
        mask: 0x0080,
        control: types::button::JUMP,
    },
    NativeButton {
        mask: 0x0040,
        control: types::button::SHOOT,
    },
    NativeButton {
        mask: 0x0010,
        control: types::button::AIM_UP,
    },
];

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Phase {
    Off,
    Battle,
    Approach,
    Watch,
    Locked,
    Released,
}

impl Phase {
    fn native(ram: &[u8]) -> Result<Self, Outcome> {
        let updates = [word(ram, 0x0a42)?, word(ram, 0x0a44)?, word(ram, 0x0a60)?];
        match (word(ram, 0x0a88)?, updates) {
            (0x8000, [0xe6c9, 0xe833, 0xe91d]) => match word(ram, 0x0a7a)? {
                0x83bf => Ok(Self::Battle),
                0x864f => Ok(Self::Approach),
                0x866a => Ok(Self::Watch),
                _ => Err(data_failure(None, "native playback phase")),
            },
            (0, [0xe713, 0xe833, 0xe90e]) => Ok(Self::Locked),
            (0, [0xe8cd, 0xe8cd, 0xe913]) => Ok(Self::Released),
            (0, _) => Ok(Self::Off),
            _ => Err(data_failure(
                None,
                "native playback admission and authority",
            )),
        }
    }
}

struct NativeHold {
    next_pointer: u16,
    elapsed_before: u32,
    duration: u16,
}

impl NativeHold {
    fn progress(&self, remaining: u16) -> i64 {
        i64::from(self.elapsed_before)
            .saturating_add(i64::from(self.duration.saturating_sub(remaining)))
            .saturating_add(1)
    }
}

struct NativeTail {
    pointer: u16,
    elapsed: u32,
}

struct Walked {
    holds: Vec<NativeHold>,
    total: u32,
    pointer: u16,
}

impl Walked {
    fn next(self, rom: Lorom<'_>) -> Result<Self, Outcome> {
        let duration = word(
            rom.from(RomAddress::new(0x91, self.pointer))
                .map_err(|_| data_failure(None, "native recorded pad span"))?,
            0,
        )?;
        let next_pointer = self.pointer.wrapping_add(6);
        let hold = NativeHold {
            next_pointer,
            elapsed_before: self.total,
            duration,
        };
        Ok(Self {
            holds: self.holds.into_iter().chain([hold]).collect(),
            total: self.total.saturating_add(u32::from(duration)),
            pointer: next_pointer,
        })
    }
}

struct NativeTimeline {
    start: u16,
    holds: Vec<NativeHold>,
    tail: Option<NativeTail>,
}

impl NativeTimeline {
    fn read(rom: Lorom<'_>, start: u16, count: u16, tail: Option<u16>) -> Result<Self, Outcome> {
        let Walked { holds, total, .. } = (0..count).try_fold(
            Walked {
                holds: Vec::new(),
                total: 0,
                pointer: start,
            },
            |walked, _| walked.next(rom),
        )?;
        Ok(Self {
            start,
            holds,
            tail: tail.map(|address| NativeTail {
                pointer: address,
                elapsed: total,
            }),
        })
    }

    fn progress(&self, ram: &[u8]) -> Result<i64, Outcome> {
        let pointer = word(ram, 0x0a7e)?;
        let remaining = word(ram, 0x0a7c)?;
        if pointer == self.start && remaining == 1 {
            Ok(0)
        } else {
            match self
                .tail
                .as_ref()
                .filter(|tail| pointer == tail.pointer && remaining == 1)
            {
                Some(tail) => Ok(i64::from(tail.elapsed)),
                None => self.hold_progress(pointer, remaining),
            }
        }
    }

    fn hold_progress(&self, pointer: u16, remaining: u16) -> Result<i64, Outcome> {
        self.holds
            .iter()
            .find(|hold| hold.next_pointer == pointer && (1..=hold.duration).contains(&remaining))
            .map(|hold| hold.progress(remaining))
            .ok_or_else(|| data_failure(None, "native playback progress"))
    }
}

fn pose_update(
    record: &oracle_record::FrameRecord,
) -> Result<Option<&oracle_record::Hit>, Outcome> {
    let mut hits = record.hits.iter().filter(|hit| hit.pc == SAMUS_POSE_UPDATE);
    let first = hits.next();
    match hits.next() {
        None => Ok(first),

        Some(_) => Err(data_failure(
            Some(record.index),
            "multiple watched intro pose updates",
        )),
    }
}

fn require_pose(found: u16, expected: u16, detail: &str) -> Result<(), Outcome> {
    if found == expected {
        Ok(())
    } else {
        Err(data_failure(None, detail))
    }
}

fn stand_left(after: &[u8]) -> Result<NativePublication, Outcome> {
    require_pose(
        word(after, 0x0a1c)?,
        2,
        "native terminal standing-left pose",
    )?;
    Ok(NativePublication::WithPad {
        finish: Some(Handoff::StandLeft),
        authority: Authority::Controlled,
    })
}

fn release(before: &[u8], after: &[u8]) -> Result<NativePublication, Outcome> {
    require_pose(
        word(after, 0x0a1c)?,
        word(before, 0x0a1c)?,
        "native release pose continuity",
    )?;
    Ok(NativePublication::WithPad {
        finish: Some(Handoff::Release),
        authority: Authority::Releasing,
    })
}

fn expected_cut(semantics: Vec<Observation>, outputs: &[Observation]) -> ExpectedCut {
    ExpectedCut {
        fields: semantics.iter().chain(outputs).cloned().collect(),
        semantic_count: semantics.len(),
        output_count: outputs.len(),
        semantics,
        replies: 0,
    }
}

struct Tapes {
    inputs: Vec<Cut>,
    expected: Vec<ExpectedCut>,
}

struct TapeCut {
    input: Cut,
    expected: ExpectedCut,
}

struct NativeTimelines {
    battle: NativeTimeline,
    approach: NativeTimeline,
    watch: NativeTimeline,
}

impl NativeTimelines {
    fn read(rom: Lorom<'_>) -> Result<Self, Outcome> {
        Ok(Self {
            battle: NativeTimeline::read(rom, 0x8694, 17, None)?,
            approach: NativeTimeline::read(rom, 0x860d, 2, Some(0x861f))?,
            watch: NativeTimeline::read(rom, 0x8623, 5, Some(0x8647))?,
        })
    }

    fn recorded(
        &self,
        records: intro_sources::RecordedRun,
        segments: &[intro_sources::Segment],
        cuts: std::ops::RangeInclusive<u64>,
    ) -> Result<Tapes, Outcome> {
        let (inputs, expected) =
            intro_sources::visit(records, segments, cuts, |_, previous, current| {
                Ok(TapeCut {
                    input: stimulus(&previous.wram, &current.wram)?,
                    expected: self.observe(&previous.wram, current)?,
                })
            })?
            .into_iter()
            .map(|TapeCut { input, expected }| (input, expected))
            .unzip();
        Ok(Tapes { inputs, expected })
    }

    fn progress(&self, phase: Phase, after: &[u8]) -> Result<Option<i64>, Outcome> {
        Ok(match phase {
            Phase::Battle => Some(self.battle.progress(after)?),
            Phase::Approach => Some(self.approach.progress(after)?),
            Phase::Watch => Some(self.watch.progress(after)?),
            Phase::Off | Phase::Locked | Phase::Released => None,
        })
    }

    fn observe(
        &self,
        before: &[u8],
        record: &oracle_record::FrameRecord,
    ) -> Result<ExpectedCut, Outcome> {
        let after = &record.wram;
        let phase = Phase::native(after)?;
        let prior = Phase::native(before)?;
        let progress = self.progress(phase, after)?;
        let pose = pose_update(record)?;
        let last = Pad::retained(after)?;
        let transition = match (prior, phase, progress, pose) {
            (Phase::Off, Phase::Battle, Some(0), _) => {
                NativePublication::Start(Handoff::StartBattle)
            }
            (Phase::Locked, Phase::Approach, Some(0), _) => {
                NativePublication::Start(Handoff::StartDiscovery)
            }
            (Phase::Battle, Phase::Locked, _, _) => stand_left(after)?,
            (Phase::Watch, Phase::Released, _, _) => release(before, after)?,
            (_, _, _, Some(_)) => match phase {
                Phase::Battle | Phase::Approach | Phase::Watch => NativePublication::WithPad {
                    finish: None,
                    authority: Authority::Controlled,
                },
                Phase::Locked => NativePublication::WithoutPad(Authority::BattleLocked),
                Phase::Off | Phase::Released => NativePublication::WithoutPad(Authority::Outside),
            },
            _ => NativePublication::Quiet,
        };
        let publication = transition.publication(last, before)?;
        let semantics = PlaybackState {
            phase,
            progress,
            last,
        }
        .fields()?;
        Ok(expected_cut(semantics, &publication.fields()?))
    }
}

struct PlaybackState {
    phase: Phase,
    progress: Option<i64>,
    last: Pad,
}

impl PlaybackState {
    fn actual(phase: ScenePhase) -> Self {
        match phase {
            ScenePhase::Battle(place) => Self::playing(Phase::Battle, place),
            ScenePhase::Approach(place) => Self::playing(Phase::Approach, place),
            ScenePhase::Watch(place) => Self::playing(Phase::Watch, place),
            ScenePhase::Off => Self::inactive(Phase::Off),
            ScenePhase::BattleLocked => Self::inactive(Phase::Locked),
            ScenePhase::Released => Self::inactive(Phase::Released),
        }
    }

    fn playing(
        phase: Phase,
        TimelinePlace {
            progress: TimelineProgress(progress),
            last,
        }: TimelinePlace,
    ) -> Self {
        Self {
            phase,
            progress: Some(i64::from(progress)),
            last: Pad::actual(last),
        }
    }

    const fn inactive(phase: Phase) -> Self {
        Self {
            phase,
            progress: None,
            last: Pad::NEUTRAL,
        }
    }

    fn fields(self) -> Result<Vec<Observation>, Outcome> {
        Ok(Vec::from([
            Observation::encoded("playback.phase", &self.phase)?,
            Observation::encoded("playback.progress", &self.progress)?,
            Observation::quantity("playback.last.held", self.last.held),
            Observation::quantity("playback.last.fresh", self.last.fresh),
        ]))
    }
}

enum NativePublication {
    Start(Handoff),
    WithPad {
        finish: Option<Handoff>,
        authority: Authority,
    },
    WithoutPad(Authority),
    Quiet,
}

impl NativePublication {
    fn publication(self, last: Pad, before: &[u8]) -> Result<Publication, Outcome> {
        Ok(match self {
            Self::Start(start) => Publication {
                start: Some(start),
                ..Publication::EMPTY
            },
            Self::WithPad { finish, authority } => Publication {
                finish,
                authority: Some(authority),
                input: Some(PublicationInput {
                    current: last,
                    previous: Pad::retained(before)?,
                }),
                ..Publication::EMPTY
            },
            Self::WithoutPad(authority) => Publication {
                authority: Some(authority),
                ..Publication::EMPTY
            },
            Self::Quiet => Publication::EMPTY,
        })
    }
}

#[derive(Clone, Copy)]
struct PublicationInput {
    current: Pad,
    previous: Pad,
}

struct Publication {
    start: Option<Handoff>,
    input: Option<PublicationInput>,
    finish: Option<Handoff>,
    authority: Option<Authority>,
}

impl Publication {
    const EMPTY: Self = Self {
        start: None,
        input: None,
        finish: None,
        authority: None,
    };

    fn actual(report: CutReport) -> Self {
        let Some(turn) = report.actor else {
            return Self {
                start: report.start,
                ..Self::EMPTY
            };
        };
        Self {
            start: report.start,
            input: turn.pad.map(|pad| PublicationInput {
                current: Pad::actual(pad.current),
                previous: Pad::actual(pad.previous),
            }),
            finish: turn.handoff,
            authority: Some(turn.authority),
        }
    }

    fn fields(&self) -> Result<[Observation; 7], Outcome> {
        Ok([
            Observation::encoded("playback.start", &self.start)?,
            Observation::encoded(
                "playback.current.held",
                &self.input.map(|input| input.current.held),
            )?,
            Observation::encoded(
                "playback.current.fresh",
                &self.input.map(|input| input.current.fresh),
            )?,
            Observation::encoded(
                "playback.previous.held",
                &self.input.map(|input| input.previous.held),
            )?,
            Observation::encoded(
                "playback.previous.fresh",
                &self.input.map(|input| input.previous.fresh),
            )?,
            Observation::encoded("playback.finish", &self.finish)?,
            Observation::encoded("playback.authority", &self.authority)?,
        ])
    }
}

pub(crate) fn actual(
    production: &Production,
    report: CutReport,
) -> Result<Vec<Observation>, Outcome> {
    let Some(&ModeState::Intro(IntroState::Playback(phase))) = production.world().mode.as_ref()
    else {
        return Err(data_failure(None, "playback owned scope"));
    };
    let mut fields = PlaybackState::actual(phase).fields()?;
    fields.extend(Publication::actual(report).fields()?);
    Ok(fields)
}

pub(crate) fn initial(production: &Production) -> Result<Vec<Observation>, Outcome> {
    actual(
        production,
        CutReport {
            start: None,
            actor: None,
        },
    )
}

#[cfg(test)]
fn walking_production() -> Production {
    let walking = scenes::playback::PadHold {
        turns: core::num::NonZeroU16::MIN,
        sample: PadSample::walking_left(),
    };
    admit_playback(
        data::assets::playback::ScenePad {
            battle: Vec::from([walking]),
            approach: Vec::from([walking]),
            watch: Vec::from([walking]),
        }
        .try_into()
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn holding_a_started_scene_keeps_its_phase_without_reissuing_the_handoff() {
    let mut production = walking_production();
    let cut = Cut {
        start: Some(SceneStart::Battle),
        actor: None,
    };
    let mut inputs = InputReader::Playback(CutTape::new(1, Vec::from([cut])));
    let output = inputs.advance(&mut production, 1).unwrap();
    let mut reader = ActualReader::Playback;
    let started = reader
        .accept(
            &inputs,
            &production,
            super::readers::Projection {
                outputs: output,
                cut: 1,
            },
        )
        .unwrap();
    let held = reader.held(&inputs, &production).unwrap();
    let start = Observation::encoded("playback.start", &Some(Handoff::StartBattle)).unwrap();
    assert_ne!(
        started.iter().position(|observation| observation == &start),
        None,
        "started must contain the battle start"
    );
    let phase = Observation::encoded("playback.phase", &Phase::Battle).unwrap();
    assert_ne!(
        held.iter().position(|observation| observation == &phase),
        None,
        "held must contain the battle phase"
    );
    let no_start = Observation::encoded("playback.start", &None::<Handoff>).unwrap();
    assert_ne!(
        held.iter().position(|observation| observation == &no_start),
        None,
        "held must contain the cleared start"
    );
}
