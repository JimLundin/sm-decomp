use super::compare::{Observation, encode};
use super::index::Case;
use super::played::{explosion, open_rows, platform::finished, rows::Rows};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader,
};
use super::result::Outcome;
use super::{Sources, data_failure, production_failure};
use data::dma::BusAddress;
use data::map::MapCells;
use game::exact::direct_dma::TransferPosition;
use game::production::escape_departure::Output as EscapeOutput;
use game::production::escape_departure::State as Escape;
use game::production::played::landing_site::{
    Area, AreaMaps, Entrance, ExploredMap, Phase, Placement, Run, ShadowTilemaps, State,
    VideoControl, Work,
};
use game::production::played::zebes::Flow;
use game::production::{Production, SceneContent, SceneFrame};

use game::state::video::{
    BBusRegister, ColourWrite, DmaChannel, DmaControl, NmiBatch, Oam, OamEntry, Registers,
    VideoMemory, VramWord,
};
use import::rom::{Lorom, RomAddress};
use oracle_record::{Cut, FrameRecord};
use render::budget::SlotsUsed;
use shared_random::{RandomNumber, RandomSequence};
use types::NamedStart;

pub(crate) fn placement(
    record: &FrameRecord,
) -> Result<(Placement, Option<types::DoorwayId>), Outcome> {
    let [room, door, camera_x, camera_y, samus_x, samus_y] = words(record, ROOM)?;
    let bad = || data_failure(Some(record.index), "departure room placement");
    let room = import::world::id(data::room::RoomKey::from_room_pointer(room)).ok_or_else(bad)?;
    let door = match door {
        0 => None,
        pointer => Some(
            import::world::doorway(import::rom::RomAddress::new(0x83, pointer)).ok_or_else(bad)?,
        ),
    };
    Ok((
        Placement {
            room,
            camera: [camera_x, camera_y],
            samus: [samus_x, samus_y],
        },
        door,
    ))
}

pub(crate) fn placement_words(
    place: Placement,
    door: Option<types::DoorwayId>,
) -> Result<[u16; 6], Outcome> {
    let bad = || data_failure(None, "departure room ID");
    let room = import::world::key(place.room)
        .and_then(data::room::RoomKey::room_pointer)
        .ok_or_else(bad)?;
    let door = match door {
        None => 0,
        Some(door) => import::world::doorway_pointer(door).ok_or_else(bad)?,
    };
    let [camera_x, camera_y] = place.camera;
    let [samus_x, samus_y] = place.samus;
    Ok([room, door, camera_x, camera_y, samus_x, samus_y])
}

const SHADOW_WORDS: usize = 1024;
const AFFINE: [usize; 8] = [
    0x198d, 0x198f, 0x00b1, 0x00b3, 0x0078, 0x007a, 0x007c, 0x007e,
];
const ROOM: [usize; 6] = [0x079b, 0x078d, 0x0911, 0x0915, 0x0af6, 0x0afa];
const COLOUR_QUEUE: [usize; 3] = [0x74, 0x75, 0x76];
const MIRRORS: [usize; 10] = [0x51, 0x52, 0x55, 0x57, 0x58, 0x59, 0x5a, 0x5c, 0x5d, 0x5e];

// LEGACY: Keep the stock source for the receipt and continuation checks while they compare
// physical bus positions and ROM bytes.
pub(crate) const OBJECT_SOURCE: BusAddress = BusAddress {
    bank: 0x9a,
    offset: 0xd200,
};
pub(crate) const OBJECT_LENGTH: u16 = 0x4000;

pub(crate) const fn object_address(accepted: u16) -> BusAddress {
    BusAddress {
        offset: OBJECT_SOURCE.offset.wrapping_add(accepted),
        ..OBJECT_SOURCE
    }
}

pub(crate) fn object_rom(rom: Lorom<'_>) -> Result<&[u8], Outcome> {
    rom.read(
        RomAddress::new(OBJECT_SOURCE.bank, OBJECT_SOURCE.offset),
        0x2e00,
    )
    .map_err(|_| data_failure(None, "standard object ROM span"))
}

pub(crate) fn object_position(record: &FrameRecord) -> Result<TransferPosition, Outcome> {
    let channel = channel(record.ppu.dma[1]);
    let accepted = OBJECT_LENGTH
        .checked_sub(channel.count)
        .ok_or_else(|| data_failure(Some(record.index), "landing DMA remaining count"))?;
    let ahead = channel
        .source
        .wrapping_sub(OBJECT_SOURCE.offset)
        .wrapping_sub(accepted);
    if channel.source_bank != OBJECT_SOURCE.bank
        || ahead > 1
        || !matches!(record.cut, Cut::VblankWithoutNmi)
    {
        return Err(data_failure(
            Some(record.index),
            "landing DMA read selection",
        ));
    }
    Ok(if ahead == 1 {
        TransferPosition::ReadSelected(accepted)
    } else {
        TransferPosition::BetweenReads(accepted)
    })
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let window = case.cache_window()?;
    let first = *window.cuts.start();
    let lock = super::read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, window.row)?;
    let (world, last) = carry_flight(sources, &mut rows, window.origin)?;
    let rom = super::cartridge::open(&sources.rom)?;
    let object_rom = object_rom(rom.lorom())?;
    let graphics = super::cartridge::from_rom(&rom)?
        .ceres
        .graphics
        .standard
        .clone();
    let (arrival, accepted) = receiving(&mut rows, first, &last, object_rom.len())?;

    let rom_end = object_rom.len().min(usize::from(OBJECT_LENGTH));
    let remaining = rom_end.saturating_sub(usize::from(accepted));
    let words =
        u64::try_from(remaining / 2).map_err(|_| data_failure(Some(first), "landing ROM span"))?;
    let last_rom_cut = first.saturating_add(words);
    if *window.cuts.end() > last_rom_cut {
        return Err(data_failure(
            Some(last_rom_cut.saturating_add(1)),
            "landing constructed transfer outside ROM",
        ));
    }

    let mut inputs = Vec::from([Work::Open(TransferPosition::ReadSelected(accepted))]);
    let mut progress = accepted;
    for cut in window.cuts.clone().skip(1) {
        progress = progress
            .checked_add(2)
            .ok_or_else(|| data_failure(Some(cut), "landing word progress"))?;
        inputs.push(Work::Transfer(TransferPosition::BetweenReads(progress)));
    }
    let video = world
        .video
        .as_ref()
        .map(game::VideoState::image)
        .ok_or_else(|| data_failure(Some(first), "landing carried video"))?;
    let observations = observations(&video.published, &arrival, object_rom, window.cuts.clone())?;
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

fn flight_origin(
    rows: &mut Rows<'_>,
    departure: u64,
) -> Result<(u64, FrameRecord, ExploredMap), Outcome> {
    let mut previous = rows.record(0)?;
    let mut crateria = None;
    for cut in 1..=departure {
        if super::blackout::elevator_room(&previous)? && explosion::shaft_starts(&previous)? {
            crateria = Some(map(&previous, 0xcd52, 0xd908)?);
        }
        let current = rows.successor(cut, &previous)?;
        if super::zebes::starts(&current)? && !super::zebes::starts(&previous)? {
            let crateria =
                crateria.ok_or_else(|| data_failure(Some(cut), "landing prior shaft map"))?;
            return Ok((cut, current, crateria));
        }
        previous = current;
    }
    Err(data_failure(
        Some(departure),
        "landing station-to-flight handoff",
    ))
}

fn carry_flight(
    sources: &Sources,
    rows: &mut Rows<'_>,
    departure: u64,
) -> Result<(game::State, FrameRecord), Outcome> {
    let (seed, mut last, crateria) = flight_origin(rows, departure)?;
    let mut random = RandomSequence {
        number: RandomNumber(word(&last, 0x05e5)?),
    };
    let mut production = super::zebes::admit_seed(&sources.rom, &last)?;
    for cut in seed.saturating_add(1)..=departure {
        let current = rows.successor(cut, &last)?;
        if finished(&last) {
            shared_random::advance_random(&mut random);
        }
        let output = production
            .advance(SceneFrame::Zebes(super::zebes::cadence(&current)).into())
            .map_err(|fault| production_failure(cut, fault))?;
        if !matches!(output.escape(), Some(EscapeOutput::Zebes(_))) {
            return Err(data_failure(Some(cut), "landing preceding flight scope"));
        }
        if random.number.0 != word(&current, 0x05e5)? {
            return Err(Outcome::Difference {
                cut,
                field: "landing.carried.random".to_owned(),
            });
        }
        last = current;
    }
    let vram = &production
        .video()
        .ok_or_else(|| data_failure(Some(departure), "landing carried flight video"))?
        .memory
        .vram;
    if vram.as_slice() != last.vram.as_ref() {
        return Err(Outcome::Difference {
            cut: departure,
            field: "landing.carried.vram".to_owned(),
        });
    }
    let missing = || data_failure(Some(departure), "landing departure production scope");
    let Some(Escape::Zebes(state)) = production.escape() else {
        return Err(missing());
    };
    if state.flow != Flow::Loading(NamedStart::LandingSite) {
        return Err(data_failure(Some(departure), "landing pending departure"));
    }
    let current_area = Area::try_from(byte(&last, 0x079f)?)
        .map_err(|_| data_failure(Some(departure), "landing departure area"))?;
    let publication = crate::ppu::registers(&last.ppu);
    let (placement, entry_door) = placement(&last)?;
    let run = Run {
        flow: state.flow,
        health: state.health,
        affine: words(&last, AFFINE)?,
        previous_entrance: word(&last, 0x078b)?,
        placement,
        entry_door,
        loader: State::new(
            current_area,
            AreaMaps {
                active: map(&last, 0x07f7, 0x0789)?,
                crateria,
            },
            ShadowTilemaps {
                bg1: tilemap(&last, 0x4000)?,
                bg2: tilemap(&last, 0x3000)?,
            },
        ),
    };
    let video = game::exact::encode::dma::seeded(
        VideoMemory {
            vram: vram.clone(),
            cgram: state.colours.cgram(),
            oam: oam(&last)?,
        },
        publication,
        last.ppu.dma.map(channel),
        NmiBatch {
            registers: publication,
            fixed_colour: queued_colour(&last)?.map(ColourWrite),
            sprites: SlotsUsed(word(&last, 0x0590)?),
            ..NmiBatch::default()
        },
    );
    let world = production.world();
    let mut clock = world.frame_clock.ok_or_else(missing)?;
    clock.random = random;
    Ok((
        game::State {
            mode: Some(game::ModeState::Escape(Box::new(Escape::LandingSite(
                Box::new(run),
            )))),
            video: Some(Box::new(video).into()),
            frame_clock: Some(clock),
            progress: world.progress.clone(),
            ..game::State::default()
        },
        last,
    ))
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

fn words<const N: usize>(record: &FrameRecord, addresses: [usize; N]) -> Result<[u16; N], Outcome> {
    let mut values = [0; N];
    for (value, address) in values.iter_mut().zip(addresses) {
        *value = word(record, address)?;
    }
    Ok(values)
}

fn map(record: &FrameRecord, cells: usize, flag: usize) -> Result<ExploredMap, Outcome> {
    let bitmap = bytes(record, cells, 256)?
        .first_chunk()
        .ok_or_else(|| data_failure(Some(record.index), "landing explored map"))?;
    Ok(ExploredMap {
        cells: MapCells::from_bitmap(bitmap),
        available: (byte(record, flag)? != 0).into(),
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
    let mut result = Oam::default();
    let (low, high) = record
        .oam
        .split_at_checked(512)
        .ok_or_else(|| data_failure(Some(record.index), "landing low OAM"))?;
    if high.len() != result.high.len() {
        return Err(data_failure(Some(record.index), "landing high OAM"));
    }
    for (entry, &[x, y, tile, attributes]) in result.low.iter_mut().zip(low.as_chunks::<4>().0) {
        *entry = OamEntry {
            x,
            y,
            tile,
            attributes,
        };
    }
    result.high.copy_from_slice(high);
    Ok(result)
}

pub(crate) const fn channel(
    [
        control,
        destination,
        s0,
        s1,
        source_bank,
        c0,
        c1,
        indirect_bank,
        t0,
        t1,
        line_counter,
    ]: [u8; 11],
) -> DmaChannel {
    DmaChannel {
        control: DmaControl::from_byte(control),
        destination: BBusRegister::from_byte(destination),
        source: u16::from_le_bytes([s0, s1]),
        source_bank,
        count: u16::from_le_bytes([c0, c1]),
        indirect_bank,
        table: u16::from_le_bytes([t0, t1]),
        line_counter,
    }
}

const fn receiving_phase(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::VblankWithoutNmi) && record.cpu.k == 0x82 && record.cpu.pc == 0x8327
}

fn receiving(
    rows: &mut Rows<'_>,
    cut: u64,
    previous: &FrameRecord,
    rom_bytes: usize,
) -> Result<(FrameRecord, u16), Outcome> {
    let current = rows.successor(cut, previous)?;
    if receiving_phase(&current)
        && let TransferPosition::ReadSelected(accepted) = object_position(&current)?
        && accepted > 0
        && accepted < OBJECT_LENGTH
        && usize::from(accepted) < rom_bytes
    {
        return Ok((current, accepted));
    }
    Err(data_failure(
        Some(cut),
        "landing selected ROM read at the NMI-off loader interval",
    ))
}

fn values(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: field.to_owned(),
        bytes,
    }
}

fn packed(field: &str, words: impl IntoIterator<Item = u16>) -> Observation {
    values(
        field,
        words.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}

fn setup_bytes(registers: &Registers) -> Vec<u8> {
    let [bg1, bg2, bg3, bg4] = registers.tilemaps;
    let [tiles12, tiles34] = registers.tile_bases;
    Vec::from([
        (u8::from(registers.is_forced_blank()) << 7) | registers.brightness.0,
        registers.objects.0,
        registers.mode.0,
        registers.mosaic.0,
        bg1.0,
        bg2.0,
        bg3.0,
        bg4.0,
        tiles12.0,
        tiles34.0,
    ])
}

pub(crate) fn display_mirrors(batch: &NmiBatch, control: VideoControl) -> Vec<u8> {
    let loading = control == VideoControl::Loading;
    setup_bytes(&batch.registers)
        .into_iter()
        .chain([
            u8::from(control.auto_read()),
            u8::from(!loading),
            u8::from(loading),
        ])
        .chain(batch.sprites.0.to_le_bytes())
        .chain(batch.fixed_colour.map(|write| write.0))
        .collect()
}

pub(crate) fn observed_mirrors(record: &FrameRecord) -> Result<Vec<u8>, Outcome> {
    let mut mirrors = MIRRORS
        .into_iter()
        .map(|at| byte(record, at))
        .collect::<Result<Vec<_>, _>>()?;
    mirrors.extend_from_slice(bytes(record, 0x84, 3)?);
    mirrors.extend(word(record, 0x0590)?.to_le_bytes());
    mirrors.extend(queued_colour(record)?);
    Ok(mirrors)
}

pub(crate) const fn io_bytes(channel: DmaChannel) -> [u8; 11] {
    let [s0, s1] = channel.source.to_le_bytes();
    let [c0, c1] = channel.count.to_le_bytes();
    let [t0, t1] = channel.table.to_le_bytes();
    [
        channel.control.to_byte(),
        channel.destination.to_byte(),
        s0,
        s1,
        channel.source_bank,
        c0,
        c1,
        channel.indirect_bank,
        t0,
        t1,
        channel.line_counter,
    ]
}

fn map_bytes(active: &ExploredMap, crateria: &ExploredMap) -> Vec<u8> {
    active
        .cells
        .to_bitmap()
        .into_iter()
        .chain([u8::from(bool::from(active.available))])
        .chain(crateria.cells.to_bitmap())
        .chain([u8::from(bool::from(crateria.available))])
        .collect()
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
    let Some(Escape::LandingSite(run)) = production.escape() else {
        return Err(missing());
    };
    let world = production.world();
    let clock = world.frame_clock.ok_or_else(missing)?;
    let progress = world.progress.as_ref().ok_or_else(missing)?;
    let loader = &run.loader;
    let maps = loader
        .maps()
        .ok_or_else(|| data_failure(None, "landing active map"))?;
    let shadow = loader.shadow();
    let video = production
        .video()
        .ok_or_else(|| data_failure(None, "landing video"))?;
    let entrance = match loader.entrance() {
        Entrance::Carried => run.previous_entrance,
        Entrance::LandingSite => 0x12,
    };
    let flow = super::zebes::flow_word(run.flow);
    let target = super::zebes::destination_word(run.flow.destination())?;
    let phase = match loader.phase() {
        Phase::Pending => Vec::new(),
        Phase::Sprites(t) => encode("landing.pipeline", &t)?,
        Phase::Ready => Vec::from([1]),
    };
    let physical = &video.memory.oam;
    let oam = physical
        .low
        .iter()
        .flat_map(|sprite| [sprite.x, sprite.y, sprite.tile, sprite.attributes])
        .chain(physical.high)
        .collect();
    let place = run.placement;
    Ok(Vec::from([
        Observation::quantity("landing.random", i64::from(clock.random.number.0)),
        packed(
            "landing.carried",
            [
                flow,
                target,
                clock.finished_frames,
                run.health.energy.whole.get(),
                progress.inventory.supplies.energy_capacity.get(),
                u16::from(u8::from(loader.area())),
                entrance,
            ]
            .into_iter()
            .chain(placement_words(place, run.entry_door)?)
            .chain(run.affine),
        ),
        values("landing.map", map_bytes(&maps.active, &maps.crateria)),
        values("landing.pipeline", phase),
        packed("landing.vram", video.memory.vram.iter().copied()),
        packed(
            "landing.cgram",
            video.memory.cgram.iter().map(|colour| colour.0),
        ),
        values("landing.oam", oam),
        Observation::unframed("landing.display.live", &video.committed)?,
        Observation::unframed("landing.display.published", &video.published)?,
        values(
            "landing.display.mirrors",
            display_mirrors(&video.batch, loader.control()),
        ),
        values(
            "landing.dma",
            video.dma().iter().copied().flat_map(io_bytes).collect(),
        ),
        packed(
            "landing.tilemaps",
            shadow.bg2.iter().copied().chain(shadow.bg1.iter().copied()),
        ),
    ]))
}

struct CapturedArrival<'a> {
    published: &'a Registers,
    arrival: &'a FrameRecord,
    object_rom: &'a [u8],
}

#[derive(Clone, Copy)]
enum TransferStage {
    Observed,
    Continued,
}

#[derive(Clone, Copy)]
struct TransferProgress {
    accepted: u16,
    stage: TransferStage,
    cut: u64,
}

fn observations(
    published: &Registers,
    arrival: &FrameRecord,
    object_rom: &[u8],
    cuts: std::ops::RangeInclusive<u64>,
) -> Result<Vec<ExpectedCut>, Outcome> {
    let first = *cuts.start();
    let source = channel(arrival.ppu.dma[1]).source;
    let mut accepted = source
        .wrapping_sub(OBJECT_SOURCE.offset)
        .checked_sub(1)
        .filter(|accepted| *accepted > 0)
        .ok_or_else(|| data_failure(Some(first), "landing observed sprite cursor"))?;
    let mut vram = arrival.vram.to_vec();
    let capture = CapturedArrival {
        published,
        arrival,
        object_rom,
    };
    let mut observed = Vec::from([expected(
        &capture,
        &vram,
        TransferProgress {
            accepted,
            stage: TransferStage::Observed,
            cut: first,
        },
    )?]);
    for cut in cuts.skip(1) {
        let next = accepted
            .checked_add(2)
            .ok_or_else(|| data_failure(Some(cut), "landing constructed word"))?;
        commit_bytes(&mut vram, object_rom, accepted..next, cut)?;
        observed.push(expected(
            &capture,
            &vram,
            TransferProgress {
                accepted: next,
                stage: TransferStage::Continued,
                cut,
            },
        )?);
        accepted = next;
    }
    Ok(observed)
}

fn commit_bytes(
    vram: &mut [u16],
    object_rom: &[u8],
    accepted: std::ops::Range<u16>,
    cut: u64,
) -> Result<(), Outcome> {
    for offset in accepted.start.saturating_sub(1)..accepted.end.saturating_sub(1) {
        let value = object_rom
            .get(usize::from(offset))
            .copied()
            .ok_or_else(|| data_failure(Some(cut), "landing constructed source"))?;
        let slot = vram
            .get_mut(0x6000_usize.saturating_add(usize::from(offset / 2)))
            .ok_or_else(|| data_failure(Some(cut), "landing constructed destination"))?;
        let mut pair = slot.to_le_bytes();
        if let Some(lane) = pair.get_mut(usize::from(offset % 2)) {
            *lane = value;
        }
        *slot = u16::from_le_bytes(pair);
    }
    Ok(())
}

fn expected(
    capture: &CapturedArrival<'_>,
    vram: &[u16],
    progress: TransferProgress,
) -> Result<ExpectedCut, Outcome> {
    use game::exact::direct_dma::{PendingWrite, Transfer};

    let CapturedArrival {
        published,
        arrival,
        object_rom,
    } = *capture;
    let TransferProgress {
        accepted,
        stage,
        cut,
    } = progress;
    let pending = accepted.saturating_sub(1);
    let value = object_rom
        .get(usize::from(pending))
        .copied()
        .ok_or_else(|| data_failure(Some(cut), "landing accepted byte identity"))?;
    let mut dma = arrival.ppu.dma;
    let native = dma
        .get_mut(1)
        .ok_or_else(|| data_failure(Some(cut), "landing observed channel"))?;
    if matches!(stage, TransferStage::Continued) {
        let mut continued = channel(*native);
        continued.source = object_address(accepted).offset;
        continued.count = OBJECT_LENGTH.saturating_sub(accepted);
        *native = io_bytes(continued);
    }
    let transfer = Transfer {
        source: OBJECT_SOURCE,
        destination: VramWord(0x6000),
        length: OBJECT_LENGTH,
        accepted,
        committed: pending,
        pending: Some(PendingWrite {
            offset: pending,
            value,
        }),
        selected: match stage {
            TransferStage::Observed => Some(object_address(accepted)),
            TransferStage::Continued => None,
        },
    };
    let state = Vec::from([
        Observation::quantity("landing.random", i64::from(word(arrival, 0x05e5)?)),
        packed(
            "landing.carried",
            words(
                arrival,
                [0x0998, 0xd914, 0x05b6, 0x09c2, 0x09c4, 0x079f, 0x078b],
            )?
            .into_iter()
            .chain(words(arrival, ROOM)?)
            .chain(words(arrival, AFFINE)?),
        ),
        values(
            "landing.map",
            bytes(arrival, 0x07f7, 256)?
                .iter()
                .copied()
                .chain([byte(arrival, 0x0789)?])
                .chain(bytes(arrival, 0xcd52, 256)?.iter().copied())
                .chain([byte(arrival, 0xd908)?])
                .collect(),
        ),
        Observation::unframed("landing.pipeline", &transfer)?,
    ]);
    Ok(payload(
        state,
        Vec::from([
            packed("landing.vram", vram.iter().copied()),
            packed("landing.cgram", arrival.cgram.iter().copied()),
            values("landing.oam", arrival.oam.to_vec()),
            Observation::unframed("landing.display.live", &crate::ppu::registers(&arrival.ppu))?,
            Observation::unframed("landing.display.published", published)?,
            values("landing.display.mirrors", observed_mirrors(arrival)?),
            values("landing.dma", dma.into_iter().flatten().collect()),
            packed(
                "landing.tilemaps",
                tilemap(arrival, 0x3000)?
                    .into_iter()
                    .chain(tilemap(arrival, 0x4000)?),
            ),
        ]),
    ))
}
