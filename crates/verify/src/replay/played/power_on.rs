use super::intro::{Part, Scenes};
use super::lag_schedule::ModelWork;
use super::platform::{Controller, is_polled};
use super::screens::{self, Asked, Queues};
use super::{
    Report, Stop,
    rows::{ReportSeed, Rows},
    word,
};
use crate::replay::compare::{CompareFault, Observation, ObservationLanes, compare};
use crate::replay::flashback::expected;
use crate::replay::light::ObservedLight;
use crate::replay::played::ReplayStop;
use crate::replay::{data_failure, result::Outcome, unencodable};
use crate::source;
use crate::source::{NUM_DEMO_SETS, SAMUS_PROFILE};
use ::save_files::RunSnapshot;
use flow::modes::OpeningMusicState;
use front_end::{Cartridge, CheckpointContent, FrameInput, OpeningRules};
use game::exact::save_files::{Format, profile_bytes};
use game::production::Production;
use game::production::played::{discovery::CutEnd, frame, front_end};
use game::state::video::Registers;
use oracle_record::{ApuAccess, ApuAccessKind, FrameRecord};
use render::light::ScreenLight;
use scenes::boot::{DriverUpload, PowerOnState, SOUND_LOADING};
use std::ops::ControlFlow;
use std::{ops::RangeInclusive, path::Path};
use types::file_select::Slot;

struct TurnResult {
    #[cfg(test)]
    input: front_end::Cut,
    owner: front_end::Mode,
    journey: Option<flow::modes::HandOn<()>>,
    work: ModelWork,
}

const HOLD_LEFT: source::WramWord = source::WramWord {
    name: "LOGO_TIMER",
    offset: 0x0DE2,
};

const CLEARING: u64 = 3;

const ENTRY_PORTS: [u8; 2] = [2, 3];
const SIZE_PORT: u8 = 1;

const RULES: OpeningRules = OpeningRules::REFERENCE;

fn intro_timing(cuts: Option<&[scenes::intro::CutPermissions]>) -> flow::modes::IntroCutTiming {
    use flow::modes::IntroCutTiming;
    match cuts {
        Some(schedule) => IntroCutTiming::exceptional(schedule),
        None => IntroCutTiming::Ordinary,
    }
}

const BOOT: &[&str] = &[
    "boot timing and waits between finished turns",
    super::POLLS,
    "end of the boot sound upload",
];
const MENU: &[&str] = &[
    "opening screen timing and extra completed work between polls",
    "opportunities for menu work and music loading to finish",
];
const INTRO: &str = "Intro work, room advancement and picture publication opportunities";
pub(super) const MASKED: &[&str] = &[
    "partly drawn colours, text and sprites on interrupted frames (T1)",
    "opening palette timing and retained room art outside the visible picture (T1)",
];

pub(crate) fn play(
    rows: &mut Rows,
    rom: &Path,
    row: &str,
    cuts: RangeInclusive<u64>,
) -> Result<Report, Outcome> {
    let (start, end) = cuts.into_inner();
    let report_seed = ReportSeed {
        row: row.to_owned(),
        start,
        seed_held: &[],
    };

    if start == 0 {
        play_from_boot(rows, rom, report_seed, end)
    } else {
        let later = Outcome::Unsupported {
            cut: Some(start),
            dependency: "a power-on run from a later cut".into(),
        };
        Ok(rows.report(report_seed, 0, Stop::At(later)))
    }
}

fn play_from_boot(
    rows: &mut Rows,
    rom: &Path,
    report_seed: ReportSeed,
    end: u64,
) -> Result<Report, Outcome> {
    let previous = rows.record(0)?;
    let super::ordinary::WithIntro { content, intro } = super::ordinary::Content::with_intro(rom)?;
    let run = Run::begin(&content, intro, rows, &report_seed.row)?;
    match compare_battery(run.cartridge()?, &run.admitted.format, &previous, 0) {
        Ok(()) => {
            let start = Played {
                run,
                previous,
                held: 0,
                mode: front_end::Mode::PowerOn,
            };
            play_cuts(rows, start, report_seed, end)
        }
        Err(outcome) => Ok(rows.report(report_seed, 0, Stop::At(outcome))),
    }
}

fn play_cuts(
    rows: &mut Rows,
    start: Played,
    report_seed: ReportSeed,
    end: u64,
) -> Result<Report, Outcome> {
    let flow = (1..=end).try_fold(start, |played, cut| played.next(rows, cut, end));
    let Ended { held, stop } = match flow {
        ControlFlow::Continue(played) => Ended {
            held: played.held,
            stop: Stop::End,
        },
        ControlFlow::Break(ended) => ended?,
    };
    Ok(rows.report(report_seed, held, stop))
}

struct Played<'a> {
    run: Run<'a>,
    previous: FrameRecord,
    held: u64,
    mode: front_end::Mode,
}

struct Ended {
    held: u64,
    stop: Stop,
}

#[derive(Clone, Copy)]
struct CutOf {
    cut: u64,
    end: u64,
}

struct Step {
    boundary: Boundary,
    turn: TurnResult,
}

struct Owned {
    boundary: Boundary,
    turn: TurnResult,
    expected: front_end::Mode,
}

impl Played<'_> {
    fn next(
        self,
        rows: &mut Rows,
        cut: u64,
        end: u64,
    ) -> ControlFlow<Result<Ended, Outcome>, Self> {
        match self.cut(rows, CutOf { cut, end }) {
            Ok(next) => next.map_break(Ok),
            Err(outcome) => ControlFlow::Break(Err(outcome)),
        }
    }

    fn cut(self, rows: &mut Rows, at: CutOf) -> Result<ControlFlow<Ended, Self>, Outcome> {
        let Self {
            mut run,
            previous,
            held,
            mode,
        } = self;
        let CutOf { cut, .. } = at;
        let current = rows.joined(cut, &previous)?;
        let boundary = run.boundary()?;
        match boundary {
            Boundary::Boot(_) => rows.admit(BOOT, &[]),
            Boundary::Menu => rows.admit(MENU, &[]),
            Boundary::Intro(..) => rows.admit(&[INTRO], MASKED),
        }
        let observed = ObservedCut::new(&previous, &current, cut);
        match run.step(observed, rows.checkpoint_before(cut)) {
            Ok(turn) => {
                let stepped = Self {
                    run,
                    previous: current,
                    held,
                    mode,
                };
                stepped.stepped(rows, Step { boundary, turn }, at)
            }
            Err(outcome) => Ok(ControlFlow::Break(Ended {
                held,
                stop: Stop::At(outcome),
            })),
        }
    }

    fn stepped(
        self,
        rows: &mut Rows,
        step: Step,
        at: CutOf,
    ) -> Result<ControlFlow<Ended, Self>, Outcome> {
        let CutOf { cut, .. } = at;
        rows.lag_work(cut, &self.previous, step.turn.work);
        let expected = screens::expected_mode(&self.previous.wram, self.mode)
            .map_err(|outcome| super::at(cut, outcome))?;
        match owner_difference(&self.run.production, expected, step.turn.owner) {
            Some(field) => Ok(ControlFlow::Break(Ended {
                held: self.held,
                stop: Stop::At(Outcome::Difference { cut, field }),
            })),
            None => {
                let owned = Owned {
                    boundary: step.boundary,
                    turn: step.turn,
                    expected,
                };
                self.owned(rows, &owned, at)
            }
        }
    }

    fn owned(
        mut self,
        rows: &mut Rows,
        owned: &Owned,
        at: CutOf,
    ) -> Result<ControlFlow<Ended, Self>, Outcome> {
        let CutOf { cut, .. } = at;
        self.settle(rows, owned, cut)?;
        let counted = self.held.saturating_add(1);
        match self.run.production.flight() {
            None => Ok(ControlFlow::Continue(Self {
                held: counted,
                mode: owned.expected,
                ..self
            })),
            Some(_) => {
                let flying = Flying {
                    current: self.previous,
                    held: counted,
                };
                fly_from(rows, self.run, flying, at).map(ControlFlow::Break)
            }
        }
    }

    fn settle(&mut self, rows: &mut Rows, owned: &Owned, cut: u64) -> Result<(), Outcome> {
        rows.checked_checkpoint(cut.saturating_sub(1))?;
        #[cfg(test)]
        rows.sample(cut, &self.run.production, self.run.outgoing.as_ref());
        if (!rows.is_proving_checkpoints()
            && (owned.turn.owner != self.mode || self.run.boundary()? != owned.boundary))
            || (rows.is_proving_checkpoints() && owned.turn.journey.is_some())
        {
            self.run.restore(cut)?;
        }
        Ok(())
    }
}

struct Flying {
    current: FrameRecord,
    held: u64,
}

fn arrival_difference(
    running: &super::flight::Run,
    current: &FrameRecord,
    cut: u64,
) -> Result<Option<Outcome>, Outcome> {
    let owners = running.owners()?;
    let music = owners.opening.music();
    let arrived = super::health::compare(&current.wram, &owners.arrival.health, cut)
        .and_then(|()| crate::replay::music_request::compare(current, cut, music, &music.reply()));
    Ok(arrived.err())
}

fn owner_difference(
    production: &Production,
    expected: front_end::Mode,
    owner: front_end::Mode,
) -> Option<String> {
    if production.flight().is_some() == (expected == front_end::Mode::FlightToCeres) {
        mode_difference(expected, owner)
    } else {
        Some("flight.active".into())
    }
}

fn mode_difference(expected: front_end::Mode, owner: front_end::Mode) -> Option<String> {
    if expected == owner {
        None
    } else {
        Some("game-mode.active".into())
    }
}

fn fly_from(
    rows: &mut Rows,
    run: Run,
    Flying { current, held }: Flying,
    CutOf { cut, end }: CutOf,
) -> Result<Ended, Outcome> {
    let witness = CartridgeWitness::new(run.cartridge()?)?;
    let running = super::flight::Run::running(run.production, witness);
    match arrival_difference(&running, &current, cut)? {
        Some(outcome) => Ok(Ended {
            held: held.saturating_sub(1),
            stop: Stop::At(outcome),
        }),
        None => {
            if cut == end {
                Ok(Ended {
                    held,
                    stop: Stop::End,
                })
            } else {
                let ReplayStop { held: more, stop } = super::flight::fly(
                    running,
                    rows,
                    run.content,
                    super::rows::Playback::new(
                        current,
                        run.controller,
                        cut.saturating_add(1)..=end,
                    ),
                )?;
                Ok(Ended {
                    held: held.saturating_add(more),
                    stop,
                })
            }
        }
    }
}

const fn cut_end(record: &FrameRecord) -> CutEnd {
    if super::is_finished(record) {
        CutEnd::Finished
    } else {
        CutEnd::Unfinished
    }
}

fn sound_queues(
    after: &front_end::Screens<OpeningMusicState>,
    record: &FrameRecord,
) -> Result<screens::SoundQueues, Outcome> {
    if matches!(after.screen, front_end::Screen::Intro(_))
        && super::intro::delivery::selected_picture(&record.wram)?
            == Some(scenes::intro::ScenePicture::Discovery)
    {
        Ok(screens::SoundQueues::All)
    } else {
        Ok(screens::SoundQueues::Common)
    }
}

#[derive(Clone, Copy)]
struct ObservedCut<'a> {
    previous: &'a FrameRecord,
    record: &'a FrameRecord,
    cut: u64,
    ending: CutEnd,
}

impl ObservedCut<'_> {
    const fn new<'a>(
        previous: &'a FrameRecord,
        record: &'a FrameRecord,
        cut: u64,
    ) -> ObservedCut<'a> {
        ObservedCut {
            previous,
            record,
            cut,
            ending: cut_end(record),
        }
    }

    fn music_window(
        self,
        finished: u16,
        declared: Option<&[scenes::intro::CutPermissions]>,
    ) -> Result<crate::replay::music_request::Window, Outcome> {
        use crate::replay::music_request::Window;
        use front_end::Mode;
        use scenes::intro::CutPermissions;
        let previous = screens::expected_mode(&self.previous.wram, Mode::PowerOn)?;
        let ordinary = if self.is_finished() {
            CutPermissions::ALL
        } else {
            CutPermissions::NONE
        };

        match (previous, finished) {
            (Mode::Intro, _) => {
                let permission = declared
                    .and_then(|rows| rows.first())
                    .copied()
                    .unwrap_or(ordinary);
                Ok(Window::Intro(permission))
            }
            (Mode::Title, 2) => Ok(Window::ExtraTitle),
            (mode @ (Mode::Title | Mode::FileSelect | Mode::Options), _) => Ok(Window::Menu(mode)),
            _ => Err(data_failure(Some(self.cut), "opening music owner")),
        }
    }

    const fn is_finished(self) -> bool {
        matches!(self.ending, CutEnd::Finished)
    }
}

struct Run<'a> {
    production: Production,
    outgoing: Option<Production>,
    content: &'a super::ordinary::Content,
    extra_finished: Vec<u64>,
    timing: super::witnesses::FrontEnd,
    row: String,
    admitted: Box<CheckpointContent>,
    scenes: Scenes,
    encounter_picture: expected::Expectations,
    missile_observations: crate::replay::intro_missiles::Expected,
    discovery_observations: crate::replay::discovery::Played,
    ended: Option<u64>,
    controller: Controller,
    queues: Option<Queues>,
    sounds: Vec<screens::QueuedSound>,
}

#[derive(Clone)]
pub(crate) struct CartridgeWitness {
    selected: Option<Slot>,
    started: RunSnapshot,
}

impl CartridgeWitness {
    fn new(cartridge: &Cartridge) -> Result<Self, Outcome> {
        let selected = cartridge.state.active;
        let started = cartridge
            .started()
            .cloned()
            .ok_or_else(|| data_failure(None, "Ceres flight requires the selected file"))?;
        Ok(Self { selected, started })
    }

    pub(crate) fn compare_selection(&self, cartridge: &Cartridge, cut: u64) -> Result<(), Outcome> {
        if cartridge.state.active != self.selected || cartridge.started() != Some(&self.started) {
            Err(Outcome::Difference {
                cut,
                field: "save-files.selected-file".into(),
            })
        } else {
            Ok(())
        }
    }
}

pub(crate) fn compare_battery(
    cartridge: &Cartridge,
    format: &Format,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if cartridge
        .image(format)
        .as_ref()
        .map(game::exact::save_files::BatteryImage::as_slice)
        == Some(record.sram.as_slice())
    {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "save-files.battery".into(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntroWork {
    Ready,
    Pending,
}

impl IntroWork {
    const fn at(intro: &front_end::PlayingIntro) -> Self {
        if intro.has_pending() {
            Self::Pending
        } else {
            Self::Ready
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfileWork {
    Working,
    Started,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Boundary {
    Boot(types::program::At),
    Menu,
    Intro(scenes::intro::state::IntroStage, IntroWork),
}

impl Run<'_> {
    const fn current(&self) -> &Production {
        match &self.outgoing {
            Some(outgoing) => outgoing,
            None => &self.production,
        }
    }

    fn state(&self) -> Result<&front_end::State<OpeningMusicState>, Outcome> {
        self.current()
            .front_end()
            .ok_or_else(|| data_failure(None, "expected the front end"))
    }

    fn cartridge(&self) -> Result<&Cartridge, Outcome> {
        self.production
            .cartridge()
            .ok_or_else(|| data_failure(None, "expected a front end cartridge"))
    }

    fn boundary(&self) -> Result<Boundary, Outcome> {
        Ok(match self.state()? {
            front_end::State::PowerOn(boot) => Boundary::Boot(boot.position.at),
            front_end::State::Screens(front_end::Screens {
                screen: front_end::Screen::Intro(intro),
                ..
            }) => Boundary::Intro(intro.scene.intro.stage, IntroWork::at(intro)),
            front_end::State::Screens(_) => Boundary::Menu,
        })
    }

    fn restore(&mut self, cut: u64) -> Result<(), Outcome> {
        self.production = super::restored_production(&self.production, cut)?;
        #[cfg(test)]
        super::tests::diagnostic(&format!("FRONT END CHECKPOINT {cut}"));
        Ok(())
    }

    #[cfg(test)]
    fn fork(&self, cut: u64) -> Result<Self, Outcome> {
        Ok(Self {
            production: super::restored_production(&self.production, cut)?,
            outgoing: self.outgoing.clone(),
            content: self.content,
            extra_finished: self.extra_finished.clone(),
            timing: self.timing.clone(),
            row: self.row.clone(),
            admitted: self.admitted.clone(),
            scenes: self.scenes.clone(),
            encounter_picture: self.encounter_picture.clone(),
            missile_observations: self.missile_observations.clone(),
            discovery_observations: self.discovery_observations.clone(),
            ended: self.ended,
            controller: self.controller,
            queues: self.queues.clone(),
            sounds: self.sounds.clone(),
        })
    }

    fn begin<'a>(
        content: &'a super::ordinary::Content,
        intro: import::intro::Places,
        rows: &Rows,
        row: &str,
    ) -> Result<Run<'a>, Outcome> {
        let image = &content.rom;
        let assets = &content.assets;
        let scenes = Scenes::from_import(assets, intro, Part::Opening);
        let production = Production::start(assets, RULES)
            .map_err(|fault| data_failure(Some(0), &crate::replay::failure_text(&fault)))?;
        let Some(game::production::SceneContent::FrontEnd(admitted)) = &production.content().scene
        else {
            return Err(data_failure(Some(0), "expected an opening"));
        };
        let shared = admitted.clone();
        Ok(Run {
            production,
            outgoing: None,
            content,
            extra_finished: rows.extra_finished()?,
            timing: rows.witnesses()?.front_end()?.clone(),
            row: row.to_owned(),
            admitted: shared,
            scenes,
            encounter_picture: expected::Expectations::new(image.lorom())?,
            missile_observations: crate::replay::intro_missiles::Expected::load(image.lorom())?,
            discovery_observations: crate::replay::discovery::Played::default(),
            ended: None,
            controller: Controller::default(),
            queues: None,
            sounds: Vec::new(),
        })
    }

    fn intro_permissions(
        &self,
        observed: ObservedCut<'_>,
    ) -> Option<Vec<scenes::intro::CutPermissions>> {
        let intro = self.timing.intro_permissions();
        if intro.is_covering(&self.row, observed.cut) {
            declared_permissions(intro.declarations(observed.cut), observed)
        } else {
            None
        }
    }

    fn step(
        &mut self,
        observed: ObservedCut<'_>,
        checkpoint: Option<u64>,
    ) -> Result<TurnResult, Outcome> {
        let cut = observed.cut;
        let before = self.state()?.clone();
        let upload = driver_upload(&before, observed);
        admit_upload(&before, upload, cut)?;
        let pressed = screens::pressed(self.controller);
        let work = self.finished_work(&before, observed)?;
        let frame = FrameInput {
            load: self.timing.load(&self.row, cut),
            work_end: self.timing.work_end(&self.row, cut),
            work: frame_end(work, pressed),
            upload,
        };
        let timing = self.intro_permissions(observed);
        let window = music_window(&before, observed, work, timing.as_deref())?;
        let profile = self.profile_work()?;
        let input = front_end_cut(frame, pressed, timing.as_deref());
        let report = self.advance(input, observed, checkpoint)?;
        self.compare_music(&report, observed, window)?;
        self.compare_intro_publication(&report, observed)?;
        self.compare_saves(observed, profile)?;
        if upload == DriverUpload::Ended {
            self.ended = Some(cut);
        }
        self.compare_after(&before, observed, &report)?;
        Ok(TurnResult {
            #[cfg(test)]
            input,
            owner: report.music.active,
            journey: report.ceres_flight,
            work: ModelWork::FrontEnd {
                turns_finished: work,
                sound_requests: report.sounds.len(),
            },
        })
    }

    fn finished_work(
        &self,
        before: &front_end::State<OpeningMusicState>,
        observed: ObservedCut<'_>,
    ) -> Result<u16, Outcome> {
        match before {
            front_end::State::PowerOn(_) => match observed.ending {
                CutEnd::Finished => Ok(1),
                CutEnd::Unfinished => Ok(0),
            },
            front_end::State::Screens(_) => screens::finished_frames(
                observed.previous,
                observed.record,
                match self.extra_finished.binary_search(&observed.cut) {
                    Ok(_) => screens::Completion::Extra,
                    Err(_) => screens::Completion::Native,
                },
            )
            .map_err(|outcome| super::at(observed.cut, outcome)),
        }
    }

    fn profile_work(&self) -> Result<ProfileWork, Outcome> {
        match self.cartridge()?.started() {
            Some(_) => Ok(ProfileWork::Started),
            None => Ok(ProfileWork::Working),
        }
    }

    fn compare_saves(
        &self,
        observed: ObservedCut<'_>,
        profile: ProfileWork,
    ) -> Result<(), Outcome> {
        if matches!(self.state()?, front_end::State::Screens(_)) {
            compare_battery(
                self.cartridge()?,
                &self.admitted.format,
                observed.record,
                observed.cut,
            )?;
        }
        if profile == ProfileWork::Working {
            self.compare_working_profile(observed.record, observed.cut)?;
        }
        Ok(())
    }

    fn compare_after(
        &mut self,
        before: &front_end::State<OpeningMusicState>,
        observed: ObservedCut<'_>,
        report: &front_end::FrameReport,
    ) -> Result<(), Outcome> {
        match (before, self.state()?.clone()) {
            (front_end::State::PowerOn(_), front_end::State::PowerOn(after)) => {
                self.compare_power_on(after, observed)
            }
            (_, front_end::State::Screens(after)) => {
                self.admit_queues(observed)?;
                screens::opening_sounds(
                    &self.content.assets.sound.content.effect_bank,
                    &report.sounds,
                    &mut self.sounds,
                )?;
                self.compare_screens(&after, observed)
            }
            (front_end::State::Screens(_), front_end::State::PowerOn(_)) => Err(data_failure(
                Some(observed.cut),
                "played front end back at power-on",
            )),
        }
    }

    fn advance(
        &mut self,
        input: front_end::Cut,
        observed: ObservedCut<'_>,
        checkpoint: Option<u64>,
    ) -> Result<front_end::FrameReport, Outcome> {
        let cut = observed.cut;
        let output = super::advance_checked(
            &mut self.production,
            game::production::SceneFrame::FrontEnd(input),
            cut,
            checkpoint,
        )?;
        self.outgoing = output.outgoing;
        let Some(game::production::SceneOutputs::FrontEnd(report)) = output.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };

        match &report.cartridge_boot {
            Some(boot)
                if NUM_DEMO_SETS.read(&observed.record.wram).ok() != Some(boot.demos.sets()) =>
            {
                Err(Outcome::Difference {
                    cut,
                    field: "save-files.demos".to_owned(),
                })
            }
            _ => Ok(*report),
        }
    }

    fn admit_queues(&mut self, observed: ObservedCut<'_>) -> Result<(), Outcome> {
        self.queues = match self.queues.take() {
            Some(queues) => Some(queues),
            None => Some(
                Queues::read(observed.previous)
                    .map_err(|outcome| super::at(observed.cut, outcome))?,
            ),
        };
        Ok(())
    }

    fn compare_working_profile(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(run) = self.cartridge()?.started() else {
            return Ok(());
        };
        let profile =
            profile_bytes(&run.profile).map_err(|button| unencodable(Some(cut), button))?;
        if SAMUS_PROFILE.read(&record.wram).ok() == Some(&profile) {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "save-files.working-profile".to_owned(),
            })
        }
    }

    fn compare_power_on(
        &self,
        after: PowerOnState,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        let record = observed.record;
        let cut = observed.cut;
        let ending = observed.ending;
        let compared = Compared::at(ending, self.ended, cut);
        let expected = compared.observations(&Fields::recorded(record)?)?;
        let actual = compared.observations(&Fields::played(after))?;
        differs(&expected, &actual, cut)
    }

    fn compare_music(
        &self,
        report: &front_end::FrameReport,
        observed: ObservedCut<'_>,
        window: crate::replay::music_request::Window,
    ) -> Result<(), Outcome> {
        use crate::replay::music_request;
        let front_end::State::Screens(screens) = self.state()? else {
            return Ok(());
        };
        let cut = observed.cut;
        music_request::compare(
            observed.record,
            cut,
            screens.opening.music(),
            &report.music.reply,
        )?;
        let records = crate::replay::departure::ReceivingCut {
            previous: observed.previous,
            current: observed.record,
            cut,
        };
        music_request::compare_opening(records, window, &report.music)
            .map_err(|error| super::at(cut, error))
    }

    fn compare_intro_publication(
        &self,
        report: &front_end::FrameReport,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        if self
            .timing
            .intro_permissions()
            .is_covering(&self.row, observed.cut)
        {
            self.compare_covered_intro(report, observed)
        } else {
            Ok(())
        }
    }

    fn compare_covered_intro(
        &self,
        report: &front_end::FrameReport,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        let Some(expected) = intro_picture_boundary(observed.cut) else {
            return Ok(());
        };
        let cut = observed.cut;
        let actual = match report.intro_picture {
            Some(_) => IntroPicture::Published,
            None => IntroPicture::Held,
        };
        compare_intro_picture(expected, actual, cut)?;
        let front_end::State::Screens(front_end::Screens {
            screen: front_end::Screen::Intro(intro),
            ..
        }) = self.state()?
        else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        let battle = intro
            .actors
            .battle
            .as_ref()
            .ok_or(Outcome::CheckpointFailure { cut })?;
        let draw = expected::draw(&battle.encounter_draw)
            .map_err(|refusal| crate::replay::sprite_refusal(Some(cut), refusal))?;
        let native = self
            .encounter_picture
            .oam(&observed.record.oam)
            .ok_or_else(|| data_failure(Some(cut), "intro encounter drawing"))?;
        compare_encounter_draw(&draw, &native, cut)?;
        let composite =
            super::intro::flashback_composite_row(observed.record, &intro.scene.colours)?;
        differs(&[composite.expected], &[composite.actual], cut)
    }

    fn compare_pad(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        if is_polled(record) {
            self.compare_polled_pad(record, cut)
        } else {
            Ok(())
        }
    }

    fn compare_polled_pad(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let held = word(&record.wram, source::JOYPAD1_LASTKEYS)?;
        let pressed = word(&record.wram, source::JOYPAD1_NEWKEYS)?;
        if held == self.controller.held && pressed == self.controller.pressed {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "played pad alignment"))
        }
    }

    fn asked(
        &mut self,
        observed: ObservedCut<'_>,
        sound_queues: screens::SoundQueues,
    ) -> Result<Option<Asked>, Outcome> {
        let record = observed.record;
        let cut = observed.cut;
        match (observed.ending, &self.queues) {
            (CutEnd::Finished, Some(queues)) => {
                let mut played = std::mem::take(&mut self.sounds);
                played.sort_unstable_by(|left, right| left.queue_order(*right));
                let expected = queues
                    .added(record, sound_queues)
                    .map_err(|outcome| super::at(cut, outcome))?;
                self.queues =
                    Some(Queues::read(record).map_err(|outcome| super::at(cut, outcome))?);
                Ok(Some(Asked { expected, played }))
            }
            (CutEnd::Unfinished, _) | (CutEnd::Finished, None) => Ok(None),
        }
    }

    fn compare_screens(
        &mut self,
        after: &front_end::Screens<OpeningMusicState>,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        let record = observed.record;
        let cut = observed.cut;
        self.controller = self.controller.read(record);
        self.compare_pad(record, cut)?;
        let sound_queues = sound_queues(after, record)?;
        let asked = self.asked(observed, sound_queues)?;
        let frame = self
            .production
            .frame_clock()
            .ok_or(Outcome::CheckpointFailure { cut })?;
        let mut pairs = screens::compared(record, after, frame, asked)
            .map_err(|outcome| super::at(cut, outcome))?;
        if let front_end::Screen::Intro(intro) = &after.screen {
            let scene = self.compare_intro(intro, frame, observed)?;
            pairs.expected.extend(scene.expected);
            pairs.actual.extend(scene.actual);
        }
        differs(&pairs.expected, &pairs.actual, cut)
    }
    fn compare_intro_random(
        &self,
        observed: ObservedCut<'_>,
        counts: frame::State,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        if self
            .timing
            .intro_permissions()
            .is_covering(&self.row, observed.cut)
            && is_draw_boundary(observed.cut)
        {
            pairs.expected.push(Observation::quantity(
                "front-end.random",
                i64::from(word(&observed.record.wram, source::RANDOM_NUMBER)?),
            ));
            let shared_random::RandomNumber(number) = counts.random.number;
            pairs
                .actual
                .push(Observation::quantity("front-end.random", i64::from(number)));
        }
        Ok(())
    }

    fn compare_intro(
        &mut self,
        intro: &front_end::PlayingIntro,
        counts: frame::State,
        observed: ObservedCut<'_>,
    ) -> Result<screens::Pairs, Outcome> {
        use scenes::intro::state::FightVisibility;

        let record = observed.record;
        let mut pairs = screens::Pairs::default();
        self.compare_intro_random(observed, counts, &mut pairs)?;
        let picture = super::intro::delivery::selected_picture(&record.wram)?;
        self.compare_intro_scene(intro, observed, &mut pairs)?;
        add_lanes(&mut pairs, self.intro_population(intro, observed, picture)?);
        let fight = shown_fight(intro);
        let visibility = crate::replay::intro_rooms::fight_visibility(&record.wram)?;
        let encounter = intro
            .actors
            .battle
            .as_ref()
            .filter(|_| fight == FightVisibility::InFront)
            .map(|battle| &battle.encounter);
        let active_fight = match picture {
            Some(scenes::intro::ScenePicture::Discovery) => FightVisibility::Hidden,
            _ => visibility,
        };
        add_lanes(
            &mut pairs,
            crate::replay::flashback::played_state(record, active_fight, encounter)?,
        );
        add_lanes(
            &mut pairs,
            crate::replay::intro_rooms::opening_fields(&intro.actors, &record.wram)?,
        );
        add_lanes(&mut pairs, self.intro_discovery(intro, observed)?);
        self.compare_weapons(intro, observed, &mut pairs)?;
        Ok(pairs)
    }

    fn compare_intro_scene(
        &mut self,
        intro: &front_end::PlayingIntro,
        observed: ObservedCut<'_>,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        let record = observed.record;
        let cut = observed.cut;
        let scene_observations = self
            .scenes
            .compared(record, &intro.scene)
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(scene_observations.expected);
        pairs.actual.extend(scene_observations.actual);
        if matches!(cut, 2_388..=2_394 | 2_425..=2_427) {
            super::intro::suit_tint(record, &intro.scene.colours)
                .map_err(|outcome| super::at(cut, outcome))?;
        }
        if matches!(record.video_frame, 2331 | 2335) && observed.is_finished() {
            let flashback = super::intro::flashback_composite_row(record, &intro.scene.colours)?;
            pairs.expected.push(flashback.expected);
            pairs.actual.push(flashback.actual);
        }
        Ok(())
    }

    fn intro_population(
        &self,
        intro: &front_end::PlayingIntro,
        observed: ObservedCut<'_>,
        picture: Option<scenes::intro::ScenePicture>,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        use game::production::played::intro_rooms;
        use scenes::intro::state::FightVisibility;

        let record = observed.record;
        let actors = &intro.actors;
        let fight = shown_fight(intro);
        let room = actors
            .rooms
            .as_ref()
            .and_then(intro_rooms::State::active)
            .filter(|&kind| is_room_shown(kind, fight, actors.discovery.as_ref()));
        let content = self
            .admitted
            .scenes
            .actors
            .as_ref()
            .ok_or_else(|| data_failure(Some(observed.cut), "power-on intro room content"))?;
        let visibility = crate::replay::intro_rooms::fight_visibility(&record.wram)?;
        crate::replay::intro_rooms::populated(
            room,
            &content.room.rooms,
            &record.wram,
            match (visibility, picture) {
                (FightVisibility::Hidden, _) => None,
                (FightVisibility::InFront, Some(scenes::intro::ScenePicture::Discovery)) => {
                    Some(intro_rooms::RoomStart::Discovery)
                }
                (FightVisibility::InFront, _) => Some(intro_rooms::RoomStart::Fight),
            },
        )
    }

    fn intro_discovery(
        &mut self,
        intro: &front_end::PlayingIntro,
        observed: ObservedCut<'_>,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        self.discovery_observations
            .compared(
                observed.previous,
                observed.record,
                crate::replay::discovery::PlayedScene {
                    art: self
                        .admitted
                        .scenes
                        .actors
                        .as_ref()
                        .and_then(|cast| cast.discovery.as_ref()),
                    encounter: intro
                        .actors
                        .discovery
                        .as_ref()
                        .map(front_end::DiscoveryRoom::encounter),
                },
            )
            .map_err(|outcome| super::at(observed.cut, outcome))
    }

    fn compare_weapons(
        &self,
        intro: &front_end::PlayingIntro,
        observed: ObservedCut<'_>,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        let record = observed.record;
        let cut = observed.cut;
        let ending = observed.ending;
        match &intro.actors.battle {
            Some(battle) => {
                let room = intro
                    .actors
                    .rooms
                    .as_ref()
                    .ok_or_else(|| data_failure(Some(cut), "played battle room"))?;
                let missiles = self.missile_observations.played(
                    record,
                    crate::replay::intro_missiles::WeaponState {
                        shots: &room.actor.shots,
                        stock: intro.actors.ammunition(types::supplies::Ammo::Missiles),
                        selection: room.actor.carry.selection,
                        protection: intro.actors.cannon_protection(),
                    },
                    match ending {
                        CutEnd::Finished => Some(&battle.weapon_draws),
                        CutEnd::Unfinished => None,
                    },
                )?;
                pairs.expected.extend(missiles.expected);
                pairs.actual.extend(missiles.actual);
            }
            None => self.compare_made_missiles(intro, record, pairs)?,
        }
        Ok(())
    }

    fn compare_made_missiles(
        &self,
        intro: &front_end::PlayingIntro,
        record: &FrameRecord,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        if let (None, Some(room)) = (&intro.actors.discovery, &intro.actors.rooms) {
            let missiles = self.missile_observations.made(record, &room.actor.shots)?;
            pairs.expected.extend(missiles.expected);
            pairs.actual.extend(missiles.actual);
        }
        Ok(())
    }
}

fn is_fight_pending(rooms: Option<&game::production::played::intro_rooms::State>) -> bool {
    matches!(rooms, Some(room)
        if room.is_pending() && room.active() == Some(game::production::played::intro_rooms::RoomStart::Fight))
}

fn declared_permissions(
    declarations: Vec<super::witnesses::IntroPermission>,
    observed: ObservedCut<'_>,
) -> Option<Vec<scenes::intro::CutPermissions>> {
    if observed.is_finished() && declarations.is_empty() {
        None
    } else {
        Some(
            declarations
                .into_iter()
                .map(super::witnesses::IntroPermission::permissions)
                .collect(),
        )
    }
}

fn is_room_shown(
    kind: game::production::played::intro_rooms::RoomStart,
    fight: scenes::intro::state::FightVisibility,
    discovery: Option<&front_end::DiscoveryRoom>,
) -> bool {
    use game::production::played::intro_rooms::RoomStart;
    (kind == RoomStart::Fight && fight == scenes::intro::state::FightVisibility::InFront)
        || (kind == RoomStart::Discovery
            && matches!(discovery, Some(room)
                if room.encounter().order != scenes::discovery::state::DiscoveryOrder::Hidden))
}

const fn is_draw_boundary(cut: u64) -> bool {
    matches!(
        cut,
        569 | 2219
            | 2320
            | 2325
            | 2350
            | 2739
            | 3517
            | 3646
            | 4323
            | 4941
            | 5070
            | 5344
            | 6012
            | 6141
            | 6415
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntroPicture {
    Held,
    Published,
}

const fn intro_picture_boundary(cut: u64) -> Option<IntroPicture> {
    match cut {
        2320 | 2325 => Some(IntroPicture::Held),
        2321 | 2326 => Some(IntroPicture::Published),
        _ => None,
    }
}

fn front_end_cut(
    end: FrameInput,
    pressed: types::Set<types::ControllerButton>,
    timing: Option<&[scenes::intro::CutPermissions]>,
) -> front_end::Cut {
    front_end::Cut {
        end,
        in_flight: pressed,
        intro: intro_timing(timing),
    }
}

fn music_window(
    before: &front_end::State<OpeningMusicState>,
    observed: ObservedCut<'_>,
    work: u16,
    timing: Option<&[scenes::intro::CutPermissions]>,
) -> Result<crate::replay::music_request::Window, Outcome> {
    match before {
        front_end::State::PowerOn(_) => Ok(crate::replay::music_request::Window::BootRelease),
        front_end::State::Screens(_) => observed.music_window(work, timing),
    }
}

fn driver_upload(
    before: &front_end::State<OpeningMusicState>,
    observed: ObservedCut<'_>,
) -> DriverUpload {
    if matches!(before, front_end::State::PowerOn(_))
        && upload_end(&observed.record.apu_log).is_some()
    {
        DriverUpload::Ended
    } else {
        DriverUpload::Continuing
    }
}

const fn frame_end(
    work: u16,
    pressed: types::Set<types::ControllerButton>,
) -> scenes::menu::FrameEnd {
    match work {
        0 => scenes::menu::FrameEnd::NoneFinished,
        1 => scenes::menu::FrameEnd::OneFinished(pressed),
        _ => scenes::menu::FrameEnd::TwoFinished([pressed, pressed]),
    }
}

fn admit_upload(
    before: &front_end::State<OpeningMusicState>,
    upload: DriverUpload,
    cut: u64,
) -> Result<(), Outcome> {
    if upload == DriverUpload::Ended
        && !matches!(before, front_end::State::PowerOn(power_on) if power_on.position == SOUND_LOADING)
    {
        Err(data_failure(
            Some(cut),
            "power-on upload end outside the load",
        ))
    } else {
        Ok(())
    }
}

fn compare_intro_picture(
    expected: IntroPicture,
    actual: IntroPicture,
    cut: u64,
) -> Result<(), Outcome> {
    if actual == expected {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "front-end.intro-picture-publication".into(),
        })
    }
}

fn compare_encounter_draw(expected: &[u8], actual: &[u8], cut: u64) -> Result<(), Outcome> {
    if actual == expected {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "front-end.intro-encounter-draw".into(),
        })
    }
}

fn differs(expected: &[Observation], actual: &[Observation], cut: u64) -> Result<(), Outcome> {
    compare(expected, actual).map_err(|fault| match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::MissingActual(field) => {
            data_failure(Some(cut), &format!("played comparison missing {field}"))
        }
        CompareFault::EmptyExpected | CompareFault::DuplicateField(_) => {
            data_failure(Some(cut), "played comparison schema")
        }
    })
}

fn upload_end(log: &[ApuAccess]) -> Option<usize> {
    let writes: Vec<&ApuAccess> = log
        .iter()
        .filter(|access| access.kind == ApuAccessKind::CpuWrite)
        .collect();
    writes.windows(2).position(is_upload_end)
}

fn is_upload_end(pair: &[&ApuAccess]) -> bool {
    matches!(pair, [entry, size] if ENTRY_PORTS.contains(&entry.port)
        && size.port == SIZE_PORT
        && size.value == 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Compared {
    screen: Screen,
    counters: [Option<Counter>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Blank,
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counter {
    FinishedFrames,
    Hold,
}

impl Compared {
    fn at(ending: CutEnd, ended: Option<u64>, cut: u64) -> Self {
        let finished = match (ended, ending) {
            (Some(upload), _) if cut.saturating_sub(upload) < CLEARING => None,
            (None, CutEnd::Unfinished) if cut < 167 => None,
            _ => Some(Counter::FinishedFrames),
        };
        let counters = [
            finished,
            if (33..=152).contains(&cut) {
                Some(Counter::Hold)
            } else {
                None
            },
        ];
        Self {
            screen: if cut < 18 {
                Screen::Blank
            } else {
                Screen::Whole
            },
            counters,
        }
    }

    fn observations(self, fields: &Fields) -> Result<Vec<Observation>, Outcome> {
        let screen = match self.screen {
            Screen::Blank => Observation::encoded("power-on.blank", &fields.screen.blanking())?,
            Screen::Whole => Observation::encoded("power-on.screen", &fields.screen)?,
        };
        let counters = self
            .counters
            .into_iter()
            .flatten()
            .filter_map(|counter| match counter {
                Counter::FinishedFrames => Some(Observation::quantity(
                    "power-on.finished-frames",
                    i64::from(fields.finished_frames),
                )),
                Counter::Hold => fields
                    .hold
                    .map(|hold| Observation::quantity("power-on.hold", i64::from(hold))),
            });
        Ok(core::iter::once(screen).chain(counters).collect())
    }
}

pub(super) fn display(light: ScreenLight) -> ObservedLight {
    let mut registers = Registers::default();
    game::exact::light::write(&mut registers, light);
    ObservedLight::committed(&registers)
}

struct Fields {
    screen: ObservedLight,
    finished_frames: u16,
    hold: Option<u16>,
}

impl Fields {
    fn recorded(record: &FrameRecord) -> Result<Self, Outcome> {
        Ok(Self {
            screen: ObservedLight::recorded(record.ppu.inidisp),
            finished_frames: word(&record.wram, source::NMI_FRAME_COUNTER)?,
            hold: Some(word(&record.wram, HOLD_LEFT)?),
        })
    }

    fn played(state: PowerOnState) -> Self {
        let scenes::boot::FinishedFrames(finished_frames) = state.frames;
        Self {
            screen: display(state.screen),
            finished_frames,
            hold: RULES
                .screens
                .power_on
                .logo_hold_left(state.position)
                .map(|scenes::boot::LogoHoldFrames(frames)| frames),
        }
    }
}

#[cfg(test)]
mod tests;

fn add_lanes(pairs: &mut screens::Pairs, lanes: ObservationLanes<Vec<Observation>>) {
    pairs.expected.extend(lanes.expected);
    pairs.actual.extend(lanes.actual);
}

fn shown_fight(intro: &front_end::PlayingIntro) -> scenes::intro::state::FightVisibility {
    if is_fight_pending(intro.actors.rooms.as_ref()) {
        scenes::intro::state::FightVisibility::InFront
    } else {
        intro.scene.intro.fight
    }
}
