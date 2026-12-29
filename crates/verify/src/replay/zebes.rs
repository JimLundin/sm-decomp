use core::num::Wrapping;
use flow::modes::OpeningMusicState;
use game::production::escape_departure;

use game::production::played::zebes::Cut;
use game::production::played::zebes::{Colours, Flow, Output, SceneSeed, State};
use game::production::{Production, ProductionFault, ProductionOutputs, Unsupported};
use game::production::{SceneContent, SceneFrame};

use super::light::ObservedLight;
use game::state::video::{NmiBatch, Oam, VideoMemory, Vram};
use oracle_record::FrameRecord;
use render::light::FadeCount;
use scenes::zebes::content::{StarField, SubtitleChoice};
use scenes::zebes::{
    CaptionAge, CinematicView, ColourEffectRequest, PictureMotion, UpwardSpeed, ZebesPicture,
    ZebesStage,
};
use types::Fixed;
use types::NamedStart;

use super::compare::Observation;
use super::data_failure;
use super::readers::ExpectedCut;
use super::result::Outcome;

const GAME_FLOW: usize = 0x0998;
const SCENE: usize = 0x1f51;
const SCENE_FLOW: u16 = 0x22;
const LOADING_FLOW: u16 = 6;
const FINISHED: usize = 0x05b6;
const ENERGY: usize = 0x09c2;
const ENERGY_CAPACITY: usize = 0x09c4;
const DESTINATION: usize = 0xd914;
const LANDING_SITE: u16 = 0x22;
const CERES_START: u16 = 0x1f;
const SUBTITLES: usize = 0x09e2;

struct MotionObservation {
    picture: ZebesPicture,
    offset: usize,
    native_picture: u16,
    field: &'static str,
}

const PICTURES: &[MotionObservation; 7] = &[
    MotionObservation {
        picture: ZebesPicture::Planet,
        offset: 30,
        native_picture: 0x9558,
        field: "motion.Planet",
    },
    MotionObservation {
        picture: ZebesPicture::Stars(StarField::First),
        offset: 28,
        native_picture: 0x975e,
        field: "motion.Stars(First)",
    },
    MotionObservation {
        picture: ZebesPicture::Stars(StarField::Second),
        offset: 26,
        native_picture: 0x979c,
        field: "motion.Stars(Second)",
    },
    MotionObservation {
        picture: ZebesPicture::Stars(StarField::Third),
        offset: 24,
        native_picture: 0x97bc,
        field: "motion.Stars(Third)",
    },
    MotionObservation {
        picture: ZebesPicture::Stars(StarField::Fourth),
        offset: 22,
        native_picture: 0x97d2,
        field: "motion.Stars(Fourth)",
    },
    MotionObservation {
        picture: ZebesPicture::English,
        offset: 20,
        native_picture: 0x9654,
        field: "motion.English",
    },
    MotionObservation {
        picture: ZebesPicture::Japanese,
        offset: 18,
        native_picture: 0x968d,
        field: "motion.Japanese",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    BlankHandoff,
    Elsewhere,
}

pub(crate) fn entry(seed: &FrameRecord) -> Result<Entry, Outcome> {
    Ok(
        if word(seed, GAME_FLOW)? == SCENE_FLOW
            && word(seed, SCENE)? == 0xc699
            && byte(seed, 0x0051)? & 0x80 != 0
        {
            Entry::BlankHandoff
        } else {
            Entry::Elsewhere
        },
    )
}

pub(crate) fn content(rom: &std::path::Path) -> Result<data::assets::zebes::Zebes, Outcome> {
    Ok(super::cartridge::load(rom)?.scenes.zebes)
}

pub(crate) struct FlightSeed {
    pub(crate) world: game::State<OpeningMusicState>,
    pub(crate) content: data::assets::zebes::Zebes,
}

pub(crate) fn seed_state(rom: &std::path::Path, seed: &FrameRecord) -> Result<FlightSeed, Outcome> {
    if entry(seed)? == Entry::BlankHandoff {
        handoff_state(rom, seed)
    } else {
        Err(data_failure(
            Some(seed.index),
            "blank station-to-Zebes landing context",
        ))
    }
}

fn handoff_state(rom: &std::path::Path, seed: &FrameRecord) -> Result<FlightSeed, Outcome> {
    let destination = destination(word(seed, DESTINATION)?)
        .ok_or_else(|| data_failure(Some(seed.index), "flight loading context"))?;
    let content = content(rom)?;
    let scene = scene_seed(seed, &content)?;
    let oam = scene.oam;
    let flight = State::start(scene, destination);
    let progress = seed_progress(seed)?;
    let display = crate::ppu::registers(&seed.ppu);
    let cgram = flight.colours.cgram();
    let video = game::state::video::Video::seeded(
        VideoMemory {
            vram: Vram::try_from(seed.vram.clone())
                .map_err(|_| data_failure(Some(seed.index), "flight seed VRAM"))?,
            oam,
            cgram,
        },
        display,
        NmiBatch {
            registers: display,
            cgram,
            oam,
            ..NmiBatch::default()
        },
    );
    let world = game::State {
        mode: Some(game::ModeState::Escape(Box::new(
            escape_departure::State::Zebes(Box::new(flight)),
        ))),
        video: Some(Box::new(video).into()),
        frame_clock: Some(crate::replay::played::frame::seed(&seed.wram)?),
        progress: Some(progress),
        ..game::State::default()
    };
    Ok(FlightSeed { world, content })
}

fn scene_seed(
    seed: &FrameRecord,
    content: &data::assets::zebes::Zebes,
) -> Result<SceneSeed, Outcome> {
    let palette = super::colour_effects::seed_palette(seed, "flight initial palette")?;
    let oam = seed_oam(seed)?;
    Ok(SceneSeed {
        health: super::health_tail::decode(&seed.wram, Some(seed.index))?,
        colours: Colours {
            palette,
            effects: super::colour_effects::places(&seed.wram, content)?,
        },
        oam,
        subtitles: if word(seed, SUBTITLES)? == 0 {
            SubtitleChoice::EnglishOnly
        } else {
            SubtitleChoice::WithJapanese
        },
    })
}

fn seed_oam(seed: &FrameRecord) -> Result<Oam, Outcome> {
    let low_bytes = seed
        .oam
        .get(..512)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed low OAM"))?;
    let low = super::sprites::oam_low(low_bytes)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed low OAM"))?;
    let high = seed
        .oam
        .get(512..544)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed high OAM"))?;
    Ok(Oam {
        low,
        high: high
            .try_into()
            .map_err(|_| data_failure(Some(seed.index), "flight seed high OAM"))?,
    })
}

fn seed_progress(seed: &FrameRecord) -> Result<session::progress::Progress, Outcome> {
    let capacity = types::WholeEnergy::new(word(seed, ENERGY_CAPACITY)?)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed energy capacity"))?;
    let initial = session::progress::Progress::default();
    let inventory = initial.inventory;
    let supplies = inventory.supplies;
    Ok(session::progress::Progress {
        inventory: session::progress::Inventory {
            supplies: session::progress::Supplies {
                energy_capacity: capacity,
                ..supplies
            },
            ..inventory
        },
        ..initial
    })
}

pub(crate) fn admit_seed(rom: &std::path::Path, seed: &FrameRecord) -> Result<Production, Outcome> {
    let FlightSeed {
        world: state,
        content,
    } = seed_state(rom, seed)?;
    admit(state, content, seed.index)
}

fn admit(
    state: game::State<OpeningMusicState>,
    content: data::assets::zebes::Zebes,
    cut: u64,
) -> Result<Production, Outcome> {
    Production::admit_scene_state(
        state,
        SceneContent::Zebes(Box::new(content)),
        game::production::Rules::default(),
    )
    .map_err(|fault| admission_failure(cut, &fault))
}

fn admission_failure(cut: u64, fault: &game::production::AdmissionFault) -> Outcome {
    data_failure(
        Some(cut),
        &format!(
            "flight production admission {}",
            crate::replay::failure_text(fault)
        ),
    )
}

pub(crate) const fn cadence(record: &FrameRecord) -> Cut {
    if super::played::platform::is_finished(record) {
        Cut::Finished
    } else {
        Cut::BorrowedLag
    }
}

pub(crate) fn advance(
    production: &mut Production,
    input: Cut,
    cut: u64,
) -> Result<ProductionOutputs, Outcome> {
    match production.advance(SceneFrame::Zebes(input).into()) {
        Ok(output) if matches!(output.escape(), Some(escape_departure::Output::Zebes(_))) => {
            Ok(output)
        }
        Err(ProductionFault::Unsupported(Unsupported::Zebes(fault))) => Err(Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("Zebes flight {}", crate::replay::failure_text(&fault)),
        }),
        _ => Err(data_failure(Some(cut), "flight production scope")),
    }
}

fn byte(record: &FrameRecord, index: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(index)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "flight WRAM byte"))
}

fn word(record: &FrameRecord, index: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(record, index)?,
        byte(record, index.saturating_add(1))?,
    ]))
}

fn quantity(field: &str, value: i64) -> Observation {
    Observation::quantity(&format!("zebes.{field}"), value)
}

fn packed(field: &str, values: &[u16]) -> Observation {
    bytes(
        field,
        values.iter().copied().flat_map(u16::to_le_bytes).collect(),
    )
}

fn bytes(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("zebes.{field}"),
        bytes,
    }
}

fn capacity(production: &Production) -> Result<types::WholeEnergy, Outcome> {
    let progress = production
        .world()
        .progress
        .as_ref()
        .ok_or_else(|| data_failure(None, "flight actual progress"))?;
    Ok(progress.inventory.supplies.energy_capacity)
}

fn state(production: &Production) -> Result<&State, Outcome> {
    match production.escape() {
        Some(escape_departure::State::Zebes(state)) => Ok(state),
        _ => departed_state(production),
    }
}

fn departed_state(production: &Production) -> Result<&State, Outcome> {
    match production.departure().map(|run| &run.scene) {
        Some(game::production::played::departure::Scene::Flight(state)) => Ok(state),
        _ => Err(data_failure(None, "flight actual state")),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Stage {
    Pending,
    Revealing,
    Caption,
    Rightward,
    Banking,
    Leftward,
    Still,
    Sliding,
    Leaving,
    Complete,
}

#[derive(serde::Serialize)]
enum Request {
    None,
    ReplaceActive,
    CaptionBrightens,
    CaptionDims,
    Handoff,
}

#[derive(serde::Serialize)]
enum Route {
    Flight,
    Loading,
}

#[derive(serde::Serialize)]
enum Counter {
    Idle,
    Reveal { wait: RevealWait, beat: u16 },
    CaptionAge(u16),
    StillHold(u16),
}

#[derive(serde::Serialize)]
enum RevealWait {
    NoWait,
    Wait(u16),
}

pub(crate) fn actual(
    production: &Production,
    output: &Output,
) -> Result<Vec<Observation>, Outcome> {
    let capacity = capacity(production)?;
    let state = state(production)?;
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "flight actual clock"))?;
    let scene = scene_fields(state, output)?;
    let flight = [
        quantity("energy", i64::from(state.health.energy.whole.get())),
        quantity("maximum", i64::from(capacity.get())),
        quantity("finished", i64::from(clock.finished_frames)),
        Observation::encoded(
            "zebes.flow",
            &match state.flow {
                Flow::Flight(_) => Route::Flight,
                Flow::Loading(_) => Route::Loading,
            },
        )?,
        Observation::encoded("zebes.destination", &state.flow.destination())?,
    ];
    let pictures = PICTURES.iter().map(
        |&MotionObservation {
             picture: kind,
             field,
             ..
         }| packed(field, motion_words(state, kind).as_slice().as_flattened()),
    );
    let request = Observation::encoded("zebes.request", &request(output))?;
    Ok(scene
        .into_iter()
        .chain(flight)
        .chain(pictures)
        .chain([request])
        .collect())
}

fn scene_fields(state: &State, output: &Output) -> Result<[Observation; 6], Outcome> {
    let owned = &state.scene;
    let picture = &output.scene.picture;
    let FlightStage { phase, counter } = flight_stage(owned.stage);
    let [x_whole, x_fraction] = fixed_words(owned.pose.scroll.x);
    let [y_whole, y_fraction] = fixed_words(owned.pose.scroll.y);
    let render::plane::PlaneAngle(angle) = owned.pose.angle;
    Ok([
        Observation::encoded("zebes.stage", &phase)?,
        Observation::encoded("zebes.light", &ObservedLight::carried(picture.light))?,
        quantity("mosaic", i64::from(picture.mosaic.get())),
        Observation::encoded("zebes.view", &picture.view)?,
        Observation::encoded("zebes.counter", &counter)?,
        packed(
            "pose",
            &[
                u16::from(angle),
                owned.pose.zoom.get(),
                x_whole,
                x_fraction,
                y_whole,
                y_fraction,
            ],
        ),
    ])
}

fn motion_words(state: &State, kind: ZebesPicture) -> Option<[u16; 5]> {
    state.scene.pictures[kind].map(picture_words)
}

const fn picture_words(motion: PictureMotion) -> [u16; 5] {
    let [position_x, fraction_x] = fixed_words(motion.position.x);
    let [position_y, fraction_y] = fixed_words(motion.position.y);
    let UpwardSpeed(speed) = motion.speed;
    [position_x, fraction_x, position_y, fraction_y, speed]
}

const fn request(output: &Output) -> Request {
    match (
        output.scene.requests.colour_effect,
        &output.scene.requests.handoff,
    ) {
        (Some(ColourEffectRequest::ReplaceActive { .. }), _) => Request::ReplaceActive,
        (Some(ColourEffectRequest::CaptionBrightens(_)), _) => Request::CaptionBrightens,
        (Some(ColourEffectRequest::CaptionDims(_)), _) => Request::CaptionDims,
        (None, Some(_)) => Request::Handoff,
        (None, None) => Request::None,
    }
}

struct FlightStage {
    phase: Stage,
    counter: Counter,
}

impl FlightStage {
    const fn idle(phase: Stage) -> Self {
        Self {
            phase,
            counter: Counter::Idle,
        }
    }
}

fn flight_stage(stage: ZebesStage) -> FlightStage {
    match stage {
        ZebesStage::Pending => FlightStage::idle(Stage::Pending),
        ZebesStage::Revealing { fade, beat } => FlightStage {
            phase: Stage::Revealing,
            counter: Counter::Reveal {
                wait: if fade == FadeCount::ONE {
                    RevealWait::Wait(fade.get())
                } else {
                    RevealWait::NoWait
                },
                beat: u16::from(beat.get()),
            },
        },
        ZebesStage::Caption {
            age: CaptionAge(age),
        } => FlightStage {
            phase: Stage::Caption,
            counter: Counter::CaptionAge(age),
        },
        ZebesStage::Rightward => FlightStage::idle(Stage::Rightward),
        ZebesStage::Banking => FlightStage::idle(Stage::Banking),
        ZebesStage::Leftward => FlightStage::idle(Stage::Leftward),
        ZebesStage::Still { hold } => FlightStage {
            phase: Stage::Still,
            counter: Counter::StillHold(hold.get()),
        },
        ZebesStage::Sliding => FlightStage::idle(Stage::Sliding),
        ZebesStage::Leaving => FlightStage::idle(Stage::Leaving),
        ZebesStage::Complete => FlightStage::idle(Stage::Complete),
    }
}

pub(crate) const fn destination(word: u16) -> Option<NamedStart> {
    match word {
        LANDING_SITE => Some(NamedStart::LandingSite),
        CERES_START => Some(NamedStart::StationStart),
        _ => None,
    }
}

const fn fixed_words(Wrapping(position): Fixed) -> [u16; 2] {
    let [fraction_low, fraction_high, whole_low, whole_high] = position.to_le_bytes();
    [
        u16::from_le_bytes([whole_low, whole_high]),
        u16::from_le_bytes([fraction_low, fraction_high]),
    ]
}

pub(crate) fn expected(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<ExpectedCut, Outcome> {
    let flow = word(current, GAME_FLOW)?;
    let turn = flight_turn(previous, current)?;
    let stage = stage(current, flow)?;
    let recorded = recorded_fields(current, flow)?;
    let picture = match turn {
        FlightTurn::Held => Vec::new(),
        FlightTurn::Setup | FlightTurn::Advance => expected_picture(current, stage)?,
    };
    let semantics = recorded
        .into_iter()
        .chain(picture)
        .collect::<Vec<Observation>>();
    let outputs = expected_outputs(previous, current, turn)?;
    let semantic_count = semantics.len();
    let output_count = outputs.len();
    let fields = semantics.iter().chain(&outputs).cloned().collect();
    Ok(ExpectedCut {
        fields,
        semantics,
        semantic_count,
        output_count,
        replies: 0,
    })
}

fn recorded_fields(current: &FrameRecord, flow: u16) -> Result<[Observation; 6], Outcome> {
    let route = match flow {
        SCENE_FLOW => Ok(Route::Flight),
        LOADING_FLOW => Ok(Route::Loading),
        _ => Err(data_failure(Some(current.index), "flight observed route")),
    }?;
    let start = destination(word(current, DESTINATION)?)
        .ok_or_else(|| data_failure(Some(current.index), "flight observed destination"))?;
    Ok([
        Observation::encoded(
            "zebes.light",
            &ObservedLight::recorded(byte(current, 0x0051)?),
        )?,
        quantity("energy", i64::from(word(current, ENERGY)?)),
        quantity("maximum", i64::from(word(current, ENERGY_CAPACITY)?)),
        quantity("finished", i64::from(word(current, FINISHED)?)),
        Observation::encoded("zebes.flow", &route)?,
        Observation::encoded("zebes.destination", &start)?,
    ])
}

fn flight_turn(previous: &FrameRecord, current: &FrameRecord) -> Result<FlightTurn, Outcome> {
    if cadence(current) == Cut::BorrowedLag {
        Ok(FlightTurn::Held)
    } else {
        Ok(match word(previous, SCENE)? {
            0xc699 => FlightTurn::Setup,
            _ => FlightTurn::Advance,
        })
    }
}

fn stage(current: &FrameRecord, flow: u16) -> Result<Stage, Outcome> {
    if flow == LOADING_FLOW {
        Ok(Stage::Complete)
    } else {
        match word(current, SCENE)? {
            0xc699 => Ok(Stage::Pending),
            0xc79c | 0xc7ca => Ok(Stage::Revealing),
            0xa38f => Ok(Stage::Caption),
            0xc9f9 => Ok(Stage::Rightward),
            0xca36 => Ok(Stage::Banking),
            0xca85 => Ok(Stage::Leftward),
            0xcad0 => Ok(Stage::Still),
            0xcade => Ok(Stage::Sliding),
            0xcadf => Ok(Stage::Leaving),
            _ => Err(data_failure(Some(current.index), "flight observed stage")),
        }
    }
}

fn expected_picture(current: &FrameRecord, stage: Stage) -> Result<Vec<Observation>, Outcome> {
    let counter = expected_counter(current, stage)?;
    let scene = [
        Observation::encoded("zebes.stage", &stage)?,
        quantity(
            "mosaic",
            i64::from((byte(current, 0x0057)? >> 4).saturating_add(1)),
        ),
        Observation::encoded("zebes.view", &observed_view(current)?)?,
        Observation::encoded("zebes.counter", &counter)?,
        packed(
            "pose",
            &words_at(current, [0x198d, 0x198f, 0x1993, 0x1991, 0x1997, 0x1995])?,
        ),
    ];
    let pictures = PICTURES
        .iter()
        .map(|motion| observed_motion(current, motion))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    Ok(scene.into_iter().chain(pictures).collect())
}

fn caption_age(current: &FrameRecord) -> Result<u16, Outcome> {
    let end = match word(current, 0x1b31)? {
        0xccbf => Ok(64u16),
        0xccc5 => Ok(96),
        0xcccb => Ok(288),
        0xccd1 => Ok(384),
        _ => Err(data_failure(
            Some(current.index),
            "flight observed caption hold",
        )),
    }?;
    end.checked_sub(word(current, 0x1b71)?)
        .ok_or_else(|| data_failure(Some(current.index), "flight observed caption age"))
}

fn expected_counter(current: &FrameRecord, stage: Stage) -> Result<Counter, Outcome> {
    Ok(match stage {
        Stage::Revealing => Counter::Reveal {
            wait: match word(current, 0x0725)? {
                0 => RevealWait::NoWait,
                count => RevealWait::Wait(count),
            },
            beat: word(current, 0x1a51)? & 3,
        },
        Stage::Caption => Counter::CaptionAge(caption_age(current)?),
        Stage::Still => Counter::StillHold(word(current, 0x1a49)?),
        Stage::Pending
        | Stage::Rightward
        | Stage::Banking
        | Stage::Leftward
        | Stage::Sliding
        | Stage::Leaving
        | Stage::Complete => Counter::Idle,
    })
}

fn observed_view(current: &FrameRecord) -> Result<CinematicView, Outcome> {
    match byte(current, 0x0055)? {
        1 => Ok(CinematicView::MosaicPage),
        _ => Ok(match byte(current, 0x0069)? {
            17 => CinematicView::ShipWithSprites,
            _ => CinematicView::SpritesOnly,
        }),
    }
}

fn observed_motion(
    current: &FrameRecord,
    motion: &MotionObservation,
) -> Result<Observation, Outcome> {
    let &MotionObservation {
        offset,
        native_picture,
        field,
        ..
    } = motion;
    let at = match word(current, 0x1a5dusize.saturating_add(offset))? {
        0 => Ok(None),
        picture if picture == native_picture => words_at(
            current,
            [0x1a7dusize, 0x1add, 0x1a9d, 0x1afd, 0x1b7d].map(|base| base.saturating_add(offset)),
        )
        .map(Some),
        _ => Err(data_failure(
            Some(current.index),
            "flight observed sprite picture",
        )),
    }?;
    Ok(packed(
        field,
        &at.into_iter().flatten().collect::<Vec<u16>>(),
    ))
}

#[derive(Clone, Copy)]
enum FlightTurn {
    Held,
    Setup,
    Advance,
}

fn expected_outputs(
    previous: &FrameRecord,
    current: &FrameRecord,
    turn: FlightTurn,
) -> Result<Vec<Observation>, Outcome> {
    let request = expected_request(previous, current, turn)?;
    Ok(Vec::from([Observation::encoded(
        "zebes.request",
        &request,
    )?]))
}

fn expected_request(
    previous: &FrameRecord,
    current: &FrameRecord,
    turn: FlightTurn,
) -> Result<Request, Outcome> {
    if matches!(turn, FlightTurn::Setup)
        && effect_slot(current, 0xe1a8)?.is_some()
        && effect_slot(previous, 0xe1b8)?.is_some()
    {
        Ok(Request::ReplaceActive)
    } else {
        caption_request(previous, current)
    }
}

fn caption_request(previous: &FrameRecord, current: &FrameRecord) -> Result<Request, Outcome> {
    match effect_slot(current, 0xe1b0)? {
        Some(_) => match effect_slot(previous, 0xe1b0)? {
            None => Ok(Request::CaptionBrightens),
            Some(_) => dims_request(previous, current),
        },
        None => dims_request(previous, current),
    }
}

fn dims_request(previous: &FrameRecord, current: &FrameRecord) -> Result<Request, Outcome> {
    match effect_slot(current, 0xe1b4)? {
        Some(_) => match effect_slot(previous, 0xe1b4)? {
            None => Ok(Request::CaptionDims),
            Some(_) => handoff_request(previous, current),
        },
        None => handoff_request(previous, current),
    }
}

fn handoff_request(previous: &FrameRecord, current: &FrameRecord) -> Result<Request, Outcome> {
    if word(current, GAME_FLOW)? == LOADING_FLOW && word(previous, GAME_FLOW)? != LOADING_FLOW {
        Ok(Request::Handoff)
    } else {
        Ok(Request::None)
    }
}

fn effect_slot(record: &FrameRecord, id: u16) -> Result<Option<usize>, Outcome> {
    (0x1e7d..0x1e8d)
        .step_by(2)
        .map(|address| effect_at(record, address, id))
        .find_map(Result::transpose)
        .transpose()
}

fn effect_at(record: &FrameRecord, address: usize, id: u16) -> Result<Option<usize>, Outcome> {
    if word(record, address)? == id {
        Ok(Some(address))
    } else {
        Ok(None)
    }
}

fn words_at<const N: usize>(record: &FrameRecord, at: [usize; N]) -> Result<Vec<u16>, Outcome> {
    at.into_iter().map(|index| word(record, index)).collect()
}

pub(crate) fn play_cut(
    production: &mut Production,
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let output = advance(production, cadence(current), cut)?;
    let Some(escape_departure::Output::Zebes(zebes)) = output.escape() else {
        return Err(data_failure(Some(cut), "flight production scope"));
    };
    super::compared(
        cut,
        &expected(previous, current)?.fields,
        &actual(production, zebes)?,
    )?;
    let video = production
        .video()
        .ok_or_else(|| data_failure(Some(cut), "flight picture"))?;
    super::played::cinematic::zebes(current, video, cut)
}

#[cfg(test)]
pub(crate) fn assert_admitted_picture(rom: &std::path::Path, seed: &FrameRecord) {
    let FlightSeed {
        world: state,
        content: mut changed,
    } = seed_state(rom, seed).unwrap();
    let mut live = admit(state, changed.clone(), seed.index).unwrap();
    let finished = live
        .advance(SceneFrame::Zebes(Cut::Finished).into())
        .unwrap();
    let finished_zebes = zebes_output(&finished).expect("Zebes publishes a finished picture");

    let checkpoint = live.save().unwrap();
    let pivot_x = &mut changed.scene.pages.ship_origin.x;
    *pivot_x = pivot_x.wrapping_add(1);
    assert_content_refused(&checkpoint, changed);
    let mut restored = live.restore_from(&checkpoint).unwrap();
    let held = restored
        .advance(SceneFrame::Zebes(Cut::BorrowedLag).into())
        .unwrap();
    let held_zebes = zebes_output(&held).expect("Zebes returns its held picture");
    assert!(
        held_zebes.scene.picture == finished_zebes.scene.picture,
        "the lag cut holds its finished picture"
    );
    assert_eq!(held_zebes.scene.requests, scenes::zebes::Requests::NONE);
    assert!(
        restored.state() == live.state(),
        "the lag cut holds its finished state"
    );
}

#[cfg(test)]
fn zebes_output(output: &ProductionOutputs) -> Option<&Output> {
    match output.escape() {
        Some(escape_departure::Output::Zebes(zebes)) => Some(zebes),
        _ => None,
    }
}

#[cfg(test)]
fn assert_content_refused(
    checkpoint: &game::production::SavedProduction,
    changed: data::assets::zebes::Zebes,
) {
    assert_eq!(
        Production::restore(
            checkpoint,
            game::production::Content {
                scene: Some(SceneContent::Zebes(Box::new(changed))),
                ..game::production::Content::default()
            },
            game::production::Rules::default(),
        )
        .err(),
        Some(game::production::AdmissionFault::ContentChanged)
    );
}
