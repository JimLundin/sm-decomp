use super::compare::{Observation, encode};
use super::index::{Borrowed, Case};
use super::played::{explosion, open_rows, platform::is_finished, rows::Rows};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader,
};
use super::result::Outcome;
use super::{Sources, data_failure, production_failure};
use data::map::MapCells;
use flow::modes::OpeningMusicState;
use game::production::escape_departure;

use game::production::played::landing_site::{
    Area, AreaMaps, Entrance, ExploredMap, LoadPhase, Placement, Run, ShadowTilemaps, State, Work,
};
use game::production::played::zebes::Flow;
use game::production::{Production, SceneContent, SceneFrame};
use rooms::landing_load::{Bytes, MapAvailability, Upload, UploadContent, UploadDestination};

use game::state::video::Oam;
use oracle_record::{Cut, FrameRecord};
use shared_random::{RandomNumber, RandomSequence};
use types::NamedStart;

pub(crate) fn placement(record: &FrameRecord) -> Result<RecordedRoom, Outcome> {
    let room = word(record, 0x079b)?;
    let camera = [word(record, 0x0911)?, word(record, 0x0915)?];
    let samus = [word(record, 0x0af6)?, word(record, 0x0afa)?];
    let bad = || data_failure(Some(record.index), "departure room placement");
    let room_id =
        import::world::id(import::room::RoomKey::from_room_pointer(room)).ok_or_else(bad)?;
    Ok(RecordedRoom {
        placement: Placement {
            room: room_id,
            camera,
            samus,
        },
        entry_door: entry_door(record)?,
    })
}

pub(crate) fn entry_door(record: &FrameRecord) -> Result<Option<types::DoorwayId>, Outcome> {
    let pointer = word(record, 0x078d)?;
    if pointer == 0 {
        Ok(None)
    } else {
        import::world::doorway(import::rom::RomAddress::new(0x83, pointer))
            .map(Some)
            .ok_or_else(|| data_failure(Some(record.index), "departure entry door"))
    }
}

const SHADOW_WORDS: usize = 1024;
const LANDING_ENTRANCE: u16 = 0x12;
const COLOUR_QUEUE: [usize; 3] = [0x74, 0x75, 0x76];
const UPLOAD_BYTES: u16 = 0x4000;

pub(crate) fn opening_work(record: &FrameRecord) -> Result<Bytes, Outcome> {
    let [_, _, _, _, _, low, high, ..] = record.ppu.dma[1];
    let remaining = u16::from_le_bytes([low, high]);
    if !matches!(record.cut, Cut::VblankWithoutNmi)
        || record.cpu.k != 0x82
        || record.cpu.pc != 0x8327
        || !(1..UPLOAD_BYTES).contains(&remaining)
    {
        Err(data_failure(
            Some(record.index),
            "interrupted Landing Site load",
        ))
    } else {
        Ok(Bytes(u32::from(UPLOAD_BYTES.saturating_sub(remaining))))
    }
}

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let window = case.cache_window()?;
    let &first = window.cuts.start();
    let lock = super::read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, &window.row)?;
    let CarriedFlight { world, last } = carry_flight(sources, &mut rows, window.origin)?;
    let graphics = super::cartridge::load(&sources.rom)?
        .ceres
        .graphics
        .standard;
    let arrival = rows.successor(first, &last)?;
    let accepted = opening_work(&arrival)?;
    let inputs = std::iter::once(Work::Open(accepted))
        .chain(
            window
                .cuts
                .clone()
                .skip(1)
                .map(|_| Work::Transfer(Bytes(2))),
        )
        .collect();
    let observations = landing_observations(&arrival, accepted, window.cuts.clone())?;
    let production = Production::admit_scene_state(
        world,
        SceneContent::LandingSite(Box::new(graphics)),
        game::production::Rules::default(),
    )
    .map_err(|_| data_failure(Some(window.origin), "landing production admission"))?;
    Ok(AdmittedCase {
        production,
        inputs: InputReader::LandingSite(CutTape::new(first, inputs)),
        expected: ExpectedReader::RecordedCuts(CutTape::new(first, observations)),
        actual: ActualReader::LandingSite,
        schedule: window.cuts.collect(),
    })
}

fn landing_observations(
    arrival: &FrameRecord,
    accepted: Bytes,
    cuts: std::ops::RangeInclusive<u64>,
) -> Result<Vec<ExpectedCut>, Outcome> {
    let &first = cuts.start();
    std::iter::once(Ok(accepted))
        .chain(cuts.skip(1).map(|cut| work_span(accepted, first, cut)))
        .map(|span| span.and_then(|total| expected(arrival, total)))
        .collect()
}

fn work_span(Bytes(accepted): Bytes, first: u64, cut: u64) -> Result<Bytes, Outcome> {
    u32::try_from(cut.saturating_sub(first))
        .ok()
        .and_then(|step| step.checked_mul(2))
        .and_then(|transferred| accepted.checked_add(transferred))
        .map(Bytes)
        .ok_or_else(|| data_failure(Some(cut), "landing work span"))
}

struct FlightOrigin {
    cut: u64,
    record: FrameRecord,
    crateria: ExploredMap,
}

fn flight_origin(rows: &mut Rows, departure: u64) -> Result<FlightOrigin, Outcome> {
    let start = OriginSearch::Searching {
        previous: rows.record(0)?,
        crateria: None,
    };
    match (1..=departure).try_fold(start, |search, cut| search.step(rows, cut))? {
        OriginSearch::Found(origin) => Ok(origin),
        OriginSearch::Searching { .. } => Err(data_failure(
            Some(departure),
            "landing station-to-flight handoff",
        )),
    }
}

enum OriginSearch {
    Searching {
        previous: FrameRecord,
        crateria: Option<ExploredMap>,
    },
    Found(FlightOrigin),
}

impl OriginSearch {
    fn step(self, rows: &mut Rows, cut: u64) -> Result<Self, Outcome> {
        match self {
            Self::Searching { previous, crateria } => {
                search_cut(rows, cut, &previous, crateria.as_ref())
            }
            found @ Self::Found(_) => Ok(found),
        }
    }
}

fn search_cut(
    rows: &mut Rows,
    cut: u64,
    previous: &FrameRecord,
    crateria: Option<&ExploredMap>,
) -> Result<OriginSearch, Outcome> {
    let shaft_map = if super::blackout::elevator_room(previous)? == super::blackout::Room::Elevator
        && explosion::shaft::starts(previous)?.is_some()
    {
        Some(map(previous, 0xcd52, 0xd908)?)
    } else {
        crateria.copied()
    };
    let current = rows.successor(cut, previous)?;
    if super::zebes::entry(&current)? == super::zebes::Entry::BlankHandoff
        && super::zebes::entry(previous)? == super::zebes::Entry::Elsewhere
    {
        let region = shaft_map.ok_or_else(|| data_failure(Some(cut), "landing prior shaft map"))?;
        Ok(OriginSearch::Found(FlightOrigin {
            cut,
            record: current,
            crateria: region,
        }))
    } else {
        Ok(OriginSearch::Searching {
            previous: current,
            crateria: shaft_map,
        })
    }
}

struct CarriedFlight {
    world: game::State<OpeningMusicState>,
    last: FrameRecord,
}

struct CarriedZebes {
    production: Production,
    random: RandomSequence,
    last: FrameRecord,
}

fn carry_zebes(
    sources: &Sources,
    rows: &mut Rows,
    cuts: std::ops::RangeInclusive<u64>,
    seed: FrameRecord,
) -> Result<CarriedZebes, Outcome> {
    let random = RandomSequence {
        number: RandomNumber(word(&seed, 0x05e5)?),
    };
    let production = super::zebes::admit_seed(&sources.rom, &seed)?;
    cuts.into_iter().try_fold(
        CarriedZebes {
            production,
            random,
            last: seed,
        },
        |carried, cut| carried.advance(rows, cut),
    )
}

impl CarriedZebes {
    fn advance(mut self, rows: &mut Rows, cut: u64) -> Result<Self, Outcome> {
        let current = rows.successor(cut, &self.last)?;
        if is_finished(&self.last) {
            let _ = shared_random::advance_random(&mut self.random);
        }
        let output = self
            .production
            .advance(SceneFrame::Zebes(super::zebes::cadence(&current)).into())
            .map_err(|fault| production_failure(cut, fault))?;
        zebes_scope(&output, cut)?;
        carried_random(self.random, &current, cut)?;
        Ok(Self {
            production: self.production,
            random: self.random,
            last: current,
        })
    }
}

fn zebes_scope(output: &game::production::Bus, cut: u64) -> Result<(), Outcome> {
    match output.escape() {
        Some(escape_departure::Output::Zebes(_)) => Ok(()),
        _ => Err(data_failure(Some(cut), "landing preceding flight scope")),
    }
}

fn carried_random(random: RandomSequence, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    if random.number == RandomNumber(word(current, 0x05e5)?) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "landing.carried.random".to_owned(),
        })
    }
}

fn loading_landing(flow: Flow, departure: u64) -> Result<(), Outcome> {
    if flow == Flow::Loading(NamedStart::LandingSite) {
        Ok(())
    } else {
        Err(data_failure(Some(departure), "landing pending departure"))
    }
}

fn carry_flight(
    sources: &Sources,
    rows: &mut Rows,
    departure: u64,
) -> Result<CarriedFlight, Outcome> {
    let FlightOrigin {
        cut: seed,
        record,
        crateria,
    } = flight_origin(rows, departure)?;
    let CarriedZebes {
        production,
        random,
        last,
    } = carry_zebes(sources, rows, seed.saturating_add(1)..=departure, record)?;
    let missing = || data_failure(Some(departure), "landing departure production scope");
    let Some(state) = production.zebes() else {
        return Err(missing());
    };
    let run = landing_run(state, &last, &crateria, departure)?;
    let carried_clock = production.frame_clock().ok_or_else(missing)?;
    let clock = game::production::played::frame::State {
        random,
        ..carried_clock
    };
    Ok(CarriedFlight {
        world: game::State {
            mode: Some(game::ModeState::Escape(Box::new(
                escape_departure::State::LandingSite(Box::new(run)),
            ))),
            video: production
                .video()
                .cloned()
                .map(Box::new)
                .map(game::VideoState::Platform),
            frame_clock: Some(clock),
            progress: production.progress().cloned(),
            ..game::State::default()
        },
        last,
    })
}

fn landing_run(
    state: &game::production::played::zebes::State,
    last: &FrameRecord,
    &crateria: &ExploredMap,
    departure: u64,
) -> Result<Run, Outcome> {
    loading_landing(state.flow, departure)?;
    let current_area = Area::try_from(byte(last, 0x079f)?)
        .map_err(|_| data_failure(Some(departure), "landing departure area"))?;
    let RecordedRoom {
        placement,
        entry_door,
    } = placement(last)?;
    Ok(Run {
        flow: state.flow,
        health: state.health,
        previous_entrance: word(last, 0x078b)?,
        placement,
        entry_door,
        loader: State::new(
            current_area,
            AreaMaps {
                active: map(last, 0x07f7, 0x0789)?,
                crateria,
            },
            ShadowTilemaps {
                bg1: tilemap(last, 0x4000)?,
                bg2: tilemap(last, 0x3000)?,
            },
        ),
    })
}

fn bytes(record: &FrameRecord, address: usize, length: usize) -> Result<&[u8], Outcome> {
    record
        .wram
        .get(address..address.saturating_add(length))
        .ok_or_else(|| data_failure(Some(record.index), "landing WRAM span"))
}

fn byte(record: &FrameRecord, address: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(address)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "landing WRAM byte"))
}

pub(crate) fn queued_colour(record: &FrameRecord) -> Result<[u8; 3], Outcome> {
    let [red, green, blue] = COLOUR_QUEUE;
    Ok([
        byte(record, red)?,
        byte(record, green)?,
        byte(record, blue)?,
    ])
}

fn word(record: &FrameRecord, address: usize) -> Result<u16, Outcome> {
    let &[low, high] = bytes(record, address, 2)?
        .first_chunk()
        .ok_or_else(|| data_failure(Some(record.index), "landing WRAM word"))?;
    Ok(u16::from_le_bytes([low, high]))
}

fn map_cells(record: &FrameRecord, cells: usize) -> Result<MapCells, Outcome> {
    let bitmap = bytes(record, cells, 256)?
        .first_chunk()
        .ok_or_else(|| data_failure(Some(record.index), "landing explored map"))?;
    Ok(MapCells::from_bitmap(bitmap))
}

fn map(record: &FrameRecord, cells: usize, flag: usize) -> Result<ExploredMap, Outcome> {
    Ok(ExploredMap {
        cells: map_cells(record, cells)?,
        available: if byte(record, flag)? == 0 {
            MapAvailability::Unmapped
        } else {
            MapAvailability::Mapped
        },
    })
}

fn tilemap(record: &FrameRecord, address: usize) -> Result<Vec<u16>, Outcome> {
    Ok(bytes(record, address, SHADOW_WORDS.saturating_mul(2))?
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect())
}

pub(crate) fn oam(record: &FrameRecord) -> Result<Oam, Outcome> {
    let (low, high_bytes) = record
        .oam
        .split_at_checked(512)
        .ok_or_else(|| data_failure(Some(record.index), "landing low OAM"))?;
    let high = high_bytes
        .try_into()
        .map_err(|_| data_failure(Some(record.index), "landing high OAM"))?;
    Ok(Oam {
        low: super::sprites::oam_low(low)
            .ok_or_else(|| data_failure(Some(record.index), "landing low OAM"))?,
        high,
    })
}

fn values(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: field.to_owned(),
        bytes,
    }
}

fn tilemaps(bg2: &[u16], bg1: &[u16]) -> Observation {
    values(
        "landing.tilemaps",
        bg2.iter()
            .chain(bg1)
            .copied()
            .flat_map(u16::to_le_bytes)
            .collect(),
    )
}

#[derive(serde::Serialize)]
enum RecordedValue<T, Raw> {
    Known(T),
    Unrecognized(Raw),
}

fn append_map(
    mut bytes: Vec<u8>,
    cells: &MapCells,
    availability: &RecordedValue<MapAvailability, u8>,
) -> Result<Vec<u8>, Outcome> {
    bytes.extend(cells.to_bitmap());
    bytes.extend(encode("landing.map", availability)?);
    Ok(bytes)
}

fn played_map_bytes(maps: &AreaMaps) -> Result<Vec<u8>, Outcome> {
    let active = append_map(
        Vec::new(),
        &maps.active.cells,
        &RecordedValue::Known(maps.active.available),
    )?;
    append_map(
        active,
        &maps.crateria.cells,
        &RecordedValue::Known(maps.crateria.available),
    )
}

fn recorded_map_bytes(arrival: &FrameRecord) -> Result<Vec<u8>, Outcome> {
    let active = map_cells(arrival, 0x07f7)?;
    let active_availability = map_availability(arrival, 0x0789)?;
    let crateria = map_cells(arrival, 0xcd52)?;
    let crateria_availability = map_availability(arrival, 0xd908)?;
    let bytes = append_map(Vec::new(), &active, &active_availability)?;
    append_map(bytes, &crateria, &crateria_availability)
}

fn map_availability(
    record: &FrameRecord,
    flag: usize,
) -> Result<RecordedValue<MapAvailability, u8>, Outcome> {
    Ok(match byte(record, flag)? {
        0 => RecordedValue::Known(MapAvailability::Unmapped),
        1 => RecordedValue::Known(MapAvailability::Mapped),
        value => RecordedValue::Unrecognized(value),
    })
}

#[derive(serde::Serialize)]
enum ObservedEntrance {
    LandingSite,
    Other(u16),
}

impl ObservedEntrance {
    const fn recorded(word: u16) -> Self {
        match word {
            LANDING_ENTRANCE => Self::LandingSite,
            other => Self::Other(other),
        }
    }
}

#[derive(serde::Serialize)]
pub(crate) struct RecordedRoom {
    pub(crate) placement: Placement,
    pub(crate) entry_door: Option<types::DoorwayId>,
}

#[derive(serde::Serialize)]
struct CarriedReading {
    flow: RecordedValue<Flow, [u16; 2]>,
    finished_frames: u16,
    energy: u16,
    capacity: u16,
    area: RecordedValue<Area, u16>,
    entrance: ObservedEntrance,
    room: RecordedRoom,
}

impl CarriedReading {
    fn played(
        run: &Run,
        clock: game::production::played::frame::State,
        progress: &session::progress::Progress,
    ) -> Self {
        let loader = &run.loader;
        Self {
            flow: RecordedValue::Known(run.flow),
            finished_frames: clock.finished_frames,
            energy: run.health.energy.whole.get(),
            capacity: progress.inventory.supplies.energy_capacity.get(),
            area: RecordedValue::Known(loader.area()),
            entrance: match loader.entrance() {
                Entrance::Carried => ObservedEntrance::recorded(run.previous_entrance),
                Entrance::LandingSite => ObservedEntrance::LandingSite,
            },
            room: RecordedRoom {
                placement: run.placement,
                entry_door: run.entry_door,
            },
        }
    }

    fn recorded(record: &FrameRecord) -> Result<Self, Outcome> {
        let flow = word(record, 0x0998)?;
        let target = word(record, 0xd914)?;
        let finished_frames = word(record, 0x05b6)?;
        let energy = word(record, 0x09c2)?;
        let capacity = word(record, 0x09c4)?;
        let area = word(record, 0x079f)?;
        let entrance = word(record, 0x078b)?;
        let area_index = match u8::try_from(area)
            .ok()
            .and_then(|value| Area::try_from(value).ok())
        {
            Some(known) => RecordedValue::Known(known),
            None => RecordedValue::Unrecognized(area),
        };
        let destination = super::zebes::destination(target);
        Ok(Self {
            flow: match (flow, destination) {
                (0x22, Some(start)) => RecordedValue::Known(Flow::Flight(start)),
                (6, Some(start)) => RecordedValue::Known(Flow::Loading(start)),
                _ => RecordedValue::Unrecognized([flow, target]),
            },
            finished_frames,
            energy,
            capacity,
            area: area_index,
            entrance: ObservedEntrance::recorded(entrance),
            room: placement(record)?,
        })
    }
}

fn payload(semantics: Vec<Observation>, outputs: Vec<Observation>) -> ExpectedCut {
    let output_count = outputs.len();
    let semantic_count = semantics.len();
    let mut fields = semantics.clone();
    fields.extend(outputs);
    ExpectedCut {
        fields,
        semantics,
        semantic_count,
        output_count,
        replies: 0,
    }
}

pub(crate) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let missing = || data_failure(None, "landing selected scope");
    let Some(run) = production.landing_site() else {
        return Err(missing());
    };
    let clock = production.frame_clock().ok_or_else(missing)?;
    let progress = production.progress().ok_or_else(missing)?;
    let loader = &run.loader;
    let maps = loader
        .maps()
        .ok_or_else(|| data_failure(None, "landing active map"))?;
    let shadow = loader.shadow();
    let video = production
        .video()
        .ok_or_else(|| data_failure(None, "landing video"))?;
    if run.flow.destination() == NamedStart::Elsewhere {
        Err(data_failure(None, "a destination without a word"))
    } else {
        let RandomNumber(random) = clock.random.number;
        Ok(Vec::from([
            Observation::quantity("landing.random", i64::from(random)),
            Observation::unframed(
                "landing.carried",
                &CarriedReading::played(run, clock, progress),
            )?,
            values("landing.map", played_map_bytes(&maps)?),
            upload(loader.phase())?,
            light(&video.committed),
            tilemaps(&shadow.bg2, &shadow.bg1),
        ]))
    }
}

pub(crate) fn light(registers: &game::state::video::Registers) -> Observation {
    let game::state::video::Brightness(level) = registers.brightness;
    let brightness = if registers.is_forced_blank() {
        0
    } else {
        level
    };
    Observation::quantity("landing.light", i64::from(brightness))
}

#[derive(serde::Serialize)]
enum PipelineReading {
    Pending,
    Sprites(Upload),
    Ready,
}

impl PipelineReading {
    fn observation(self) -> Result<Observation, Outcome> {
        Observation::unframed("landing.pipeline", &self)
    }
}

pub(crate) fn upload(phase: LoadPhase) -> Result<Observation, Outcome> {
    match phase {
        LoadPhase::Pending => PipelineReading::Pending,
        LoadPhase::Sprites(progress) => PipelineReading::Sprites(progress.upload()),
        LoadPhase::Ready => PipelineReading::Ready,
    }
    .observation()
}

pub(crate) fn observed_work(accepted: Bytes) -> Result<Observation, Outcome> {
    let length = Bytes(u32::from(UPLOAD_BYTES));
    if accepted > length {
        Err(data_failure(None, "landing sprite transfer length"))
    } else {
        PipelineReading::Sprites(Upload {
            content: UploadContent::SpriteGraphics,
            destination: UploadDestination::SpritePage,
            length,
            accepted,
        })
        .observation()
    }
}

fn expected(arrival: &FrameRecord, accepted: Bytes) -> Result<ExpectedCut, Outcome> {
    let state = Vec::from([
        Observation::quantity("landing.random", i64::from(word(arrival, 0x05e5)?)),
        Observation::unframed("landing.carried", &CarriedReading::recorded(arrival)?)?,
        values("landing.map", recorded_map_bytes(arrival)?),
        observed_work(accepted)?,
    ]);
    Ok(payload(
        state,
        Vec::from([
            light(&crate::ppu::registers(&arrival.ppu)),
            tilemaps(&tilemap(arrival, 0x3000)?, &tilemap(arrival, 0x4000)?),
        ]),
    ))
}
