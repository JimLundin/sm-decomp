use super::intro::{Part, Scenes};
use super::lag_schedule::ModelWork;
use super::platform::{Controller, is_polled};
use super::screens::{self, Asked, Queues};
use super::{
    Report, Stop,
    rows::{ReportSeed, Rows},
    word,
};
use crate::replay::compare::{CompareFault, Observation, compare};
use crate::replay::flashback::expected;
use crate::replay::light::ObservedLight;
use crate::replay::played::ReplayStop;
use crate::replay::{data_failure, result::Outcome, unencodable};
use crate::source;
use crate::source::{NUM_DEMO_SETS, SAMUS_PROFILE};
use ::save_files::RunSnapshot;
use flow::modes::OpeningMusicState;
use front_end::{Cartridge, CheckpointContent, FrameInput, Rules};
use game::exact::save_files::{Format, profile_bytes};
use game::production::Production;
use game::production::played::{discovery::CutEnd, frame, front_end};
use game::state::video::Registers;
use oracle_record::{ApuAccess, ApuAccessKind, FrameRecord};
use render::light::ScreenLight;
use scenes::boot::{DriverUpload, PowerOnState, SOUND_LOADING};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::{ops::RangeInclusive, path::Path};
use types::file_select::Slot;

struct TurnResult {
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

const RULES: Rules = Rules::REFERENCE;

const fn intro_timing(
    cuts: Option<&[scenes::intro::CutPermissions]>,
) -> flow::modes::IntroCutTiming<'_> {
    use flow::modes::IntroCutTiming;
    match cuts {
        Some(schedule) => IntroCutTiming::Exceptional(schedule),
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
        seed_held: Vec::new(),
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
    let run = Run::begin(rom, rows, &report_seed.row)?;
    match compare_battery(run.cartridge()?, &run.admitted.format, &previous, 0) {
        Ok(()) => play_cuts(rows, Booted { run, previous }, report_seed, end),
        Err(outcome) => Ok(rows.report(report_seed, 0, Stop::At(outcome))),
    }
}

struct Booted {
    run: Run,
    previous: FrameRecord,
}

fn play_cuts(
    rows: &mut Rows,
    Booted { run, previous }: Booted,
    report_seed: ReportSeed,
    end: u64,
) -> Result<Report, Outcome> {
    let start = Played {
        run,
        previous,
        held: 0,
        mode: front_end::Mode::PowerOn,
    };
    let flow = (1..=end).try_fold(start, |played, cut| next_cut(rows, played, cut, end));
    let Ended { held, stop } = match flow {
        ControlFlow::Continue(played) => Ended {
            held: played.held,
            stop: Stop::End,
        },
        ControlFlow::Break(ended) => ended?,
    };
    Ok(rows.report(report_seed, held, stop))
}

struct Played {
    run: Run,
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

struct Stepped {
    run: Run,
    current: FrameRecord,
    boundary: Boundary,
    turn: TurnResult,
    held: u64,
    mode: front_end::Mode,
}

struct Flying {
    run: Run,
    current: FrameRecord,
    held: u64,
}

fn next_cut(
    rows: &mut Rows,
    played: Played,
    cut: u64,
    end: u64,
) -> ControlFlow<Result<Ended, Outcome>, Played> {
    match played_cut(rows, played, CutOf { cut, end }) {
        Ok(next) => next.map_break(Ok),
        Err(outcome) => ControlFlow::Break(Err(outcome)),
    }
}

fn played_cut(
    rows: &mut Rows,
    Played {
        mut run,
        previous,
        held,
        mode,
    }: Played,
    at: CutOf,
) -> Result<ControlFlow<Ended, Played>, Outcome> {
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
            let stepped = Stepped {
                run,
                current,
                boundary,
                turn,
                held,
                mode,
            };
            stepped_cut(rows, stepped, at)
        }
        Err(outcome) => Ok(ControlFlow::Break(Ended {
            held,
            stop: Stop::At(outcome),
        })),
    }
}

fn stepped_cut(
    rows: &mut Rows,
    stepped: Stepped,
    at: CutOf,
) -> Result<ControlFlow<Ended, Played>, Outcome> {
    let CutOf { cut, .. } = at;
    rows.lag_work(cut, &stepped.current, stepped.turn.work);
    let expected = screens::expected_mode(&stepped.current.wram, stepped.mode)
        .map_err(|outcome| super::at(cut, outcome))?;
    match owner_difference(&stepped.run.production, expected, stepped.turn.owner) {
        Some(field) => Ok(ControlFlow::Break(Ended {
            held: stepped.held,
            stop: Stop::At(Outcome::Difference { cut, field }),
        })),
        None => owned_cut(rows, stepped, expected, at),
    }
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

fn owned_cut(
    rows: &mut Rows,
    Stepped {
        mut run,
        current,
        boundary,
        turn,
        held,
        mode,
    }: Stepped,
    expected: front_end::Mode,
    at: CutOf,
) -> Result<ControlFlow<Ended, Played>, Outcome> {
    let CutOf { cut, .. } = at;
    rows.checked_checkpoint(cut.saturating_sub(1))?;
    #[cfg(test)]
    rows.sample(cut, &run.production, run.outgoing.as_ref());
    if (!rows.is_proving_checkpoints() && (turn.owner != mode || run.boundary()? != boundary))
        || (rows.is_proving_checkpoints() && turn.journey.is_some())
    {
        run.restore(cut)?;
    }
    let counted = held.saturating_add(1);
    match run.production.flight() {
        None => Ok(ControlFlow::Continue(Played {
            run,
            previous: current,
            held: counted,
            mode: expected,
        })),
        Some(_) => {
            let flying = Flying {
                run,
                current,
                held: counted,
            };
            fly_from(rows, flying, at).map(ControlFlow::Break)
        }
    }
}

fn fly_from(
    rows: &mut Rows,
    Flying { run, current, held }: Flying,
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
                    &run.content,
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

impl<'a> ObservedCut<'a> {
    const fn new(previous: &'a FrameRecord, record: &'a FrameRecord, cut: u64) -> Self {
        Self {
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

#[derive(Clone, Copy)]
struct IntroFrame<'a> {
    intro: &'a front_end::PlayingIntro,
    counts: frame::State,
}

struct Run {
    production: Production,
    outgoing: Option<Production>,
    content: std::rc::Rc<super::ordinary::Content>,
    extra_finished: Vec<u64>,
    timing: super::witnesses::FrontEnd,
    row: String,
    admitted: Arc<CheckpointContent>,
    scenes: Scenes,
    encounter_picture: expected::Expectations,
    missile_observations: crate::replay::intro_missiles::Expected,
    discovery_observations: crate::replay::discovery::Played,
    ended: Option<u64>,
    controller: Controller,
    effects: Arc<sound::EffectBank>,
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

    pub(crate) fn compare(
        &self,
        (cartridge, format): (&Cartridge, &Format),
        (record, cut): (&FrameRecord, u64),
    ) -> Result<(), Outcome> {
        if cartridge.state.active != self.selected || cartridge.started() != Some(&self.started) {
            Err(Outcome::Difference {
                cut,
                field: "save-files.selected-file".into(),
            })
        } else {
            compare_battery(cartridge, format, record, cut)
        }
    }
}

fn compare_battery(
    cartridge: &Cartridge,
    format: &Format,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if cartridge.image(format).as_slice() == record.sram.as_ref() {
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

impl Run {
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
            .world()
            .cartridge
            .as_deref()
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
            content: self.content.clone(),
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
            effects: Arc::clone(&self.effects),
            queues: self.queues.clone(),
            sounds: self.sounds.clone(),
        })
    }

    fn begin(rom: &Path, rows: &Rows, row: &str) -> Result<Self, Outcome> {
        let super::ordinary::WithIntro { content, intro } =
            super::ordinary::Content::with_intro(rom)?;
        let shared_content = std::rc::Rc::new(content);
        let image = &shared_content.rom;
        let assets = &shared_content.assets;
        let scenes = Scenes::from_import(assets, intro, Part::Opening);
        let production = Production::start(assets, RULES)
            .map_err(|fault| data_failure(Some(0), &crate::replay::failure_text(&fault)))?;
        let Some(game::production::SceneContent::FrontEnd(admitted)) = &production.content().scene
        else {
            return Err(data_failure(Some(0), "expected an opening"));
        };
        let shared = Arc::clone(admitted);
        let discovery_observations = crate::replay::discovery::Played::new(
            shared
                .scenes
                .actors
                .as_ref()
                .and_then(|actors| actors.discovery.as_ref()),
        );
        Ok(Self {
            production,
            outgoing: None,
            content: shared_content.clone(),
            extra_finished: rows.extra_finished()?,
            timing: rows.witnesses()?.front_end()?.clone(),
            row: row.to_owned(),
            admitted: shared,
            scenes,
            encounter_picture: expected::Expectations::new(image.lorom())?,
            missile_observations: crate::replay::intro_missiles::Expected::load(image.lorom())?,
            discovery_observations,
            ended: None,
            controller: Controller::default(),
            effects: Arc::new(assets.sound.content.effect_bank.clone()),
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
        let ObservedCut { record, cut, .. } = observed;
        let before = self.state()?.clone();
        let upload = if matches!(before, front_end::State::PowerOn(_))
            && upload_end(&record.apu_log).is_some()
        {
            DriverUpload::Ended
        } else {
            DriverUpload::Continuing
        };
        admit_upload(&before, upload, cut)?;
        let pressed = screens::pressed(self.controller);
        let work = match before {
            front_end::State::PowerOn(_) => match observed.ending {
                CutEnd::Finished => 1,
                CutEnd::Unfinished => 0,
            },
            front_end::State::Screens(_) => screens::finished_frames(
                observed.previous,
                record,
                match self.extra_finished.binary_search(&cut) {
                    Ok(_) => screens::Completion::Extra,
                    Err(_) => screens::Completion::Native,
                },
            )
            .map_err(|outcome| super::at(cut, outcome))?,
        };
        let frame = FrameInput {
            load: self.timing.load(&self.row, cut),
            work_end: self.timing.work_end(&self.row, cut),
            work: match work {
                0 => scenes::menu::FrameEnd::NoneFinished,
                1 => scenes::menu::FrameEnd::OneFinished(pressed),
                _ => scenes::menu::FrameEnd::TwoFinished([pressed, pressed]),
            },
            upload,
        };
        let timing = self.intro_permissions(observed);
        let window = match before {
            front_end::State::PowerOn(_) => crate::replay::music_request::Window::BootRelease,
            front_end::State::Screens(_) => observed.music_window(work, timing.as_deref())?,
        };
        let profile = match self.cartridge()?.started() {
            Some(_) => ProfileWork::Started,
            None => ProfileWork::Working,
        };
        let report = self.advance(
            front_end::Cut {
                end: frame,
                in_flight: pressed,
                intro: intro_timing(timing.as_deref()),
            },
            observed,
            checkpoint,
        )?;
        self.compare_music(&report, observed, window)?;
        self.compare_intro_publication(&report, observed)?;
        let front_end_work = ModelWork::FrontEnd {
            turns_finished: work,
            sound_requests: report.sounds.len(),
        };
        if matches!(self.state()?, front_end::State::Screens(_)) {
            compare_battery(self.cartridge()?, &self.admitted.format, record, cut)?;
        }
        if profile == ProfileWork::Working {
            self.compare_working_profile(record, cut)?;
        }
        if upload == DriverUpload::Ended {
            self.ended = Some(cut);
        }
        match (&before, self.state()?.clone()) {
            (front_end::State::PowerOn(_), front_end::State::PowerOn(after)) => {
                self.compare_power_on(after, observed)
            }
            (_, front_end::State::Screens(after)) => {
                self.admit_queues(observed)?;
                screens::opening_sounds(&self.effects, &report.sounds, &mut self.sounds)?;
                self.compare_screens(&after, observed)
            }
            (front_end::State::Screens(_), front_end::State::PowerOn(_)) => {
                Err(data_failure(Some(cut), "played front end back at power-on"))
            }
        }?;
        Ok(TurnResult {
            owner: report.music.active,
            journey: report.ceres_flight,
            work: front_end_work,
        })
    }

    fn advance(
        &mut self,
        input: front_end::Cut<'_>,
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
        let profile = profile_bytes(&run.profile).map_err(unencodable(Some(cut)))?;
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
        let ObservedCut {
            record,
            cut,
            ending,
            ..
        } = observed;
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
            .map_err(crate::replay::sprite_refusal(Some(cut)))?;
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
        let ObservedCut { record, cut, .. } = observed;
        match (observed.ending, &self.queues) {
            (CutEnd::Finished, Some(queues)) => {
                let mut played = std::mem::take(&mut self.sounds);
                played.sort_unstable();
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
        let ObservedCut { record, cut, .. } = observed;
        self.controller = self.controller.read(record);
        self.compare_pad(record, cut)?;
        let sound_queues = sound_queues(after, record)?;
        let asked = self.asked(observed, sound_queues)?;
        let frame = self
            .production
            .world()
            .frame_clock
            .ok_or(Outcome::CheckpointFailure { cut })?;
        let mut pairs = screens::compared(record, after, frame, asked)
            .map_err(|outcome| super::at(cut, outcome))?;
        if let front_end::Screen::Intro(intro) = &after.screen {
            let scene = self.compare_intro(
                IntroFrame {
                    intro,
                    counts: frame,
                },
                observed,
            )?;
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
        intro_frame: IntroFrame<'_>,
        observed: ObservedCut<'_>,
    ) -> Result<screens::Pairs, Outcome> {
        use game::production::played::intro_rooms;
        use scenes::intro::state::FightVisibility;

        let ObservedCut { record, cut, .. } = observed;
        let mut pairs = screens::Pairs::default();
        self.compare_intro_random(observed, intro_frame.counts, &mut pairs)?;
        let picture = super::intro::delivery::selected_picture(&record.wram)?;
        let scene_observations = self
            .scenes
            .compared(record, &intro_frame.intro.scene)
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(scene_observations.expected);
        pairs.actual.extend(scene_observations.actual);
        if matches!(cut, 2_388..=2_394 | 2_425..=2_427) {
            super::intro::suit_tint(record, &intro_frame.intro.scene.colours)
                .map_err(|outcome| super::at(cut, outcome))?;
        }
        if matches!(record.video_frame, 2331 | 2335) && observed.is_finished() {
            let flashback =
                super::intro::flashback_composite_row(record, &intro_frame.intro.scene.colours)?;
            pairs.expected.push(flashback.expected);
            pairs.actual.push(flashback.actual);
        }
        let actors = &intro_frame.intro.actors;
        let fight = if is_fight_pending(actors.rooms.as_ref()) {
            FightVisibility::InFront
        } else {
            intro_frame.intro.scene.intro.fight
        };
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
            .ok_or_else(|| data_failure(Some(cut), "power-on intro room content"))?;
        let visibility = crate::replay::intro_rooms::fight_visibility(&record.wram)?;
        let population = crate::replay::intro_rooms::populated(
            room,
            &content.room.rooms,
            &record.wram,
            match (visibility, picture) {
                (FightVisibility::Hidden, _) => None,
                (FightVisibility::InFront, Some(scenes::intro::ScenePicture::Discovery)) => {
                    Some(intro_rooms::Start::Discovery)
                }
                (FightVisibility::InFront, _) => Some(intro_rooms::Start::Fight),
            },
        )?;
        pairs.expected.extend(population.expected);
        pairs.actual.extend(population.actual);
        let encounter = actors
            .battle
            .as_ref()
            .filter(|_| fight == FightVisibility::InFront)
            .map(|battle| &battle.encounter);
        let active_fight = match picture {
            Some(scenes::intro::ScenePicture::Discovery) => FightVisibility::Hidden,
            _ => visibility,
        };
        let station = crate::replay::flashback::played_state(record, active_fight, encounter)?;
        pairs.expected.extend(station.expected);
        pairs.actual.extend(station.actual);
        let opening = crate::replay::intro_rooms::opening_fields(actors, &record.wram)?;
        pairs.expected.extend(opening.expected);
        pairs.actual.extend(opening.actual);
        let discovery = self
            .discovery_observations
            .compared(
                observed.previous,
                record,
                intro_frame
                    .intro
                    .actors
                    .discovery
                    .as_ref()
                    .map(front_end::DiscoveryRoom::encounter),
            )
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(discovery.expected);
        pairs.actual.extend(discovery.actual);
        self.compare_weapons(intro_frame, observed, &mut pairs)?;
        Ok(pairs)
    }

    fn compare_weapons(
        &self,
        IntroFrame { intro, .. }: IntroFrame<'_>,
        observed: ObservedCut<'_>,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        let ObservedCut {
            record,
            cut,
            ending,
            ..
        } = observed;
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
        if intro.actors.discovery.is_none()
            && let Some(room) = &intro.actors.rooms
        {
            let missiles = self.missile_observations.made(record, &room.actor.shots)?;
            pairs.expected.extend(missiles.expected);
            pairs.actual.extend(missiles.actual);
        }
        Ok(())
    }
}

fn is_fight_pending(
    rooms: Option<&game::production::played::intro_rooms::State<Box<projectiles::State>>>,
) -> bool {
    matches!(rooms, Some(room)
        if room.is_pending() && room.active() == Some(game::production::played::intro_rooms::Start::Fight))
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
    kind: game::production::played::intro_rooms::Start,
    fight: scenes::intro::state::FightVisibility,
    discovery: Option<&front_end::DiscoveryRoom>,
) -> bool {
    use game::production::played::intro_rooms::Start;
    (kind == Start::Fight && fight == scenes::intro::state::FightVisibility::InFront)
        || (kind == Start::Discovery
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
            finished_frames: word(&record.wram, source::NMI_FRAME_COUNTER_WORD)?,
            hold: Some(word(&record.wram, HOLD_LEFT)?),
        })
    }

    fn played(state: PowerOnState) -> Self {
        let scenes::boot::FinishedFrames(finished_frames) = state.frames;
        Self {
            screen: display(state.screen),
            finished_frames,
            hold: RULES
                .power_on
                .logo_hold_left(state.position)
                .map(|scenes::boot::LogoHoldFrames(frames)| frames),
        }
    }
}

#[cfg(test)]
mod tests;
