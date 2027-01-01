use super::ReplaySpan;
use crate::replay::played::rows::Playback;
use crate::replay::played::{ReplayStop, Stop, halted};
use flow::modes::OpeningMusicState;

use super::{
    Report, arrival, frame,
    lag_schedule::ModelWork,
    rows::{Rows, SeededCuts},
    word,
};
use crate::replay::compare::{CompareFault, Observation, ObservationLanes, compare};
use crate::replay::music_request;
use crate::replay::{data_failure, result::Outcome};
use crate::source::{self, WramWord};
use core::num::Wrapping;
use enum_map::EnumMap;
use game::production::Production;
use game::production::flight_admission::{self, AdvanceFault};
use game::production::played::flight;
use game::state::video::{Registers, Video};
use oracle_record::FrameRecord;
use render::light::ScreenLight;
use render::plane::PlaneAngle;
use scenes::flight::state::{Drifter, FlightStage, Scene, State, TypedLetter, VortexLook};
use scenes::flight::state::{RushSpeed, StarRush};
use scenes::flight::{Appearance, FlightReport};
use std::ops::ControlFlow;
use std::path::Path;
use types::Fixed;
use types::bounded::{Carry, Sum, add_words};
use types::program::{At, StepIndex};

use super::cinematic;

pub(super) const MASKED: &[&str] = &[
    "flight colours during setup and the colour cycle after the turn (T1, R4)",
    "the rotating background art and picture change at the turn (E4)",
    "flight label styling and the background cleared at the station (E2)",
    "layer blending at the turn (E4)",
    "the random number at lag cuts during flight, where the draw depends on timing (T1)",
];
pub(super) const SEED_MASKED: &[&str] =
    &["the save to cartridge memory as the new game begins (P2)"];

const SEED_HELD: &[&str] = &[
    super::start::ROOM_GOAL,
    "the frame counts, random number and music queue at the flight's start",
    "health, item controls, room quake and shot charge from the flight's seed",
];

pub(super) const BORROWED: &[&str] = &[
    super::FINISHED,
    super::BEGAN,
    super::POLLS,
    "opportunities for the flight music to finish loading",
];

const FLIGHT: u16 = 0x1e;
const FIRST_FRAME: u16 = 0xbca0;
const LABEL_FUNCTION: u16 = 0xa38f;

struct ScrollWords {
    whole: WramWord,
    fraction: WramWord,
}

const ANGLE: WramWord = WramWord {
    name: "MODE7_ANGLE",
    offset: 0x198d,
};
const ZOOM: WramWord = WramWord {
    name: "MODE7_ZOOM",
    offset: 0x198f,
};
const SCROLL_X: ScrollWords = ScrollWords {
    whole: WramWord {
        name: "BG1_X",
        offset: 0x1993,
    },
    fraction: WramWord {
        name: "BG1_X_FRACTION",
        offset: 0x1991,
    },
};
const SCROLL_Y: ScrollWords = ScrollWords {
    whole: WramWord {
        name: "BG1_Y",
        offset: 0x1997,
    },
    fraction: WramWord {
        name: "BG1_Y_FRACTION",
        offset: 0x1995,
    },
};
const FLASH_RED: usize = 0x0074;
const FLASH_GREEN: usize = 0x0075;
const FLASH_BLUE: usize = 0x0076;
const CHANNEL: u8 = 0x1f;
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0f;
const FADE_COUNT: WramWord = WramWord {
    name: "SCREEN_FADE_COUNTER",
    offset: 0x0725,
};
const LABEL_LIST: WramWord = WramWord {
    name: "CINEMATIC_BG_LIST",
    offset: 0x19d3,
};
const LABEL_TIMER: WramWord = WramWord {
    name: "CINEMATIC_BG_TIMER",
    offset: 0x19e3,
};

const SLOTS: usize = 16;
const SPRITE_LIST: usize = 0x1b1d;
const SPRITE_X: usize = 0x1a7d;
const SPRITE_X_FRACTION: usize = 0x1add;
const SPRITE_Y: usize = 0x1a9d;
const SPRITE_Y_FRACTION: usize = 0x1afd;
const SPRITE_SPEED: usize = 0x1b7d;
const STARS_SLOT: usize = 15;
struct DrifterSlot {
    kind: Drifter,
    slot: usize,
}

const DRIFTING_SLOTS: &[DrifterSlot; 4] = &[
    DrifterSlot {
        kind: Drifter::LargeAsteroids,
        slot: 15,
    },
    DrifterSlot {
        kind: Drifter::Station,
        slot: 14,
    },
    DrifterSlot {
        kind: Drifter::SmallAsteroids,
        slot: 13,
    },
    DrifterSlot {
        kind: Drifter::DistantStars,
        slot: 11,
    },
];

const fn drifter_name(kind: Drifter) -> &'static str {
    match kind {
        Drifter::Station => "Station",
        Drifter::SmallAsteroids => "SmallAsteroids",
        Drifter::LargeAsteroids => "LargeAsteroids",
        Drifter::DistantStars => "DistantStars",
    }
}

const VORTEX_SLOT: usize = 12;
const SPRITE_MAP: usize = 0x1a5d;
const ROW_TEST_SHIFT: u16 = 0x80;
const ROW_TEST_LIMIT: u16 = 0x1ff;

const LABEL_LAYER: core::ops::Range<usize> = 0x5c00..0x6000;
const LAYER_WIDTH: usize = 32;
const LAYER_ROWS: usize = LABEL_LAYER.end.strict_sub(LABEL_LAYER.start) / LAYER_WIDTH;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum Stage {
    Starting,
    WaitingForMusic,
    RushingIn,
    FlyingAway,
    Label,
    FadingOut,
    Done,
}

impl Stage {
    const fn of(stage: FlightStage) -> Self {
        match stage {
            FlightStage::Starting => Self::Starting,
            FlightStage::WaitingForMusic => Self::WaitingForMusic,
            FlightStage::RushingIn => Self::RushingIn,
            FlightStage::FlyingAway => Self::FlyingAway,
            FlightStage::Label(_) => Self::Label,
            FlightStage::FadingOut => Self::FadingOut,
            FlightStage::Done => Self::Done,
        }
    }

    const fn is_turned(self) -> bool {
        matches!(
            self,
            Self::FlyingAway | Self::Label | Self::FadingOut | Self::Done
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    Begins,
    Elsewhere,
}

pub(crate) fn start(wram: &[u8]) -> Result<Start, Outcome> {
    if word(wram, source::GAME_STATE)? == FLIGHT
        && word(wram, source::CINEMATIC_ACTIVE)? == FIRST_FRAME
    {
        Ok(Start::Begins)
    } else {
        Ok(Start::Elsewhere)
    }
}

pub(super) fn play(
    rows: &mut Rows,
    rom: &Path,
    seed: &FrameRecord,
    span: &ReplaySpan,
) -> Result<Report, Outcome> {
    let next = seeded(seed)?;
    let ReplayStop { held, stop } = through(next, rows, rom, span.seeded(seed.clone()))?;
    Ok(rows.report(span.report_seed(SEED_HELD), held, stop))
}

pub(crate) fn restored<
    T: serde::Serialize + PartialEq,
    Saved: serde::de::DeserializeOwned + serde::Serialize,
>(
    original: &T,
    cut: u64,
    owner: &str,
    restore: impl FnOnce(Saved) -> Result<T, Outcome>,
) -> Result<T, Outcome> {
    let bytes =
        canonical::try_to_bytes(original).map_err(|_| Outcome::CheckpointFailure { cut })?;
    let saved = canonical::from_bytes(&bytes).map_err(|_| data_failure(Some(cut), owner))?;
    let restored = restore(saved)?;
    if original == &restored {
        Ok(())
    } else {
        Err(data_failure(Some(cut), owner))
    }?;
    Ok(restored)
}

pub(crate) struct Continuation {
    pub(crate) owners: flight_admission::Continuation<OpeningMusicState>,
    pub(crate) frame: game::production::played::frame::State,
    pub(crate) controller: super::Controller,
    pub(crate) input: super::start::ArrivalInputs,
}

pub(super) fn initial_effects() -> render::colour_effects::ColourEffectsState {
    render::colour_effects::ColourEffectsState::all_free(
        flight_admission::Rules::REFERENCE.effects.places,
    )
}

pub(super) fn seeded(seed: &FrameRecord) -> Result<Continuation, Outcome> {
    let frame = frame::seed(&seed.wram)?;
    let journey = if super::is_finished(seed) {
        flight::Journey::start()
    } else {
        flight::Journey::resume_setup()
    };
    let controller = super::Controller::seeded(&seed.wram)?;
    Ok(Continuation {
        owners: flight_admission::Continuation {
            journey,
            effects: initial_effects(),
            opening: music_request::seed(seed, flow::modes::Mode::FlightToCeres)?,
            arrival: super::start::arrival(&seed.wram)?,
            palette: render::Palette::BLACK,
            sprites: None,
            goal: flight_admission::RoomGoal::Seeded(Box::new(super::colours::goal(&seed.wram)?)),
        },
        frame,
        controller,
        input: super::start::ArrivalInputs::seed(&seed.wram)?,
    })
}

struct AdmittedFlight {
    run: Run,
    controller: super::Controller,
}

struct FlightWork {
    work: ModelWork,
    save_work: save_files::FrameOfWork,
}

fn admit(
    continuation: Continuation,
    content: &data::assets::Content,
    cut: u64,
) -> Result<AdmittedFlight, Outcome> {
    let Continuation {
        owners,
        frame,
        controller,
        input,
    } = continuation;
    let assets =
        flight_admission::CheckpointContent::from_cartridge(content, music_request::bank()?);
    let production = Production::seed_flight(owners, frame, assets)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    Ok(AdmittedFlight {
        run: Run::new(production, Arrival::Seed(input)),
        controller,
    })
}

pub(super) fn through(
    continuation: Continuation,
    rows: &mut Rows,
    rom: &Path,
    SeededCuts {
        seed: previous,
        cuts,
    }: SeededCuts,
) -> Result<ReplayStop, Outcome> {
    let content = super::ordinary::Content::load(rom)?;
    let AdmittedFlight { run, controller } = admit(
        continuation,
        &content.assets,
        cuts.start().saturating_sub(1),
    )?;
    fly(
        run,
        rows,
        &content,
        Playback::new(previous, controller, cuts),
    )
}

pub(super) fn fly(
    mut run: Run,
    rows: &mut Rows,
    content: &super::ordinary::Content,
    Playback {
        previous,
        controller,
        cuts,
    }: Playback,
) -> Result<ReplayStop, Outcome> {
    let entry_cut = cuts.start().saturating_sub(1);
    run.restore(entry_cut)?;
    let timing = rows.witnesses()?.front_end()?.clone();
    let music = run.owners()?.opening.music();
    music_request::compare(&previous, entry_cut, music, &music.reply())?;
    let &end = cuts.end();
    let seeded = Flying {
        run,
        previous,
        controller,
        held: 0,
        timing,
        end,
        #[cfg(test)]
        entry_cut,
        #[cfg(test)]
        pending_arrival: None,
    };
    match cuts
        .into_iter()
        .try_fold(seeded, |state, cut| state.cut(rows, content, cut))
    {
        ControlFlow::Continue(flown) => Ok(flown.ended()),
        ControlFlow::Break(stopped) => stopped,
    }
}

struct Flying {
    run: Run,
    previous: FrameRecord,
    controller: super::Controller,
    held: u64,
    timing: super::witnesses::FrontEnd,
    end: u64,
    #[cfg(test)]
    entry_cut: u64,
    #[cfg(test)]
    pending_arrival: Option<u64>,
}

impl Flying {
    fn cut(
        mut self,
        rows: &mut Rows,
        content: &super::ordinary::Content,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, Self> {
        let current = self.stepped(rows, cut)?;
        let controller = self.controller.read(&current);
        if matches!(
            halted(self.run.owners())?.journey.stage,
            flight::Stage::Arrival(_)
        ) {
            #[cfg(test)]
            report_restores(self.entry_cut, cut, self.pending_arrival);
            let held = self.held;
            let turn = ArrivalTurn {
                flight: self.run,
                current,
                controller,
            };
            ControlFlow::Break(new_game(turn, rows, content, cut..=self.end).map(
                |ReplayStop { held: more, stop }| ReplayStop {
                    held: held.saturating_add(more),
                    stop,
                },
            ))
        } else {
            ControlFlow::Continue(Self {
                held: self.held.saturating_add(1),
                previous: current,
                controller,
                ..self
            })
        }
    }

    fn stepped(
        &mut self,
        rows: &mut Rows,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, FrameRecord> {
        let current = halted(rows.joined(cut, &self.previous))?;
        let FlightWork { work, save_work } = self.worked(rows, &current, cut)?;
        rows.lag_work(cut, &current, work);
        #[cfg(test)]
        if save_work == save_files::FrameOfWork::Flight(save_files::FlightFrame::HandsOn) {
            rows.clock_cuts.push(cut);
        }
        if matches!(self.run.arrival, Arrival::Seed(_))
            && save_work == save_files::FrameOfWork::Flight(save_files::FlightFrame::HandsOn)
        {
            rows.admit(&[], SEED_MASKED);
        }
        halted(rows.checked_checkpoint(cut.saturating_sub(1)))?;
        #[cfg(test)]
        rows.sample(cut, &self.run.production, self.run.outgoing.as_ref());
        if !rows.is_proving_checkpoints()
            || matches!(
                halted(self.run.owners())?.journey.stage,
                flight::Stage::Arrival(_)
            )
        {
            halted(self.run.restore(cut))?;
        }
        #[cfg(test)]
        if halted(self.run.owners())?
            .journey
            .pending_arrival()
            .is_some()
        {
            self.pending_arrival = Some(cut);
        }
        ControlFlow::Continue(current)
    }

    fn worked(
        &mut self,
        rows: &mut Rows,
        current: &FrameRecord,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, FlightWork> {
        let observed = crate::replay::departure::ReceivingCut {
            previous: &self.previous,
            current,
            cut,
        };
        let super::rows::RowLocation {
            row,
            local_cut: local,
        } = halted(rows.place(cut))?;
        rows.admit(BORROWED, MASKED);
        let input = flight_admission::Cut {
            work: if super::is_finished(&self.previous) {
                session::modes::WorkStart::Began
            } else {
                session::modes::WorkStart::Continues
            },
            end: super::screens::frame_end(current, self.controller),
            load: self.timing.load(&row, local),
        };
        match self.run.step(input, observed, rows.checkpoint_before(cut)) {
            Ok(result) => ControlFlow::Continue(result),
            Err(outcome) => {
                ControlFlow::Break(Ok(ReplayStop::refused(self.held, super::at(cut, outcome))))
            }
        }
    }

    fn ended(self) -> ReplayStop {
        #[cfg(test)]
        report_restores(self.entry_cut, self.end, self.pending_arrival);
        ReplayStop {
            held: self.held,
            stop: Stop::End,
        }
    }
}

#[cfg(test)]
fn report_restores(entry: u64, cut: u64, pending: Option<u64>) {
    super::tests::diagnostic(&format!(
        "FLIGHT CHECKPOINTS {} through cut {cut}, pending arrival {pending:?}",
        cut.saturating_sub(entry).saturating_add(1),
    ));
}

struct ArrivalTurn {
    flight: Run,
    current: FrameRecord,
    controller: super::Controller,
}

fn new_game(
    ArrivalTurn {
        flight,
        current,
        controller,
    }: ArrivalTurn,
    rows: &mut Rows,
    content: &super::ordinary::Content,
    cuts: core::ops::RangeInclusive<u64>,
) -> Result<ReplayStop, Outcome> {
    let (cut, end) = cuts.into_inner();
    let witnesses = rows.witnesses()?;
    let incoming = match flight.arrival {
        Arrival::Running(witness) => super::Start::Live(flight.production, witness),
        Arrival::Seed(input) => super::Start::Preparing(super::start::Arrival::Flight {
            production: flight.production,
            input,
        }),
    };
    let play = super::Run::load(incoming, content, &witnesses)?;
    let arrival = play.view()?.state.arrival;
    let built = arrival::expected(&current.wram, arrival::CountObservation::Omitted)
        .and_then(|expected| flight_compared(&expected, &arrival::actual(arrival), cut));
    match built {
        Ok(()) => played_on(play, rows, Playback::new(current, controller, cut..=end)),
        Err(outcome) => Ok(ReplayStop::refused(0, super::at(cut, outcome))),
    }
}

fn played_on(
    play: super::Run,
    rows: &mut Rows,
    Playback {
        previous: current,
        controller,
        cuts,
    }: Playback,
) -> Result<ReplayStop, Outcome> {
    let (cut, end) = cuts.into_inner();
    if cut == end {
        Ok(ReplayStop {
            held: 1,
            stop: Stop::End,
        })
    } else {
        let mut arrived = super::Run {
            production: play.decode_room(cut)?,
            ..play
        };
        let ReplayStop { held: more, stop } = arrived.through(
            rows,
            Playback::new(current, controller, cut.saturating_add(1)..=end),
        )?;
        Ok(ReplayStop {
            held: more.saturating_add(1),
            stop,
        })
    }
}

pub(super) fn advance_failure(fault: AdvanceFault, cut: u64) -> Outcome {
    match fault {
        AdvanceFault::Checkpoint => Outcome::CheckpointFailure { cut },
        AdvanceFault::Journey(journey) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played frame {}", crate::replay::failure_text(&journey)),
        },
        AdvanceFault::Sprites(sprites) => crate::replay::sprite_refusal(Some(cut), sprites),
        AdvanceFault::Picture(picture) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!(
                "played Flight picture {}",
                crate::replay::failure_text(&picture)
            ),
        },
        AdvanceFault::ColourEffect(effect) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!(
                "played Flight colour effect {}",
                crate::replay::failure_text(&effect)
            ),
        },
        AdvanceFault::Cartridge(cartridge) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!(
                "played cartridge {}",
                crate::replay::failure_text(&cartridge)
            ),
        },
    }
}

fn flight_compared(
    expected: &[Observation],
    actual: &[Observation],
    cut: u64,
) -> Result<(), Outcome> {
    compare(expected, actual).map_err(|fault| match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::EmptyExpected
        | CompareFault::DuplicateField(_)
        | CompareFault::MissingActual(_) => data_failure(Some(cut), "played flight comparison"),
    })
}

#[derive(Clone)]
enum Arrival {
    Running(Box<super::power_on::CartridgeWitness>),
    Seed(super::start::ArrivalInputs),
}

pub(crate) struct Run {
    pub(super) production: Production,
    arrival: Arrival,
    outgoing: Option<Production>,
    report: Option<FlightReport>,
    label_steps: u64,
}

impl Run {
    const fn new(production: Production, arrival: Arrival) -> Self {
        Self {
            production,
            arrival,
            outgoing: None,
            report: None,
            label_steps: 0,
        }
    }

    pub(super) fn running(
        production: Production,
        witness: super::power_on::CartridgeWitness,
    ) -> Self {
        Self::new(production, Arrival::Running(Box::new(witness)))
    }

    fn content(&self) -> Result<&flight_admission::CheckpointContent, Outcome> {
        let Some(game::production::SceneContent::CeresFlight(content)) =
            &self.published().content().scene
        else {
            return Err(data_failure(None, "expected flight content"));
        };
        Ok(content)
    }

    const fn published(&self) -> &Production {
        match &self.outgoing {
            Some(outgoing) => outgoing,
            None => &self.production,
        }
    }

    pub(super) fn owners(
        &self,
    ) -> Result<&flight_admission::Continuation<OpeningMusicState>, Outcome> {
        self.published()
            .flight()
            .ok_or_else(|| data_failure(None, "expected an admitted flight"))
    }

    fn clock(&self) -> Result<game::production::played::frame::State, Outcome> {
        self.published()
            .frame_clock()
            .ok_or_else(|| data_failure(None, "expected a flight clock"))
    }

    fn video(&self) -> Result<&Video, Outcome> {
        self.published()
            .video()
            .ok_or_else(|| data_failure(None, "expected flight video"))
    }

    fn restore(&mut self, cut: u64) -> Result<(), Outcome> {
        self.production = super::restored_production(&self.production, cut)?;
        Ok(())
    }

    fn step(
        &mut self,
        input: flight_admission::Cut,
        observed: crate::replay::departure::ReceivingCut<'_>,
        checkpoint: Option<u64>,
    ) -> Result<FlightWork, Outcome> {
        let crate::replay::departure::ReceivingCut {
            previous,
            current,
            cut,
        } = observed;
        let at = |outcome| super::at(cut, outcome);
        let prior_stage = self.owners()?.journey.stage;
        let output = super::advance_checked(
            &mut self.production,
            game::production::SceneFrame::CeresFlight(input),
            cut,
            checkpoint,
        )?;
        self.outgoing = output.outgoing;
        let Some(game::production::SceneOutputs::CeresFlight(report)) = output.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        let copied = *report;
        let music = self.owners()?.opening.music();
        music_request::compare(current, cut, music, &copied.music.reply)?;
        let previous_function = word(&previous.wram, source::CINEMATIC_ACTIVE).map_err(at)?;
        let sampled = sampled_music(previous_function, current).map_err(at)?;
        let window = music_window(self.owners()?.journey.stage, sampled.as_ref());
        music_request::compare_opening(observed, window, &copied.music).map_err(at)?;
        let scene_report = copied.scene;
        compare_sample(cut, scene_report.as_ref(), sampled.as_ref())?;
        let work = work_counts(scene_report.as_ref());
        self.compare_fields(observed, previous_function, scene_report)?;
        let save_work = self.check_handoff(prior_stage, observed)?;
        Ok(FlightWork { work, save_work })
    }

    fn compare_fields(
        &mut self,
        observed: crate::replay::departure::ReceivingCut<'_>,
        previous_function: u16,
        scene_report: Option<FlightReport>,
    ) -> Result<(), Outcome> {
        let crate::replay::departure::ReceivingCut { current, cut, .. } = observed;
        let at = |outcome| super::at(cut, outcome);
        let journey = self.owners()?.journey.stage;
        let recorded = recorded(current, cut, previous_function, journey)?;
        let recorded_stage = recorded.stage();
        let native = crate::ppu::registers(&current.ppu);
        let mut lanes = match journey {
            flight::Stage::Flight(state) => self
                .compared(
                    &state,
                    scene_report,
                    &NativeFlight {
                        previous: observed.previous,
                        current,
                        stage: recorded_stage,
                    },
                )
                .map_err(at)?,
            flight::Stage::Arrival(_) => ObservationLanes {
                expected: Vec::new(),
                actual: Vec::new(),
            },
        };
        let video = self.video()?;
        match (journey, recorded_stage) {
            (flight::Stage::Flight(_), Some(Stage::Starting)) => {
                push_light_lanes(&mut lanes, &native, &video.committed).map_err(at)?;
            }
            _ => cinematic::observe(&mut lanes, current, &native, video).map_err(at)?,
        }
        self.push_frame_lanes(&mut lanes, current, recorded)
            .map_err(at)?;
        flight_compared(&lanes.expected, &lanes.actual, cut)
    }

    fn push_frame_lanes(
        &self,
        lanes: &mut ObservationLanes<Vec<Observation>>,
        current: &FrameRecord,
        recorded: Recorded,
    ) -> Result<(), Outcome> {
        lanes.expected.extend(frame::expected(&current.wram)?);
        lanes.actual.extend(frame::actual(self.clock()?));
        if recorded == Recorded::Elsewhere || super::is_finished(current) {
            lanes
                .expected
                .push(frame::random_observation(frame::random(&current.wram)?));
            lanes
                .actual
                .push(frame::random_observation(self.clock()?.random));
        }
        Ok(())
    }

    fn check_handoff(
        &self,
        prior_stage: flight::Stage,
        observed: crate::replay::departure::ReceivingCut<'_>,
    ) -> Result<save_files::FrameOfWork, Outcome> {
        let crate::replay::departure::ReceivingCut { current, cut, .. } = observed;
        super::health::compare(&current.wram, &self.owners()?.arrival.health, cut)?;
        let work = flight_admission::save_work(prior_stage, self.owners()?.journey.stage);
        if work == save_files::FrameOfWork::Flight(save_files::FlightFrame::HandsOn) {
            use super::play_time::{observation, read};
            crate::replay::compared(
                cut,
                &[observation(read(&current.wram)?)],
                &[observation(self.owners()?.arrival.play_time)],
            )?;
        }
        self.compare_cartridge(observed)?;
        Ok(work)
    }

    fn compare_cartridge(
        &self,
        observed: crate::replay::departure::ReceivingCut<'_>,
    ) -> Result<(), Outcome> {
        let crate::replay::departure::ReceivingCut { current, cut, .. } = observed;
        let Some(cartridge) = self.published().cartridge() else {
            return Ok(());
        };
        let Arrival::Running(witness) = &self.arrival else {
            return Ok(());
        };
        let format = self.content()?.format();
        witness.compare_selection(cartridge, cut)?;
        super::power_on::compare_battery(cartridge, format, current, cut)
    }

    fn compared(
        &mut self,
        state: &State,
        report: Option<FlightReport>,
        native: &NativeFlight<'_>,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        let &NativeFlight {
            previous, current, ..
        } = native;
        let ReportedWork { typed, music } = reported_work(report.as_ref())?;
        if report.is_some() {
            self.report = report;
        }
        self.label_steps = label_steps(self.label_steps, previous, current)?;
        let recorded = native.fields(self.label_steps)?;
        let ObservationLanes {
            mut expected,
            mut actual,
        } = match &self.report {
            Some(scene_report) => ObservationLanes {
                expected: recorded.observations()?,
                actual: played(state, scene_report, typed, self.content()?.scene())?
                    .observations()?,
            },
            None => ObservationLanes {
                expected: recorded.brightness()?,
                actual: Fields::brightness_of(state).brightness()?,
            },
        };
        let queued = queued_sounds(previous, current, music)?;
        expected.extend(queued.expected);
        actual.extend(queued.actual);
        Ok(ObservationLanes { expected, actual })
    }
}

fn queued_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
    music: Vec<music_request::QueueEntry>,
) -> Result<ObservationLanes<[Observation; 2]>, Outcome> {
    let effects = super::screens::Queues::read(previous)?
        .added(current, super::screens::SoundQueues::Common)?;
    let recorded_effects = Observation::encoded("flight.sound-effects", &effects)?;
    let no_effects: Vec<super::screens::QueuedSound> = Vec::new();
    let played_effects = Observation::encoded("flight.sound-effects", &no_effects)?;
    Ok(ObservationLanes {
        expected: [
            recorded_effects,
            music_observation(music_request::QueueEntry::appended(
                &previous.wram,
                &current.wram,
            )?),
        ],
        actual: [played_effects, music_observation(music)],
    })
}

const fn work_counts(report: Option<&FlightReport>) -> ModelWork {
    match report {
        Some(present) => ModelWork::FlightToCeres {
            sprites_drawn: present.sprite_frame.writes.len(),
            music_requests: present.music.len(),
        },
        None => ModelWork::FlightToCeres {
            sprites_drawn: 0,
            music_requests: 0,
        },
    }
}

struct ReportedWork {
    typed: Option<TypedLetter>,
    music: Vec<music_request::QueueEntry>,
}

fn reported_work(report: Option<&FlightReport>) -> Result<ReportedWork, Outcome> {
    match report {
        Some(work) => Ok(ReportedWork {
            typed: work.typed,
            music: played_music(&work.music)?,
        }),
        None => Ok(ReportedWork {
            typed: None,
            music: Vec::new(),
        }),
    }
}

fn played_music(
    requests: &[sound::MusicRequest],
) -> Result<Vec<music_request::QueueEntry>, Outcome> {
    requests
        .iter()
        .map(music_request::QueueEntry::requested)
        .collect()
}

fn music_observation(requests: Vec<music_request::QueueEntry>) -> Observation {
    Observation {
        field: "flight.music".to_owned(),
        bytes: requests
            .into_iter()
            .flat_map(music_request::QueueEntry::into_le_bytes)
            .collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sprite {
    x: i64,
    y: i64,
    speed: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Vortex {
    sprite: Sprite,
    look: Option<VortexLook>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum Display {
    Lit,
    Blanked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum FlightEnd {
    Continues,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum LabelStep {
    Before,
    Showing(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Label {
    step: LabelStep,
    hold: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LetterObservation {
    row: u32,
    column: u32,
    letter: char,
}

impl LetterObservation {
    fn bytes(&self) -> Vec<u8> {
        [self.row, self.column, u32::from(self.letter)]
            .map(u32::to_le_bytes)
            .concat()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Fields {
    stage: Option<Stage>,
    angle: i64,
    zoom: i64,
    scroll_x: i64,
    scroll_y: i64,
    flash: [i64; 3],
    level: i64,
    display: Display,
    fade_count: i64,
    label: Option<Label>,
    stars: Option<Sprite>,
    drifting: EnumMap<Drifter, Option<Sprite>>,
    vortex: Option<Vortex>,
    others: i64,
    typed: Vec<LetterObservation>,
    views: Vec<SpriteView>,
    end: FlightEnd,
}

impl Fields {
    fn brightness_of(state: &State) -> Self {
        Self {
            level: i64::from(state.brightness.level().get()),
            display: match state.brightness {
                ScreenLight::Blank(_) => Display::Blanked,
                ScreenLight::Lit(_) => Display::Lit,
            },
            stage: None,
            angle: 0,
            zoom: 0,
            scroll_x: 0,
            scroll_y: 0,
            flash: [0; 3],
            fade_count: 0,
            label: None,
            stars: None,
            drifting: EnumMap::default(),
            vortex: None,
            others: 0,
            typed: Vec::new(),
            views: Vec::new(),
            end: FlightEnd::Continues,
        }
    }

    fn brightness(&self) -> Result<Vec<Observation>, Outcome> {
        Ok(Vec::from([
            Observation::quantity("flight.brightness.level", self.level),
            Observation::encoded("flight.brightness.blanked", &self.display)?,
        ]))
    }

    fn observations(&self) -> Result<Vec<Observation>, Outcome> {
        let scene = self.scene_observations()?;
        let sprites = self.sprite_fields()?;
        let typed = Observation {
            field: "flight.typed".to_owned(),
            bytes: self
                .typed
                .iter()
                .flat_map(LetterObservation::bytes)
                .collect(),
        };
        Ok(scene
            .into_iter()
            .chain(sprites)
            .chain([
                Observation::quantity("flight.sprite.others", self.others),
                Observation::encoded("flight.sprite.views", &self.views)?,
                Observation::encoded("flight.done", &self.end)?,
                typed,
            ])
            .collect())
    }

    fn scene_observations(&self) -> Result<Vec<Observation>, Outcome> {
        let pose = [
            Observation::encoded("flight.stage", &self.stage)?,
            Observation::quantity("flight.angle", self.angle),
            Observation::quantity("flight.zoom", self.zoom),
            Observation::quantity("flight.position.x", self.scroll_x),
            Observation::quantity("flight.position.y", self.scroll_y),
        ];
        let flash = ["r", "g", "b"]
            .into_iter()
            .zip(self.flash)
            .map(|(name, value)| Observation::quantity(&format!("flight.flash.{name}"), value));
        let brightness = self.brightness()?;
        let fade = Observation::quantity("flight.fade-count", self.fade_count);
        let label = [
            Observation::encoded("flight.label.step", &self.label.map(|label| label.step))?,
            Observation::encoded("flight.label.hold", &self.label.map(|label| label.hold))?,
        ];
        Ok(pose
            .into_iter()
            .chain(flash)
            .chain(brightness)
            .chain([fade])
            .chain(label)
            .collect())
    }

    fn sprite_fields(&self) -> Result<Vec<Observation>, Outcome> {
        let stars = sprite_observations("RushingStars", self.stars)?;
        let drifting = self
            .drifting
            .iter()
            .map(|(kind, &sprite)| sprite_observations(drifter_name(kind), sprite))
            .collect::<Result<Vec<Vec<Observation>>, Outcome>>()?;
        let vortex = sprite_observations("Vortex", self.vortex.map(|vortex| vortex.sprite))?;
        let look = self
            .vortex
            .map(|Vortex { look, .. }| Observation::encoded("flight.sprite.Vortex.look", &look))
            .transpose()?;
        Ok(stars
            .into_iter()
            .chain(drifting.concat())
            .chain(vortex)
            .chain(look)
            .collect())
    }
}

#[derive(serde::Serialize)]
enum SpritePlacement {
    Absent,
    Placed,
}

fn sprite_observations(kind: &str, sprite: Option<Sprite>) -> Result<Vec<Observation>, Outcome> {
    let placement = Observation::encoded(
        &format!("flight.sprite.{kind}.placed"),
        &match sprite {
            Some(_) => SpritePlacement::Placed,
            None => SpritePlacement::Absent,
        },
    )?;
    Ok(match sprite {
        Some(visible) => [
            placement,
            sprite_quantity(kind, "x", visible.x),
            sprite_quantity(kind, "y", visible.y),
        ]
        .into_iter()
        .chain(
            visible
                .speed
                .map(|speed| sprite_quantity(kind, "speed", speed)),
        )
        .collect(),
        None => Vec::from([placement]),
    })
}

fn sprite_quantity(kind: &str, field: &str, value: i64) -> Observation {
    Observation::quantity(&format!("flight.sprite.{kind}.{field}"), value)
}

fn fixed(Wrapping(place): Fixed) -> i64 {
    i64::from(place)
}

fn sampled_music(
    previous_function: u16,
    current: &FrameRecord,
) -> Result<Option<sound::MusicReply>, Outcome> {
    if stage_of(previous_function) == Some(Stage::WaitingForMusic) && super::is_finished(current) {
        music_request::reply(&current.wram).map(Some)
    } else {
        Ok(None)
    }
}

const fn music_window(
    stage: flight::Stage,
    sampled: Option<&sound::MusicReply>,
) -> music_request::Window {
    match stage {
        flight::Stage::Flight(_) => music_request::Window::Flight {
            reading: match sampled {
                Some(_) => music_request::MusicSample::Sampled,
                None => music_request::MusicSample::Unread,
            },
        },
        flight::Stage::Arrival(_) => music_request::Window::Arrival,
    }
}

fn compare_sample(
    cut: u64,
    scene_report: Option<&FlightReport>,
    sampled: Option<&sound::MusicReply>,
) -> Result<(), Outcome> {
    if scene_report.and_then(|frame| frame.music_sample.as_ref()) == sampled {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "flight.music.sample".into(),
        })
    }
}

fn rushing_sprite(
    StarRush {
        place,
        speed: RushSpeed(speed),
    }: StarRush,
) -> Sprite {
    Sprite {
        x: fixed(place.x),
        y: fixed(place.y),
        speed: Some(i64::from(speed)),
    }
}

fn shown_label(stage: FlightStage) -> Result<Option<Label>, Outcome> {
    match stage {
        FlightStage::Label(cursor) => Ok(Some(Label {
            step: match cursor.at {
                At::On(StepIndex(step)) => LabelStep::Showing(
                    u64::try_from(step).map_err(|_| data_failure(None, "flight label step"))?,
                ),
                At::Before(_) => LabelStep::Before,
            },
            hold: cursor.hold.get(),
        })),
        FlightStage::Starting
        | FlightStage::WaitingForMusic
        | FlightStage::RushingIn
        | FlightStage::FlyingAway
        | FlightStage::FadingOut
        | FlightStage::Done => Ok(None),
    }
}

fn played(
    state: &State,
    report: &FlightReport,
    typed: Option<TypedLetter>,
    scene: &Scene,
) -> Result<Fields, Outcome> {
    let stars = state.sprites.rushing_stars.map(rushing_sprite);
    let drifting = state
        .sprites
        .drifting
        .map(|_, sprite| sprite.map(drifting_sprite));
    let vortex = state
        .sprites
        .vortex
        .map(|vortex| vortex_sprite(vortex, scene));
    let label = shown_label(state.stage)?;
    let PlaneAngle(angle) = state.pose.angle;
    Ok(Fields {
        stage: Some(Stage::of(state.stage)),
        angle: i64::from(angle),
        zoom: i64::from(state.pose.zoom.get()),
        scroll_x: fixed(state.pose.scroll.x),
        scroll_y: fixed(state.pose.scroll.y),
        flash: report.flash.channels().map(i64::from),
        fade_count: i64::from(state.fade_count.get()),
        label,
        stars,
        drifting,
        vortex,
        others: 0,
        views: report.sprites.iter().map(sprite_view).collect(),
        end: flight_end(report.completion),
        typed: typed.map(letter_observation).into_iter().collect(),
        ..Fields::brightness_of(state)
    })
}

const fn flight_end(completion: scenes::flight::Completion) -> FlightEnd {
    match completion {
        scenes::flight::Completion::Flying => FlightEnd::Continues,
        scenes::flight::Completion::Arrived => FlightEnd::Done,
    }
}

fn letter_observation(current: TypedLetter) -> LetterObservation {
    LetterObservation {
        row: u32::from(current.place.row),
        column: u32::from(current.place.column),
        letter: current.letter,
    }
}

fn drifting_sprite(piece: scenes::flight::state::DriftingSprite) -> Sprite {
    Sprite {
        x: fixed(piece.place.x),
        y: fixed(piece.place.y),
        speed: None,
    }
}

fn vortex_sprite(vortex: scenes::flight::state::VortexSprite, scene: &Scene) -> Vortex {
    let look = vortex
        .cursor
        .and_then(|cursor| scene.vortex.showing(cursor))
        .copied();
    Vortex {
        sprite: Sprite {
            x: fixed(vortex.motion.place.x),
            y: fixed(vortex.motion.place.y),
            speed: None,
        },
        look,
    }
}

const fn sprite_view(view: &scenes::flight::DrawnSprite) -> SpriteView {
    SpriteView {
        kind: match view.appearance {
            Appearance::RushingStars => ViewKind::RushingStars,
            Appearance::Drifting(drifter) => ViewKind::Drifting(drifter),
            Appearance::Vortex(look) => ViewKind::Vortex(look),
        },
        x: view.place.x,
        y: view.place.y,
    }
}

const fn stage_of(function: u16) -> Option<Stage> {
    match function {
        FIRST_FRAME => Some(Stage::Starting),
        0xbde4 => Some(Stage::WaitingForMusic),
        0xbdf9 => Some(Stage::RushingIn),
        0xbfda => Some(Stage::FlyingAway),
        LABEL_FUNCTION => Some(Stage::Label),
        0xc0c5 => Some(Stage::FadingOut),
        0xc100 => Some(Stage::Done),
        _ => None,
    }
}

struct NativeFlight<'a> {
    previous: &'a FrameRecord,
    current: &'a FrameRecord,
    stage: Option<Stage>,
}

impl NativeFlight<'_> {
    fn fields(&self, label_steps: u64) -> Result<Fields, Outcome> {
        let Self {
            previous,
            current,
            stage,
        } = *self;
        let wram = &current.wram;
        let Sprites {
            stars,
            drifting,
            vortex,
            others,
            drawn,
        } = sprites(wram, SpritePhase::at(stage))?;
        let label = recorded_label(wram, stage, label_steps)?;
        let display = wram_byte(wram, usize::from(source::REG_INIDISP.offset))?;
        Ok(Fields {
            stage,
            angle: i64::from(word(wram, ANGLE)?),
            zoom: i64::from(word(wram, ZOOM)?),
            scroll_x: scroll_place(wram, SCROLL_X)?,
            scroll_y: scroll_place(wram, SCROLL_Y)?,
            flash: recorded_flash(wram)?,
            level: i64::from(display & LEVEL),
            display: display_of(display),
            fade_count: i64::from(word(wram, FADE_COUNT)?),
            label,
            stars,
            drifting,
            vortex,
            others,
            views: drawn,
            end: recorded_end(stage),
            typed: typed(previous, current)?,
        })
    }
}

const fn display_of(display: u8) -> Display {
    if display & BLANK == 0 {
        Display::Lit
    } else {
        Display::Blanked
    }
}

fn recorded_end(stage: Option<Stage>) -> FlightEnd {
    if stage == Some(Stage::Done) {
        FlightEnd::Done
    } else {
        FlightEnd::Continues
    }
}

fn label_steps(steps: u64, previous: &FrameRecord, current: &FrameRecord) -> Result<u64, Outcome> {
    if word(&current.wram, source::CINEMATIC_ACTIVE)? == LABEL_FUNCTION
        && (word(&previous.wram, source::CINEMATIC_ACTIVE)? != LABEL_FUNCTION
            || word(&previous.wram, LABEL_LIST)? != word(&current.wram, LABEL_LIST)?)
    {
        Ok(steps.saturating_add(1))
    } else {
        Ok(steps)
    }
}

fn scroll_place(wram: &[u8], ScrollWords { whole, fraction }: ScrollWords) -> Result<i64, Outcome> {
    Ok(fixed(types::fixed(
        Wrapping(word(wram, whole)?),
        word(wram, fraction)?,
    )))
}

fn wram_byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "played flight work RAM"))
}

fn recorded_label(
    wram: &[u8],
    stage: Option<Stage>,
    label_steps: u64,
) -> Result<Option<Label>, Outcome> {
    if stage == Some(Stage::Label) {
        Ok(Some(Label {
            step: LabelStep::Showing(label_steps.saturating_sub(1)),
            hold: word(wram, LABEL_TIMER)?,
        }))
    } else {
        Ok(None)
    }
}

fn recorded_flash(wram: &[u8]) -> Result<[i64; 3], Outcome> {
    Ok([
        i64::from(wram_byte(wram, FLASH_RED)? & CHANNEL),
        i64::from(wram_byte(wram, FLASH_GREEN)? & CHANNEL),
        i64::from(wram_byte(wram, FLASH_BLUE)? & CHANNEL),
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum ViewKind {
    RushingStars,
    Drifting(Drifter),
    Vortex(VortexLook),
    Unrecognized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
struct SpriteView {
    kind: ViewKind,
    x: i16,
    y: i16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpritePhase {
    Rushing,
    Turned,
}

impl SpritePhase {
    const fn at(stage: Option<Stage>) -> Self {
        if matches!(stage, Some(active) if active.is_turned()) {
            Self::Turned
        } else {
            Self::Rushing
        }
    }

    fn named_slot(self, at: usize) -> Option<NamedSprite> {
        match (self, at) {
            (Self::Rushing, STARS_SLOT) => Some(NamedSprite::Stars),
            (Self::Turned, VORTEX_SLOT) => Some(NamedSprite::Vortex),
            (Self::Turned, _) => DRIFTING_SLOTS
                .iter()
                .find(|entry| entry.slot == at)
                .map(|entry| NamedSprite::Drifting(entry.kind)),
            (Self::Rushing, _) => None,
        }
    }

    fn drawn_kind(self, at: usize, vortex: Option<VortexLook>) -> ViewKind {
        match self.named_slot(at) {
            Some(NamedSprite::Stars) => ViewKind::RushingStars,
            Some(NamedSprite::Vortex) => match vortex {
                Some(look) => ViewKind::Vortex(look),
                None => ViewKind::Unrecognized,
            },
            Some(NamedSprite::Drifting(kind)) => ViewKind::Drifting(kind),
            None => ViewKind::Unrecognized,
        }
    }
}

enum NamedSprite {
    Stars,
    Drifting(Drifter),
    Vortex,
}

struct Sprites {
    stars: Option<Sprite>,
    drifting: EnumMap<Drifter, Option<Sprite>>,
    vortex: Option<Vortex>,
    others: i64,
    drawn: Vec<SpriteView>,
}

#[derive(Clone, Copy)]
enum SpriteMotion {
    Rushing,
    Placed,
}

fn sprite(wram: &[u8], at: usize, motion: SpriteMotion) -> Result<Option<Sprite>, Outcome> {
    if slot_word(wram, SPRITE_LIST, at)? == 0 {
        Ok(None)
    } else {
        listed_sprite(wram, at, motion).map(Some)
    }
}

fn listed_sprite(wram: &[u8], at: usize, motion: SpriteMotion) -> Result<Sprite, Outcome> {
    Ok(Sprite {
        x: sprite_part(wram, at, SPRITE_X, SPRITE_X_FRACTION)?,
        y: sprite_part(wram, at, SPRITE_Y, SPRITE_Y_FRACTION)?,
        speed: match motion {
            SpriteMotion::Rushing => {
                Some(i64::from(slot_word(wram, SPRITE_SPEED, at)?.cast_signed()))
            }
            SpriteMotion::Placed => None,
        },
    })
}

fn sprites(wram: &[u8], phase: SpritePhase) -> Result<Sprites, Outcome> {
    let slot = |table, at| slot_word(wram, table, at);
    let mut drifting = EnumMap::default();
    let stars = match phase {
        SpritePhase::Rushing => sprite(wram, STARS_SLOT, SpriteMotion::Rushing)?,
        SpritePhase::Turned => {
            for &DrifterSlot { kind, slot: at } in DRIFTING_SLOTS {
                drifting[kind] = sprite(wram, at, SpriteMotion::Placed)?;
            }
            None
        }
    };
    let vortex = match phase {
        SpritePhase::Turned => match sprite(wram, VORTEX_SLOT, SpriteMotion::Placed)? {
            Some(placed) => Some(Vortex {
                sprite: placed,
                look: vortex_look(slot(SPRITE_LIST, VORTEX_SLOT)?),
            }),
            None => None,
        },
        SpritePhase::Rushing => None,
    };
    let look = vortex.and_then(|placed| placed.look);
    let drawn = drawn_slots(wram)?
        .into_iter()
        .map(|at| drawn_view(wram, phase, look, at))
        .collect::<Result<Vec<SpriteView>, Outcome>>()?;
    let others = other_sprites(wram, phase)?;
    Ok(Sprites {
        stars,
        drifting,
        vortex,
        others,
        drawn,
    })
}

const fn vortex_look(list: u16) -> Option<VortexLook> {
    match list {
        0xcc5b => Some(VortexLook::First),
        0xcc5f => Some(VortexLook::Second),
        _ => None,
    }
}

fn drawn_view(
    wram: &[u8],
    phase: SpritePhase,
    look: Option<VortexLook>,
    at: usize,
) -> Result<SpriteView, Outcome> {
    let y = slot_word(wram, SPRITE_Y, at)?.cast_signed();
    let kind = phase.drawn_kind(at, look);
    let x = slot_word(wram, SPRITE_X, at)?.cast_signed();
    Ok(SpriteView { kind, x, y })
}

fn other_sprites(wram: &[u8], phase: SpritePhase) -> Result<i64, Outcome> {
    let listed = (0..SLOTS)
        .filter(|&at| phase.named_slot(at).is_none())
        .map(|at| slot_word(wram, SPRITE_LIST, at))
        .collect::<Result<Vec<u16>, Outcome>>()?;
    Ok(listed
        .into_iter()
        .filter(|&list| list != 0)
        .fold(0_i64, |others, _| others.saturating_add(1)))
}

fn drawn_slots(wram: &[u8]) -> Result<Vec<usize>, Outcome> {
    (0..SLOTS)
        .rev()
        .filter_map(|at| drawn_slot(wram, at).transpose())
        .collect()
}

fn drawn_slot(wram: &[u8], at: usize) -> Result<Option<usize>, Outcome> {
    match slot_word(wram, SPRITE_MAP, at)? {
        0 => Ok(None),
        _ => {
            let y = slot_word(wram, SPRITE_Y, at)?;
            if y >> 8 != 0 && {
                let Sum {
                    value: shifted,
                    carry: Carry::Clear | Carry::Set,
                } = add_words(y, ROW_TEST_SHIFT);
                shifted.get()
            } >= ROW_TEST_LIMIT
            {
                Ok(None)
            } else {
                Ok(Some(at))
            }
        }
    }
}

fn sprite_part(
    wram: &[u8],
    at: usize,
    whole_table: usize,
    fraction_table: usize,
) -> Result<i64, Outcome> {
    let whole = slot_word(wram, whole_table, at)?;
    let fraction = slot_word(wram, fraction_table, at)?;
    Ok(fixed(types::fixed(Wrapping(whole), fraction)))
}

fn slot_word(wram: &[u8], table: usize, slot: usize) -> Result<u16, Outcome> {
    wram.get(table..)
        .and_then(|words| words.as_chunks::<2>().0.get(slot))
        .map(|&bytes| u16::from_le_bytes(bytes))
        .ok_or_else(|| data_failure(None, "played flight sprites"))
}

fn typed(previous: &FrameRecord, current: &FrameRecord) -> Result<Vec<LetterObservation>, Outcome> {
    fn layer(record: &FrameRecord) -> Result<&[[u16; LAYER_WIDTH]; LAYER_ROWS], Outcome> {
        record
            .vram
            .get(LABEL_LAYER)
            .and_then(|words| {
                words
                    .as_chunks::<LAYER_WIDTH>()
                    .0
                    .first_chunk::<LAYER_ROWS>()
            })
            .ok_or_else(|| data_failure(None, "played flight label layer"))
    }
    let before = layer(previous)?;
    let after = layer(current)?;
    Ok(before
        .iter()
        .zip(after)
        .zip(0_u32..)
        .flat_map(|((old, new), row)| typed_row(old, new, row))
        .collect())
}

fn typed_row(
    old: &[u16; LAYER_WIDTH],
    new: &[u16; LAYER_WIDTH],
    row: u32,
) -> impl Iterator<Item = LetterObservation> {
    old.iter()
        .zip(new)
        .zip(0_u32..)
        .filter(|((old_cell, new_cell), _)| old_cell != new_cell)
        .filter_map(move |((_, &cell), column)| letter_at(row, column, cell))
}

fn letter_at(row: u32, column: u32, cell: u16) -> Option<LetterObservation> {
    import::flight::letter(cell).map(|letter| LetterObservation {
        row,
        column,
        letter,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Recorded {
    Flight(Option<Stage>),
    Elsewhere,
}

impl Recorded {
    const fn stage(self) -> Option<Stage> {
        match self {
            Self::Flight(stage) => stage,
            Self::Elsewhere => None,
        }
    }
}

fn recorded(
    current: &FrameRecord,
    cut: u64,
    previous_function: u16,
    journey: flight::Stage,
) -> Result<Recorded, Outcome> {
    let at = |outcome| super::at(cut, outcome);
    let recorded_flight = word(&current.wram, source::GAME_STATE).map_err(at)? == FLIGHT
        && stage_of(previous_function).is_some();
    if recorded_flight == matches!(journey, flight::Stage::Flight(_)) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "flight.active".into(),
        })
    }?;
    if recorded_flight {
        Ok(Recorded::Flight(stage_of(
            word(&current.wram, source::CINEMATIC_ACTIVE).map_err(at)?,
        )))
    } else {
        Ok(Recorded::Elsewhere)
    }
}

fn push_light_lanes(
    lanes: &mut ObservationLanes<Vec<Observation>>,
    native: &Registers,
    committed: &Registers,
) -> Result<(), Outcome> {
    lanes.expected.extend(starting_light(native)?);
    lanes.actual.extend(starting_light(committed)?);
    Ok(())
}

fn starting_light(registers: &Registers) -> Result<[Observation; 3], Outcome> {
    let game::state::video::Brightness(level) = registers.brightness;
    Ok([
        Observation::encoded("flight.forced-blank", &registers.forced_blank)?,
        Observation::quantity("flight.display-level", i64::from(level)),
        cinematic::light(registers),
    ])
}

#[cfg(test)]
mod tests;
