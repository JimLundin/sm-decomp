use crate::replay::played::rows::Playback;

use super::{Report, Stop, arrival, frame, lag_schedule::ModelWork, rows::Rows, word};
use crate::replay::compare::{CompareFault, Observation, compare};
use crate::replay::music_request;
use crate::replay::{data_failure, result::Outcome};
use crate::source::{self, WramWord};
use core::num::Wrapping;
use enum_map::EnumMap;
use game::exact::save_files::Format;
use game::production::Production;
use game::production::flight_admission::{self, AdvanceFault};
use game::production::played::flight;
use game::state::video::Video;
use import::rom::Rom;
use oracle_record::FrameRecord;
use render::light::ScreenLight;
use scenes::flight::state::{Drifter, FlightStage, Scene, State, TypedLetter, VortexLook};
use scenes::flight::{Appearance, FlightReport, Rules};
use std::path::Path;
use std::sync::Arc;
use types::Fixed;
use types::program::At;

mod displayed_plane;

pub const MASKED: &[&str] = &[
    "CGRAM: the flight's colours as the setup loads them at cut 32 (T1), and the colours that cycle from the turn on (R4)",
    "before the turn, the low OAM lanes past those the frame drew, which keep what earlier frames left (E1)",
    "VRAM's mode 7 tilemap and tiles, with the picture's swap at the turn (E4)",
    "the BG1 tilemap but for the letters the label types: its emptying at the station, and each letter's palette, priority and flips (E2)",
    "the layers beyond main-screen selection and colour math at the turn (E4)",
    "the random number at lag cuts during flight, where the draw depends on timing (T1)",
    "the save to cartridge memory as the new game begins (P2)",
    "the preparation's transient room, palettes and actors before their publication (R2, C1)",
];

const SEED_HELD: &[&str] = &[
    "the frame counts, random number and music queue at the flight's start",
    "health, item controls, room quake, sound queue occupancy and shot charge from the flight's seed",
    super::start::ARRIVAL_SCREENS,
];

pub(crate) const BORROWED: &[&str] = &[
    super::start::ARRIVAL_PALETTES,
    super::ROOM_APPEARANCE,
    super::ROOM_CAMERA,
    "lag: whether each cut's frame of work finished",
    "lag: whether a frame of work begins, the last one's done",
    "the beginning of the prepared room's final music service (R2 and C1's loading, T1's lag)",
    "the start ready: the frame a new game's start is made ready (R2 and C1's loading, T1's lag)",
    "lag: the opportunity for the flight music set load to return",
    "arrival and rooms: whether a track waits in the queue as work begins",
    "audio: whether every sound request has been sent as the frame of work begins",
    "lag: the contents' fetch done on its first frame, within the slide",
    "the random number as a passage's frame begins: no owner here draws it through a passage",
];

const RULES: Rules = Rules::REFERENCE;

const FLIGHT: u16 = 0x1e;
const FIRST_FRAME: u16 = 0xbca0;
const LABEL_FUNCTION: u16 = 0xa38f;

const STAGES: [(u16, Stage); 7] = [
    (FIRST_FRAME, Stage::Starting),
    (0xbde4, Stage::WaitingForMusic),
    (0xbdf9, Stage::RushingIn),
    (0xbfda, Stage::FlyingAway),
    (LABEL_FUNCTION, Stage::Label),
    (0xc0c5, Stage::FadingOut),
    (0xc100, Stage::Done),
];

const ANGLE: WramWord = wram("MODE7_ANGLE", 0x198d);
const ZOOM: WramWord = wram("MODE7_ZOOM", 0x198f);
const X: [WramWord; 2] = [wram("BG1_X", 0x1993), wram("BG1_X_FRACTION", 0x1991)];
const Y: [WramWord; 2] = [wram("BG1_Y", 0x1997), wram("BG1_Y_FRACTION", 0x1995)];
const TRANSFORM: [WramWord; 4] = [
    wram("M7A", 0x0078),
    wram("M7B", 0x007a),
    wram("M7C", 0x007c),
    wram("M7D", 0x007e),
];
const SCROLL: [WramWord; 2] = [wram("BG1_SCROLL_X", 0x00b1), wram("BG1_SCROLL_Y", 0x00b3)];
const FLASH: [usize; 3] = [0x0074, 0x0075, 0x0076];
const CHANNEL: u8 = 0x1f;
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0f;
const FADE_COUNT: WramWord = wram("SCREEN_FADE_COUNTER", 0x0725);
const LABEL_LIST: WramWord = wram("CINEMATIC_BG_LIST", 0x19d3);
const LABEL_TIMER: WramWord = wram("CINEMATIC_BG_TIMER", 0x19e3);

const SLOTS: usize = 16;
const SPRITE_LIST: usize = 0x1b1d;
const SPRITE_X: usize = 0x1a7d;
const SPRITE_X_FRACTION: usize = 0x1add;
const SPRITE_Y: usize = 0x1a9d;
const SPRITE_Y_FRACTION: usize = 0x1afd;
const SPRITE_SPEED: usize = 0x1b7d;
const STARS_SLOT: usize = 15;
const DRIFTING_SLOTS: [(Drifter, usize); 4] = [
    (Drifter::LargeAsteroids, 15),
    (Drifter::Station, 14),
    (Drifter::SmallAsteroids, 13),
    (Drifter::DistantStars, 11),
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
const VORTEX_LOOKS: [(u16, VortexLook); 2] =
    [(0xcc5b, VortexLook::First), (0xcc5f, VortexLook::Second)];
const ROW_TEST_SHIFT: u16 = 0x80;
const ROW_TEST_LIMIT: u16 = 0x1ff;

const SPRITEMAP_BANK: u8 = 0x8c;
const OAM_LANES: usize = 128;

const LABEL_LAYER: core::ops::Range<usize> = 0x5c00..0x6000;
const LAYER_WIDTH: usize = 32;

const fn wram(name: &'static str, offset: u16) -> WramWord {
    WramWord { name, offset }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    const fn code(self) -> i64 {
        match self {
            Self::Starting => 0,
            Self::WaitingForMusic => 1,
            Self::RushingIn => 2,
            Self::FlyingAway => 3,
            Self::Label => 4,
            Self::FadingOut => 5,
            Self::Done => 6,
        }
    }

    const fn turned(self) -> bool {
        matches!(
            self,
            Self::FlyingAway | Self::Label | Self::FadingOut | Self::Done
        )
    }
}

pub(crate) fn starts(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(word(wram, source::GAME_STATE)? == FLIGHT
        && word(wram, source::CINEMATIC_ACTIVE)? == FIRST_FRAME)
}

pub(crate) fn play(
    rows: &mut Rows<'_>,
    rom: &Path,
    seed: &FrameRecord,
    (row, start, end): (&str, u64, u64),
) -> Result<Report, Outcome> {
    let report = |held, stop| Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held: SEED_HELD,
        borrowed: BORROWED,
        masked: MASKED,
    };
    let frame = frame::seed(&seed.wram)?;
    let journey = if super::finished(seed) {
        flight::Journey::start()
    } else {
        flight::Journey::resume_setup()
    };
    let controller = super::Controller::seeded(&seed.wram)?;
    let next = Continuation {
        owners: flight_admission::Continuation {
            journey,
            opening: music_request::seed(seed, flow::modes::Mode::FlightToCeres)?,
            arrival: super::start::arrival(&seed.wram)?,
        },
        frame,
        controller,
        input: super::start::ArrivalInputs::seed(&seed.wram)?,
    };
    let (held, stop) = through(
        next,
        rows,
        rom,
        (seed.clone(), start.saturating_add(1)..=end),
    )?;
    Ok(report(held, stop))
}

pub(crate) fn restored<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq>(
    original: &T,
    cut: u64,
    owner: &'static str,
) -> Result<T, Outcome> {
    let failure = || data_failure(Some(cut), owner);
    let bytes =
        canonical::try_to_bytes(original).map_err(|_| Outcome::CheckpointFailure { cut })?;
    let restored = canonical::from_bytes(&bytes).map_err(|_| failure())?;
    if original != &restored {
        return Err(failure());
    }
    Ok(restored)
}

pub(crate) struct Continuation {
    pub(crate) owners: flight_admission::Continuation,
    pub(crate) frame: game::production::played::frame::State,
    pub(crate) controller: super::Controller,
    pub(crate) input: super::start::ArrivalInputs,
}

pub(crate) fn through(
    continuation: Continuation,
    rows: &mut Rows<'_>,
    rom: &Path,
    (previous, cuts): (FrameRecord, core::ops::RangeInclusive<u64>),
) -> Result<(u64, Stop), Outcome> {
    let Continuation {
        owners,
        frame,
        controller,
        input,
    } = continuation;
    let assets = Assets::load(rom)?;
    let production =
        Production::seed_flight(owners, frame, Arc::clone(&assets.content)).map_err(|_| {
            Outcome::CheckpointFailure {
                cut: cuts.start().saturating_sub(1),
            }
        })?;
    let run = Run::new(production, assets, input, None);
    fly(run, rows, rom, Playback::new(previous, controller, cuts))
}

pub(super) fn fly(
    mut run: Run,
    rows: &mut Rows<'_>,
    rom: &Path,
    Playback {
        mut previous,
        mut controller,
        cuts,
    }: Playback,
) -> Result<(u64, Stop), Outcome> {
    let entry_cut = cuts.start().saturating_sub(1);
    run.restore(entry_cut)?;
    #[cfg(test)]
    let mut pending_arrival = None;
    let mut held: u64 = 0;
    let witnesses = rows.witnesses()?;
    let timing = witnesses.front_end()?;
    let music = run.owners()?.opening.music();
    music_request::compare(&previous, entry_cut, music, &music.reply())?;
    let end = *cuts.end();
    for cut in cuts {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played rows join"));
        }
        let observed = crate::replay::departure::ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let (row, local) = rows.place(cut)?;
        let input = flight_admission::Cut {
            work: if super::finished(&previous) {
                Some(flight::WorkStart)
            } else {
                None
            },
            end: super::screens::frame_end(&current, controller),
            load: timing.load(&row, local),
        };
        let (work, save_work) = match run.step(input, observed, rows.checkpoint_before(cut)) {
            Ok(result) => result,
            Err(outcome) => return Ok((held, Stop::At(super::at(cut, outcome)))),
        };
        rows.lag_work(cut, &current, work);
        #[cfg(test)]
        if save_work == save_files::FrameOfWork::Flight(save_files::FlightFrame::HandsOn) {
            rows.clock_cuts.push(cut);
        }
        #[cfg(not(test))]
        let _ = save_work;
        rows.checked_checkpoint(cut.saturating_sub(1))?;
        if !rows.proving_checkpoints()
            || matches!(run.owners()?.journey.stage, flight::Stage::Arrival(_))
        {
            run.restore(cut)?;
        }
        #[cfg(test)]
        if run.owners()?.journey.pending_arrival().is_some() {
            pending_arrival = Some(cut);
        }
        controller = controller.read(&current);
        if matches!(run.owners()?.journey.stage, flight::Stage::Arrival(_)) {
            #[cfg(test)]
            report_restores(entry_cut, cut, pending_arrival);
            let (more, stop) = new_game((run, &current, controller), rows, rom, cut..=end)?;
            return Ok((held.saturating_add(more), stop));
        }
        held = held.saturating_add(1);
        previous = current;
    }
    #[cfg(test)]
    report_restores(entry_cut, end, pending_arrival);
    Ok((held, Stop::End))
}

#[cfg(test)]
fn report_restores(entry: u64, cut: u64, pending: Option<u64>) {
    super::tests::diagnostic(format_args!(
        "FLIGHT CHECKPOINTS {} through cut {cut}, pending arrival {} at {}",
        cut.saturating_sub(entry).saturating_add(1),
        pending.is_some(),
        pending.unwrap_or_default(),
    ));
}

fn new_game(
    (flight, current, controller): (Run, &FrameRecord, super::Controller),
    rows: &mut Rows<'_>,
    rom: &Path,
    cuts: core::ops::RangeInclusive<u64>,
) -> Result<(u64, Stop), Outcome> {
    let (cut, end) = (*cuts.start(), *cuts.end());
    let content = super::ordinary::Content {
        movement: super::movement::Content::load(rom)?,
        appearance: super::appearance::Content::load(rom)?,
    };
    let witnesses = rows.witnesses()?;
    let incoming = super::start::Arrival::Flight {
        production: flight.production,
        input: flight.input,
        witness: flight.cartridge_witness.map(Box::new),
    };
    let mut play = super::Run::load(
        super::Start::Preparing(current, incoming),
        &content,
        &witnesses,
    )?;
    let arrival = play.view()?.state.arrival;
    let built = arrival::expected(&current.wram, arrival::CountObservation::Omitted)
        .and_then(|expected| flight_compared(&expected, &arrival::actual(arrival), cut));
    if let Err(outcome) = built {
        return Ok((0, Stop::At(super::at(cut, outcome))));
    }
    if cut == end {
        return Ok((1, Stop::End));
    }
    play.production = play.decode_room(cut)?;
    let (more, stop) = play.through(
        rows,
        Playback::new(current.clone(), controller, cut.saturating_add(1)..=end),
    )?;
    Ok((more.saturating_add(1), stop))
}

fn advance_failure(fault: AdvanceFault, cut: u64) -> Outcome {
    match fault {
        AdvanceFault::Checkpoint => Outcome::CheckpointFailure { cut },
        AdvanceFault::Journey(fault) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
        },
        AdvanceFault::Sprites(fault) => crate::replay::sprite_refusal(Some(cut))(fault),
        AdvanceFault::Cartridge(fault) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("played cartridge {}", crate::replay::failure_text(&fault)),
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

pub(crate) struct Run {
    pub(super) production: Production,
    assets: Assets,
    pub(super) input: super::start::ArrivalInputs,
    cartridge_witness: Option<super::power_on::CartridgeWitness>,
    report: Option<FlightReport>,
    label_steps: u64,
}

struct Assets {
    image: Rom,
    content: Arc<flight_admission::CheckpointContent>,
}

impl Assets {
    fn load(rom: &Path) -> Result<Self, Outcome> {
        let image = crate::replay::cartridge::open(rom)?;
        let assets = crate::replay::cartridge::from_rom(&image)?;
        let content = Arc::new(flight_admission::CheckpointContent::new(
            assets.scenes.flight,
            Format(assets.save),
            flight_admission::Rules {
                scene: RULES,
                sprites: render::budget::Rules::REFERENCE,
            },
            music_request::bank()?,
        ));
        Ok(Self { image, content })
    }
}

impl Run {
    const fn new(
        production: Production,
        assets: Assets,
        input: super::start::ArrivalInputs,
        cartridge_witness: Option<super::power_on::CartridgeWitness>,
    ) -> Self {
        Self {
            production,
            assets,
            input,
            cartridge_witness,
            report: None,
            label_steps: 0,
        }
    }

    pub(super) fn after_intro(
        rom: &Path,
        (mut production, witness): (Production, super::power_on::CartridgeWitness),
        (handoff, screens, waiting): (
            &flow::modes::HandOn<()>,
            [types::ScreenKind; tilemap::SCREEN_COUNT],
            player::appearance::SoundsWaiting,
        ),
        cut: u64,
    ) -> Result<Self, Outcome> {
        let assets = Assets::load(rom)?;
        let buttons = production
            .enter_flight(handoff, screens, Arc::clone(&assets.content))
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        let [_, _, _, cancel, select, _, _] = game::exact::save_files::control_words(&buttons)
            .map_err(crate::replay::unencodable(Some(cut)))?;
        let input = super::start::ArrivalInputs {
            bindings: crate::replay::hud::Bindings::new(select, cancel),
            appearance: crate::replay::ordinary::AppearanceInputs {
                waiting,
                charge: player::appearance::Charge::new(0)
                    .ok_or_else(|| data_failure(None, "intro actor charge"))?,
            },
        };
        Ok(Self::new(production, assets, input, Some(witness)))
    }

    pub(super) fn owners(&self) -> Result<&flight_admission::Continuation, Outcome> {
        self.production
            .flight()
            .ok_or_else(|| data_failure(None, "expected an admitted flight"))
    }

    fn clock(&self) -> Result<game::production::played::frame::State, Outcome> {
        self.production
            .state()
            .frame_clock
            .ok_or_else(|| data_failure(None, "expected a flight clock"))
    }

    fn video(&self) -> Result<&Video, Outcome> {
        self.production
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
    ) -> Result<(ModelWork, save_files::FrameOfWork), Outcome> {
        let crate::replay::departure::ReceivingCut {
            previous,
            current,
            cut,
        } = observed;
        let at = |outcome| super::at(cut, outcome);
        let prior_stage = self.owners()?.journey.stage;
        let mut decoded = checkpoint
            .map(|prior| super::restored_production(&self.production, prior))
            .transpose()?;
        let report = self
            .production
            .advance_flight(input)
            .map_err(|fault| advance_failure(fault, cut))?;
        if let Some(restored) = &mut decoded
            && restored.advance_flight(input).as_ref() != Ok(&report)
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        let music = self.owners()?.opening.music();
        music_request::compare(current, cut, music, &report.music.reply)?;
        let previous_function = word(&previous.wram, source::CINEMATIC_ACTIVE).map_err(at)?;
        let waiting = STAGES.contains(&(previous_function, Stage::WaitingForMusic));
        let sampled = if waiting && super::finished(current) {
            Some(music_request::reply(&current.wram).map_err(at)?)
        } else {
            None
        };
        let window = match self.owners()?.journey.stage {
            flight::Stage::Flight(_) => music_request::Window::Flight {
                reading: sampled.is_some(),
            },
            flight::Stage::Arrival(_) => music_request::Window::Arrival,
        };
        music_request::compare_opening(observed, window, &report.music).map_err(at)?;
        let report = report.scene;
        if report
            .as_ref()
            .and_then(|frame| frame.music_sample.as_ref())
            != sampled.as_ref()
        {
            return Err(Outcome::Difference {
                cut,
                field: "flight.music.sample".into(),
            });
        }
        let work = work_counts(report.as_ref());
        let oam_settled = match self.owners()?.journey.stage {
            flight::Stage::Flight(state) => {
                super::finished(current) && Stage::of(state.stage).turned()
            }
            flight::Stage::Arrival(_) => true,
        };
        if oam_settled {
            self.physical_oam_compared(current, cut)?;
        } else if report.is_some() && super::finished(current) {
            self.drawn_lanes_compared(current, cut)?;
        }
        let recorded_flight = word(&current.wram, source::GAME_STATE).map_err(at)? == FLIGHT
            && STAGES
                .iter()
                .any(|(function, _)| previous_function == *function);
        if recorded_flight != matches!(self.owners()?.journey.stage, flight::Stage::Flight(_)) {
            return Err(Outcome::Difference {
                cut,
                field: "flight.active".into(),
            });
        }
        let (mut expected, mut actual) = match self.owners()?.journey.stage {
            flight::Stage::Flight(state) => self.compared(&state, report, observed).map_err(at)?,
            flight::Stage::Arrival(_) => (Vec::new(), Vec::new()),
        };
        expected.extend(frame::expected(&current.wram).map_err(at)?);
        actual.extend(frame::actual(self.clock()?));
        if !recorded_flight || super::finished(current) {
            expected.push(frame::random_observation(
                frame::random(&current.wram).map_err(at)?,
            ));
            actual.push(frame::random_observation(self.clock()?.random));
        }
        flight_compared(&expected, &actual, cut)?;
        let save_work = self.check_handoff(prior_stage, observed)?;
        if let Some(restored) = decoded
            && restored != self.production
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        Ok((work, save_work))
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
        let (Some(cartridge), Some(witness)) = (
            self.production.state().cartridge.as_deref(),
            self.cartridge_witness.as_ref(),
        ) else {
            return Ok(());
        };
        witness.compare((cartridge, self.assets.content.format()), (current, cut))?;
        super::power_on::compare_oam_dma(self.video()?.dma()[0], current, cut)
    }

    fn physical_oam_compared(&self, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let physical =
            crate::replay::landing_site::oam(current).map_err(|outcome| super::at(cut, outcome))?;
        if self.video()?.memory.oam == physical {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "flight.physical-oam".into(),
            })
        }
    }

    fn drawn_lanes_compared(&self, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let at = |outcome| super::at(cut, outcome);
        let lanes = drawn_lanes(&current.wram, &self.assets.image).map_err(at)?;
        let physical = crate::replay::landing_site::oam(current).map_err(at)?;
        let played = &self.video()?.memory.oam;
        let high = |oam: &game::state::video::Oam, lane: usize| {
            let shift = u32::try_from((lane % 4).wrapping_mul(2)).unwrap_or(0);
            oam.high
                .get(lane / 4)
                .map(|byte| byte.checked_shr(shift).unwrap_or(0) & 0b11)
        };
        let differs = (0..lanes).any(|lane| {
            physical.low.get(lane) != played.low.get(lane)
                || high(&physical, lane) != high(played, lane)
        });
        if differs || lanes > played.low.len() {
            return Err(Outcome::Difference {
                cut,
                field: "flight.physical-oam.drawn".into(),
            });
        }
        Ok(())
    }

    fn compared(
        &mut self,
        state: &State,
        report: Option<FlightReport>,
        observed: crate::replay::departure::ReceivingCut<'_>,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let crate::replay::departure::ReceivingCut {
            previous, current, ..
        } = observed;
        let (typed, music) = if let Some(report) = report {
            let observations = (report.typed, played_music(&report.music)?);
            self.report = Some(report);
            observations
        } else {
            (None, Vec::new())
        };
        if step_begun(previous, current)? {
            self.label_steps = self.label_steps.saturating_add(1);
        }
        let recorded = recorded(previous, current, self.label_steps)?;
        let (mut expected, mut actual) = if let Some(report) = &self.report {
            (
                recorded.observations(),
                played(state, report, typed, self.assets.content.scene()).observations(),
            )
        } else {
            (
                recorded.brightness(),
                Fields::brightness_of(state).brightness(),
            )
        };
        if let Some(stage) = recorded.stage
            && stage != Stage::Starting
        {
            displayed_plane::observe(
                &mut expected,
                &mut actual,
                &current.ppu,
                &self.video()?.committed,
            );
        }
        let display = |value| Observation::quantity("flight.display", i64::from(value));
        expected.push(display(current.ppu.inidisp & (BLANK | LEVEL)));
        actual.push(display(
            state.brightness.level().get()
                | if matches!(state.brightness, ScreenLight::Blank(_)) {
                    BLANK
                } else {
                    0
                },
        ));
        let effects = super::screens::Queues::read(previous)?
            .added(current, super::screens::SoundQueues::Common)?;
        expected.push(Observation {
            field: "flight.sound-effects".into(),
            bytes: effects.concat(),
        });
        actual.push(Observation {
            field: "flight.sound-effects".into(),
            bytes: Vec::new(),
        });
        expected.push(music_observation(
            crate::replay::music_request::queued_since(&previous.wram, &current.wram)?,
        ));
        actual.push(music_observation(music));
        Ok((expected, actual))
    }
}

const fn work_counts(report: Option<&FlightReport>) -> ModelWork {
    let Some(report) = report else {
        return ModelWork::FlightToCeres {
            sprites_drawn: 0,
            music_requests: 0,
        };
    };
    ModelWork::FlightToCeres {
        sprites_drawn: report.sprite_frame.writes.len(),
        music_requests: report.music.len(),
    }
}

fn played_music(requests: &[sound::MusicRequest]) -> Result<Vec<[u16; 2]>, Outcome> {
    requests
        .iter()
        .map(crate::replay::music_request::words)
        .collect()
}

fn music_observation(requests: Vec<[u16; 2]>) -> Observation {
    Observation {
        field: "flight.music".to_owned(),
        bytes: requests
            .into_iter()
            .flatten()
            .flat_map(u16::to_le_bytes)
            .collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sprite {
    x: i64,
    y: i64,
    speed: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Display {
    #[default]
    Lit,
    Blanked,
}

impl From<bool> for Display {
    fn from(blanked: bool) -> Self {
        if blanked { Self::Blanked } else { Self::Lit }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FlightEnd {
    #[default]
    Continues,
    Done,
}

impl From<bool> for FlightEnd {
    fn from(done: bool) -> Self {
        if done { Self::Done } else { Self::Continues }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Fields {
    stage: Option<Stage>,
    angle: i64,
    zoom: i64,
    position: [i64; 2],
    transform: [i64; 4],
    scroll: [i64; 2],
    flash: [i64; 3],
    level: i64,
    display: Display,
    fade_count: i64,
    label: Option<(i64, i64)>,
    stars: Option<Sprite>,
    drifting: EnumMap<Drifter, Option<Sprite>>,
    vortex: Option<(Sprite, i64)>,
    others: i64,
    typed: Vec<(u32, u32, char)>,
    views: Vec<[i64; 3]>,
    end: FlightEnd,
}

impl Fields {
    fn brightness_of(state: &State) -> Self {
        Self {
            level: i64::from(state.brightness.level().get()),
            display: matches!(state.brightness, ScreenLight::Blank(_)).into(),
            ..Self::default()
        }
    }

    fn brightness(&self) -> Vec<Observation> {
        Vec::from([
            Observation::quantity("flight.brightness.level", self.level),
            Observation::quantity(
                "flight.brightness.blanked",
                i64::from(self.display == Display::Blanked),
            ),
        ])
    }

    fn observations(&self) -> Vec<Observation> {
        fn quantity(field: impl Into<String>, value: i64) -> Observation {
            Observation::quantity(field, value)
        }
        let [x, y] = self.position;
        let mut fields = Vec::from([
            quantity("flight.stage", stage_code(self.stage)),
            quantity("flight.angle", self.angle),
            quantity("flight.zoom", self.zoom),
            quantity("flight.position.x", x),
            quantity("flight.position.y", y),
        ]);
        fields.extend(
            ["a", "b", "c", "d"]
                .into_iter()
                .zip(self.transform)
                .map(|(name, value)| quantity(format!("flight.transform.{name}"), value)),
        );
        fields.push(quantity("flight.scroll.x", self.scroll[0]));
        fields.push(quantity("flight.scroll.y", self.scroll[1]));
        fields.extend(
            ["r", "g", "b"]
                .into_iter()
                .zip(self.flash)
                .map(|(name, value)| quantity(format!("flight.flash.{name}"), value)),
        );
        fields.extend(self.brightness());
        fields.push(quantity("flight.fade-count", self.fade_count));
        let (step, hold) = self.label.unwrap_or((-1, 0));
        fields.push(quantity("flight.label.step", step));
        fields.push(quantity("flight.label.hold", hold));
        let sprites = std::iter::once(("RushingStars", self.stars))
            .chain(
                self.drifting
                    .iter()
                    .map(|(kind, sprite)| (drifter_name(kind), *sprite)),
            )
            .chain(std::iter::once((
                "Vortex",
                self.vortex.map(|(sprite, _)| sprite),
            )));
        for (kind, sprite) in sprites {
            sprite_observations(&mut fields, kind, sprite);
        }
        fields.extend(
            self.vortex
                .map(|(_, look)| quantity("flight.sprite.Vortex.look", look)),
        );
        fields.push(quantity("flight.sprite.others", self.others));
        fields.push(Observation {
            field: "flight.sprite.views".to_owned(),
            bytes: self
                .views
                .iter()
                .flatten()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        });
        fields.push(quantity(
            "flight.done",
            i64::from(self.end == FlightEnd::Done),
        ));
        fields.push(Observation {
            field: "flight.typed".to_owned(),
            bytes: self
                .typed
                .iter()
                .flat_map(|&(row, column, letter)| {
                    [row, column, u32::from(letter)]
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                })
                .collect(),
        });
        fields
    }
}

const fn stage_code(stage: Option<Stage>) -> i64 {
    let Some(stage) = stage else {
        return -1;
    };
    stage.code()
}

fn sprite_observations(fields: &mut Vec<Observation>, kind: &str, sprite: Option<Sprite>) {
    let quantity =
        |field, value| Observation::quantity(format!("flight.sprite.{kind}.{field}"), value);
    fields.push(quantity("placed", i64::from(sprite.is_some())));
    let Some(sprite) = sprite else {
        return;
    };
    fields.push(quantity("x", sprite.x));
    fields.push(quantity("y", sprite.y));
    fields.extend(sprite.speed.map(|speed| quantity("speed", speed)));
}

fn fixed(place: Fixed) -> i64 {
    i64::from(place.0)
}

fn played(
    state: &State,
    report: &FlightReport,
    typed: Option<TypedLetter>,
    scene: &Scene,
) -> Fields {
    let stars = state.sprites.rushing_stars.map(|stars| Sprite {
        x: fixed(stars.place.x),
        y: fixed(stars.place.y),
        speed: Some(i64::from(stars.speed.0)),
    });
    let drifting = state.sprites.drifting.map(|_, sprite| {
        sprite.map(|sprite| Sprite {
            x: fixed(sprite.place.x),
            y: fixed(sprite.place.y),
            speed: None,
        })
    });
    let vortex = state.sprites.vortex.map(|vortex| {
        let look = vortex
            .cursor
            .and_then(|cursor| scene.vortex.showing(cursor))
            .copied();
        (
            Sprite {
                x: fixed(vortex.motion.place.x),
                y: fixed(vortex.motion.place.y),
                speed: None,
            },
            look_code(look),
        )
    });
    let label = if let FlightStage::Label(cursor) = state.stage {
        let step = match cursor.at {
            At::On(step) => i64::try_from(step.0).unwrap_or(i64::MAX),
            At::Before(_) => -1,
        };
        Some((step, i64::from(cursor.hold.get())))
    } else {
        None
    };
    Fields {
        stage: Some(Stage::of(state.stage)),
        angle: i64::from(state.pose.angle.0),
        zoom: i64::from(state.pose.zoom.get()),
        position: [fixed(state.pose.scroll.x), fixed(state.pose.scroll.y)],
        transform: [
            report.plane.matrix.a,
            report.plane.matrix.b,
            report.plane.matrix.c,
            report.plane.matrix.d,
        ]
        .map(i64::from),
        scroll: [report.plane.scroll.x, report.plane.scroll.y].map(i64::from),
        flash: report.flash.channels().map(i64::from),
        fade_count: i64::from(state.fade_count.get()),
        label,
        stars,
        drifting,
        vortex,
        others: 0,
        views: report
            .sprites
            .iter()
            .map(|view| {
                [
                    kind(view.appearance),
                    i64::from(view.place.x),
                    i64::from(view.place.y),
                ]
            })
            .collect(),
        end: report.arrived().into(),
        typed: typed
            .map(|typed| {
                (
                    u32::from(typed.place.row),
                    u32::from(typed.place.column),
                    typed.letter,
                )
            })
            .into_iter()
            .collect(),
        ..Fields::brightness_of(state)
    }
}

fn recorded(
    previous: &FrameRecord,
    current: &FrameRecord,
    label_steps: u64,
) -> Result<Fields, Outcome> {
    let wram = &current.wram;
    let function = word(wram, source::CINEMATIC_ACTIVE)?;
    let stage = STAGES
        .iter()
        .find(|(at, _)| *at == function)
        .map(|&(_, stage)| stage);
    let place = |[whole, fraction]: [WramWord; 2]| -> Result<i64, Outcome> {
        Ok(fixed(types::fixed(
            Wrapping(word(wram, whole)?),
            word(wram, fraction)?,
        )))
    };
    let signed =
        |at: WramWord| -> Result<i64, Outcome> { Ok(i64::from(word(wram, at)?.cast_signed())) };
    let byte = |at: usize| -> Result<u8, Outcome> {
        wram.get(at)
            .copied()
            .ok_or_else(|| data_failure(None, "played flight work RAM"))
    };
    let Sprites {
        stars,
        drifting,
        vortex,
        others,
        drawn,
    } = sprites(wram, SpritePhase::at(stage))?;
    let label = if stage == Some(Stage::Label) {
        Some((
            i64::try_from(label_steps.saturating_sub(1)).unwrap_or(i64::MAX),
            i64::from(word(wram, LABEL_TIMER)?),
        ))
    } else {
        None
    };
    let display = byte(usize::from(source::REG_INIDISP.offset))?;
    Ok(Fields {
        stage,
        angle: i64::from(word(wram, ANGLE)?),
        zoom: i64::from(word(wram, ZOOM)?),
        position: [place(X)?, place(Y)?],
        transform: [
            signed(TRANSFORM[0])?,
            signed(TRANSFORM[1])?,
            signed(TRANSFORM[2])?,
            signed(TRANSFORM[3])?,
        ],
        scroll: [signed(SCROLL[0])?, signed(SCROLL[1])?],
        flash: [
            i64::from(byte(FLASH[0])? & CHANNEL),
            i64::from(byte(FLASH[1])? & CHANNEL),
            i64::from(byte(FLASH[2])? & CHANNEL),
        ],
        level: i64::from(display & LEVEL),
        display: (display & BLANK != 0).into(),
        fade_count: i64::from(word(wram, FADE_COUNT)?),
        label,
        stars,
        drifting,
        vortex,
        others,
        views: drawn,
        end: (stage == Some(Stage::Done)).into(),
        typed: typed(previous, current)?,
    })
}

fn step_begun(previous: &FrameRecord, current: &FrameRecord) -> Result<bool, Outcome> {
    let in_label = |record: &FrameRecord| -> Result<bool, Outcome> {
        Ok(word(&record.wram, source::CINEMATIC_ACTIVE)? == LABEL_FUNCTION)
    };
    Ok(in_label(current)?
        && (!in_label(previous)?
            || word(&previous.wram, LABEL_LIST)? != word(&current.wram, LABEL_LIST)?))
}

const fn kind(sprite: Appearance) -> i64 {
    match sprite {
        Appearance::RushingStars => 0,
        Appearance::Drifting(Drifter::Station) => 1,
        Appearance::Drifting(Drifter::SmallAsteroids) => 2,
        Appearance::Drifting(Drifter::LargeAsteroids) => 3,
        Appearance::Vortex(VortexLook::First) => 4,
        Appearance::Drifting(Drifter::DistantStars) => 5,
        Appearance::Vortex(VortexLook::Second) => 6,
    }
}

const fn look_code(look: Option<VortexLook>) -> i64 {
    match look {
        Some(VortexLook::First) => 0,
        Some(VortexLook::Second) => 1,
        None => -1,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpritePhase {
    Rushing,
    Turned,
}

impl SpritePhase {
    const fn at(stage: Option<Stage>) -> Self {
        if matches!(stage, Some(stage) if stage.turned()) {
            Self::Turned
        } else {
            Self::Rushing
        }
    }

    fn drawn_kind(self, at: usize, vortex: Option<(Sprite, i64)>) -> i64 {
        match (self, at) {
            (Self::Rushing, STARS_SLOT) => kind(Appearance::RushingStars),
            (Self::Turned, VORTEX_SLOT) => match vortex {
                Some((_, 0)) => kind(Appearance::Vortex(VortexLook::First)),
                Some((_, 1)) => kind(Appearance::Vortex(VortexLook::Second)),
                _ => -1,
            },
            (Self::Turned, _) => match DRIFTING_SLOTS.iter().find(|(_, of)| *of == at) {
                Some(&(drifter, _)) => kind(Appearance::Drifting(drifter)),
                None => -1,
            },
            (Self::Rushing, _) => -1,
        }
    }
}

struct Sprites {
    stars: Option<Sprite>,
    drifting: EnumMap<Drifter, Option<Sprite>>,
    vortex: Option<(Sprite, i64)>,
    others: i64,
    drawn: Vec<[i64; 3]>,
}

#[derive(Clone, Copy)]
enum SpriteMotion {
    Rushing,
    Placed,
}

fn sprite(wram: &[u8], at: usize, motion: SpriteMotion) -> Result<Option<Sprite>, Outcome> {
    let slot = |table| slot_word(wram, table, at);
    if slot(SPRITE_LIST)? == 0 {
        return Ok(None);
    }
    let part = |whole, fraction| -> Result<i64, Outcome> {
        Ok(fixed(types::fixed(Wrapping(slot(whole)?), slot(fraction)?)))
    };
    Ok(Some(Sprite {
        x: part(SPRITE_X, SPRITE_X_FRACTION)?,
        y: part(SPRITE_Y, SPRITE_Y_FRACTION)?,
        speed: match motion {
            SpriteMotion::Rushing => Some(i64::from(slot(SPRITE_SPEED)?.cast_signed())),
            SpriteMotion::Placed => None,
        },
    }))
}

fn sprites(wram: &[u8], phase: SpritePhase) -> Result<Sprites, Outcome> {
    let slot = |table, at| slot_word(wram, table, at);
    let mut used = Vec::new();
    let mut stars = None;
    let mut drifting: EnumMap<Drifter, Option<Sprite>> = EnumMap::default();
    let mut vortex = None;
    if phase == SpritePhase::Rushing {
        used.push(STARS_SLOT);
        stars = sprite(wram, STARS_SLOT, SpriteMotion::Rushing)?;
    } else {
        for (kind, at) in DRIFTING_SLOTS {
            used.push(at);
            drifting[kind] = sprite(wram, at, SpriteMotion::Placed)?;
        }
        used.push(VORTEX_SLOT);
    }
    if phase == SpritePhase::Turned
        && let Some(placed) = sprite(wram, VORTEX_SLOT, SpriteMotion::Placed)?
    {
        let list = slot(SPRITE_LIST, VORTEX_SLOT)?;
        let look = VORTEX_LOOKS
            .iter()
            .find(|(at, _)| *at == list)
            .map(|&(_, look)| look);
        vortex = Some((placed, look_code(look)));
    }
    let mut drawn = Vec::new();
    for at in drawn_slots(wram)? {
        let y = slot(SPRITE_Y, at)?;
        let code = phase.drawn_kind(at, vortex);
        let [x, y] = [slot(SPRITE_X, at)?, y].map(|whole| i64::from(whole.cast_signed()));
        drawn.push([code, x, y]);
    }
    let mut others: i64 = 0;
    for at in (0..SLOTS).filter(|at| !used.contains(at)) {
        if slot(SPRITE_LIST, at)? != 0 {
            others = others.saturating_add(1);
        }
    }
    Ok(Sprites {
        stars,
        drifting,
        vortex,
        others,
        drawn,
    })
}

fn drawn_slots(wram: &[u8]) -> Result<Vec<usize>, Outcome> {
    let mut drawn = Vec::new();
    for at in (0..SLOTS).rev() {
        if slot_word(wram, SPRITE_MAP, at)? == 0 {
            continue;
        }
        let y = slot_word(wram, SPRITE_Y, at)?;
        if y >> 8 != 0 && y.wrapping_add(ROW_TEST_SHIFT) >= ROW_TEST_LIMIT {
            continue;
        }
        drawn.push(at);
    }
    Ok(drawn)
}

fn drawn_lanes(wram: &[u8], image: &Rom) -> Result<usize, Outcome> {
    let mut lanes: usize = 0;
    for at in drawn_slots(wram)? {
        let pointer = slot_word(wram, SPRITE_MAP, at)?;
        let map = import::spritemap::load(
            image.lorom(),
            import::rom::RomAddress::new(SPRITEMAP_BANK, pointer),
        )
        .map_err(|_| data_failure(None, "played flight spritemap"))?;
        lanes = lanes.saturating_add(map.entries.len());
    }
    Ok(lanes.min(OAM_LANES))
}

fn slot_word(wram: &[u8], table: usize, slot: usize) -> Result<u16, Outcome> {
    wram.get(table..)
        .and_then(|words| words.as_chunks::<2>().0.get(slot))
        .map(|bytes| u16::from_le_bytes(*bytes))
        .ok_or_else(|| data_failure(None, "played flight sprites"))
}

fn typed(previous: &FrameRecord, current: &FrameRecord) -> Result<Vec<(u32, u32, char)>, Outcome> {
    fn layer(record: &FrameRecord) -> Result<&[[u16; LAYER_WIDTH]], Outcome> {
        record
            .vram
            .get(LABEL_LAYER)
            .map(|words| words.as_chunks::<LAYER_WIDTH>().0)
            .ok_or_else(|| data_failure(None, "played flight label layer"))
    }
    let (before, after) = (layer(previous)?, layer(current)?);
    let tiles = before
        .iter()
        .zip(after)
        .zip(0_u32..)
        .flat_map(|((old, new), row)| {
            old.iter()
                .zip(new)
                .zip(0_u32..)
                .map(move |((old, new), column)| (row, column, old, new))
        });
    Ok(tiles
        .filter(|(_, _, old, new)| old != new)
        .filter_map(|(row, column, _, &new)| {
            import::flight::letter(new).map(|letter| (row, column, letter))
        })
        .collect())
}

#[cfg(test)]
mod tests;
