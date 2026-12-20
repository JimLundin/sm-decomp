use super::{ExpectedCut, Outcome, data_failure, digits, word};
use crate::replay::compare::Observation;
use game::production::{
    Production,
    blackout::{Output, Request, RoomWork},
};
use game::state::video::Oam;
use oracle_record::{Cut, FrameRecord, NmiKind};
use render::light::ScreenLight;
use scenes::blackout::{BlackoutPhase, ShaftStage, TimerActivity, WorkPass};

fn field(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("blackout.{name}"),
        bytes,
    }
}
fn words(values: impl IntoIterator<Item = u16>) -> Vec<u8> {
    values.into_iter().flat_map(u16::to_le_bytes).collect()
}
fn light(value: ScreenLight) -> u16 {
    match value {
        ScreenLight::Blank(_) => 128,
        ScreenLight::Lit(l) => u16::from(l.get()),
    }
}

fn phase_and_wait(phase: BlackoutPhase) -> (u16, u16) {
    match phase {
        BlackoutPhase::Shaft => (0, 0),
        BlackoutPhase::Hold(left) => (1, u16::from(left.get())),
        BlackoutPhase::Fade => (2, 0),
        BlackoutPhase::AwaitBlank => (3, 0),
        BlackoutPhase::Saving(_) => (4, 0),
        BlackoutPhase::Explosion(_) => (5, 0),
        BlackoutPhase::Dispatched(_) => (6, 0),
    }
}

pub(crate) fn check_entry(
    previous: &FrameRecord,
    actual: &scenes::blackout::OrdinaryHudInputs,
    cut: u64,
) -> Result<(), Outcome> {
    let (stock, room) = super::seed::stock_and_room(previous)
        .map_err(|_| data_failure(Some(cut), "Blackout entry stock and room"))?;
    let differs = |field: &str| Outcome::Difference {
        cut,
        field: field.into(),
    };
    if actual.stock != stock {
        return Err(differs("blackout.entry.stock"));
    }
    if actual.room != room {
        return Err(differs("blackout.entry.room"));
    }
    Ok(())
}

pub(crate) fn live_scene(
    r: &FrameRecord,
    (scene, clock): (
        &scenes::blackout::BlackoutState,
        game::production::played::frame::State,
    ),
    video: &game::state::video::Video,
    (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
) -> Result<(), Outcome> {
    let lamp = |raw| {
        if raw & 128 != 0 {
            128
        } else {
            u16::from(raw & 15)
        }
    };
    let display_mirror = super::byte(&r.wram, 0x51)?;
    let prepared_light = lamp(display_mirror);
    let phase = match word(&r.wram, 0x998)? {
        8 => 0,
        32 => 1,
        33 if prepared_light < 128 => 2,
        33 => 3,
        _ => return Err(data_failure(Some(r.index), "live blackout phase")),
    };
    let (carried_phase, wait) = phase_and_wait(scene.phase);
    let display = |registers: &game::state::video::Registers| {
        u16::from(registers.brightness.0) | if registers.is_forced_blank() { 128 } else { 0 }
    };
    for (name, observed, carried) in [
        ("phase", phase, carried_phase),
        ("wait", word(&r.wram, 0xaa0)?, wait),
        ("prepared-light", prepared_light, light(scene.light)),
        (
            "published-light",
            lamp(r.ppu.inidisp),
            light(scene.published.light),
        ),
        ("finished", word(&r.wram, 0x5b6)?, clock.finished_frames),
        (
            "prepared-pass",
            u16::from(matches!(r.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Overrun)),
            u16::from(matches!(scene.pass, WorkPass::Prepared(_))),
        ),
        (
            "video-prepared-light",
            u16::from(display_mirror & 0x8f),
            display(&video.batch.registers),
        ),
        (
            "video-published-light",
            u16::from(r.ppu.inidisp & 0x8f),
            display(&video.committed),
        ),
    ] {
        expected.push(field(name, words([observed])));
        actual.push(field(name, words([carried])));
    }
    expected.push(field("frozen-clock", digits(&r.wram)?.to_le_bytes().into()));
    actual.push(field(
        "frozen-clock",
        scene.timer.time.0.to_le_bytes().into(),
    ));
    Ok(())
}
pub(crate) fn oam_bytes(o: &Oam) -> Vec<u8> {
    o.low
        .iter()
        .flat_map(|e| [e.x, e.y, e.tile, e.attributes])
        .chain(o.high.iter().copied())
        .collect()
}
fn ids(low: &[u8]) -> Vec<u8> {
    low.as_chunks::<4>()
        .0
        .iter()
        .take(17)
        .flat_map(|e| [e[2], e[3]])
        .collect()
}
fn timer_oam(raw: &[u8]) -> Result<Vec<u8>, Outcome> {
    let bad = || data_failure(None, "timer OAM projection");
    let mut bytes = raw.get(..68).ok_or_else(bad)?.to_vec();
    bytes.extend_from_slice(raw.get(512..516).ok_or_else(bad)?);
    bytes.push(raw.get(516).ok_or_else(bad)? & 3);
    Ok(bytes)
}
const COLOUR_BYTES: usize = 2;
const VRAM_BYTES: usize = game::state::video::VRAM_WORDS * COLOUR_BYTES;
const CGRAM_BYTES: usize = render::PALETTE_SLOTS * COLOUR_BYTES;
const OAM_BYTES: usize = game::state::video::OAM_SPRITES * 4 + game::state::video::OAM_HIGH_BYTES;
const LATE_WORDS_BYTES: usize = 4;
const DISPATCH_COLOURS: usize = VRAM_BYTES + CGRAM_BYTES + OAM_BYTES + LATE_WORDS_BYTES;
const SPRITE_SETS_AT: usize = 8 * render::ROW_COLOURS * COLOUR_BYTES;
const SET_BYTES: usize = render::ROW_COLOURS * COLOUR_BYTES;
const SPRITE_SETS: usize = 8;

pub(crate) fn sprite_firsts_unseen(fields: &mut [Observation]) {
    let sprite_firsts = || {
        [VRAM_BYTES, DISPATCH_COLOURS]
            .into_iter()
            .flat_map(|colours| {
                (colours.saturating_add(SPRITE_SETS_AT)..)
                    .step_by(SET_BYTES)
                    .take(SPRITE_SETS)
            })
    };
    for observed in fields
        .iter_mut()
        .filter(|observed| observed.field == super::MEMORY)
    {
        for first in sprite_firsts() {
            clear_colour(&mut observed.bytes, first);
        }
    }
}

fn clear_colour(bytes: &mut [u8], first: usize) {
    if let Some(colour) = bytes.get_mut(first..first.saturating_add(COLOUR_BYTES)) {
        colour.fill(0);
    }
}

fn memory(vram: &[u16], cgram: impl IntoIterator<Item = u16>, oam: &[u8]) -> Vec<u8> {
    let mut data = words(vram.iter().copied().chain(cgram));
    data.extend_from_slice(oam);
    data
}

const fn register_bytes(r: &game::state::video::Registers) -> [u8; 7] {
    [
        r.mode.0,
        r.main_screen.bits.to_le_bytes()[0],
        r.sub_screen.bits.to_le_bytes()[0],
        r.main_window_mask.bits.to_le_bytes()[0],
        r.sub_window_mask.bits.to_le_bytes()[0],
        r.colour_math.select.0,
        r.colour_math.layers.0,
    ]
}

fn recorded_setup(phase: u16, r: &FrameRecord) -> Result<Vec<u8>, Outcome> {
    let mut bytes = if phase >= 4 {
        [0x55, 0x69, 0x6b, 0x6d, 0x6e, 0x70, 0x71]
            .into_iter()
            .map(|at| super::byte(&r.wram, at))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    if phase >= 5 {
        bytes.push(r.ppu.bgmode);
        bytes.extend(r.ppu.screens);
        bytes.extend([r.ppu.cgwsel, r.ppu.cgadsub]);
    }
    Ok(bytes)
}

pub(crate) fn actual(
    prod: &Production,
    out: &Output,
    entry: super::Entry,
) -> Result<Vec<Observation>, Outcome> {
    let state = prod
        .blackout()
        .ok_or_else(|| data_failure(None, "blackout projection"))?;
    let capacity = prod
        .blackout_supplies()
        .ok_or_else(|| data_failure(None, "blackout supplies"))?
        .energy_capacity
        .get();
    let video = prod
        .video()
        .ok_or_else(|| data_failure(None, "blackout video"))?;
    let clock = prod
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "blackout frame clock"))?;
    let o = &state.owners;
    let scene = &o.scene;
    let (phase, wait) = phase_and_wait(scene.phase);
    let regs = &video.committed;
    let prepared = matches!(scene.pass, WorkPass::Prepared(_));
    let mut shape = words([
        phase,
        wait,
        light(scene.light),
        light(scene.published.light),
        if regs.is_forced_blank() {
            128
        } else {
            u16::from(regs.brightness.0)
        },
        clock.finished_frames,
        u16::from(prepared),
        u16::from(scene.shaft == ShaftStage::Rotating),
        u16::from(scene.timer.activity == TimerActivity::Active),
    ]);
    shape.extend(scene.timer.time.0.to_le_bytes());
    if phase >= 4 {
        shape.extend(register_bytes(&video.batch.registers));
    }
    if phase >= 5 {
        shape.extend(register_bytes(regs));
    }
    let play_time = o.run.profile.play_time;
    let room = words([
        u16::from(play_time.frames.get()),
        u16::from(play_time.seconds.get()),
        u16::from(play_time.minutes.get()),
        u16::from(play_time.hours.get()),
        clock.random.number.0,
        o.health.energy.whole.get(),
        capacity,
    ]);
    let raw = oam_bytes(&video.memory.oam);
    let mut drawing = timer_oam(&raw)?;
    drawing.extend(words(scene.published.timer_sprites.iter().map(|p| p.0)));
    if let WorkPass::Prepared(p) = &scene.pass {
        drawing.extend(words(p.timer_sprites.iter().map(|p| p.0)));
    }
    let mut fields = Vec::from([
        field("scene", shape),
        field("room", room),
        field("timer-drawing", drawing),
        field(
            "battery",
            prod.battery()
                .ok_or_else(|| data_failure(None, "blackout cartridge"))?
                .into(),
        ),
        field("requests", requests(out, capacity)?),
    ]);
    if entry == super::Entry::Suspended {
        let mut bytes = memory(
            &video.memory.vram,
            video.memory.cgram.iter().map(|c| c.0),
            &raw,
        );
        bytes.extend(words([
            u16::try_from(video.batch.vram.len())
                .map_err(|_| data_failure(None, "regular room transfer count"))?,
            u16::from(state.platform.is_some()),
        ]));
        if let Some(dispatch) = &out.dispatch {
            bytes.extend(memory(
                &[],
                dispatch.colours.0.iter().map(|c| c.bits()),
                &oam_bytes(&dispatch.oam),
            ));
        }
        fields.push(field("memory", bytes));
    }
    Ok(fields)
}

fn stop_delay(request: &sound::MusicRequest) -> Result<u8, Outcome> {
    let [0, delay] = super::super::music_request::words(request)? else {
        return Err(data_failure(None, "blackout music stop"));
    };
    u8::try_from(delay).map_err(|_| data_failure(None, "blackout music delay"))
}

fn requests(out: &Output, capacity: u16) -> Result<Vec<u8>, Outcome> {
    let mut req = Vec::new();
    for r in &out.requests {
        match r {
            Request::RoomPass(pass) => req.push(match pass.work {
                RoomWork::Ordinary => 13,
                RoomWork::Locked(_) => 2,
            }),
            Request::StandAndLock => req.push(1),
            Request::DisableShaftInterrupts => req.push(3),
            Request::PrepareSpriteOnly => req.push(4),
            Request::CaptureEscapeSave(_) => req.push(5),
            Request::Music(request) => req.extend([6, stop_delay(request)?]),
            Request::Effect(offer) => req.push(match (offer.cue, offer.occasion) {
                (sound::CueId::SamusSilence, sound::EffectOccasion::Usual) => 7,
                (sound::CueId::BackgroundSilence, sound::EffectOccasion::Usual) => 8,
                (sound::CueId::ContactSilence, sound::EffectOccasion::Blackout) => 9,
                _ => return Err(data_failure(None, "unexpected blackout effect")),
            }),
            Request::FinishSaveWrite => req.push(12),
            Request::PrepareStationExplosion(_) => req.push(10),
            Request::DispatchExplosion(_) => req.push(11),
        }
    }
    if let Some(dispatch) = &out.dispatch {
        let run = &dispatch.run;
        req.extend(words([
            run.finished.0,
            dispatch.health.energy.whole.get(),
            capacity,
            u16::from(run.subtitles == scenes::zebes::content::SubtitleChoice::WithJapanese),
        ]));
    }
    Ok(req)
}

pub(crate) fn expected(
    prior: &FrameRecord,
    current: &FrameRecord,
    entry: super::Entry,
) -> Result<ExpectedCut, Outcome> {
    let last = &prior.wram;
    let now = &current.wram;
    let previous_flow = word(last, 0x998)?;
    let flow = word(now, 0x998)?;
    let station = word(now, 0x1f51)? != 0;
    let dispatched = station
        && word(last, 0x1f51)? != 0
        && word(now, 0x5b6)? == word(last, 0x5b6)?.wrapping_add(1);
    let boundary = if dispatched { prior } else { current };
    let ram = &boundary.wram;
    let phase = match (flow, station, dispatched) {
        (8, _, _) => 0,
        (32, _, _) => 1,
        (33, _, _) if super::byte(now, 0x51)? & 128 == 0 => 2,
        (33, _, _) => 3,
        (34, false, _) => 4,
        (34, true, false) => 5,
        (34, true, true) => 6,
        _ => return Err(data_failure(Some(current.index), "escape phase")),
    };
    let prepared = matches!(current.cut,Cut::NmiReturn(nmi) if nmi.kind==NmiKind::Overrun);
    let lamp = |l: u8| if l & 128 != 0 { 128 } else { u16::from(l & 15) };
    let mut shape = words([
        phase,
        word(ram, 0xaa0)?,
        lamp(super::byte(ram, 0x51)?),
        lamp(boundary.ppu.inidisp),
        lamp(boundary.ppu.inidisp),
        word(ram, 0x5b6)?,
        u16::from(prepared),
        u16::from(word(ram, 0x93f)? & 0x8000 != 0),
        u16::from(word(ram, 0x943)? != 0),
    ]);
    shape.extend(digits(ram)?.to_le_bytes());
    shape.extend(recorded_setup(phase, boundary)?);
    let room = words([
        word(ram, 0x9da)?,
        word(ram, 0x9dc)?,
        word(ram, 0x9de)?,
        word(ram, 0x9e0)?,
        word(ram, 0x5e5)?,
        word(ram, 0x9c2)?,
        word(ram, 0x9c4)?,
    ]);
    let mut drawing = timer_oam(&boundary.oam)?;
    drawing.extend(ids(&boundary.oam));
    if prepared {
        drawing.extend(ids(crate::source::OAM_LOW_TABLE
            .read(ram)
            .map_err(|_| data_failure(None, "prepared timer entries"))?));
    }
    let req = if dispatched {
        let mut r = Vec::from([11]);
        r.extend(words([
            word(last, 0x5b6)?,
            word(last, 0x9c2)?,
            word(last, 0x9c4)?,
            u16::from(word(last, 0x9e2)? != 0),
        ]));
        r
    } else if station {
        let mut r = Vec::from([12]);
        r.extend(audio(last, now, current.index)?);
        r
    } else if flow == 34 && previous_flow == 33 {
        Vec::from([3, 4, 5])
    } else if previous_flow == 8 && flow == 32 {
        Vec::from([13, 1])
    } else if matches!(previous_flow, 32 | 33) {
        Vec::from([2])
    } else {
        Vec::new()
    };
    let mut fields = Vec::from([
        field("scene", shape),
        field("room", room),
        field("timer-drawing", drawing),
        field("battery", boundary.sram.to_vec()),
        field("requests", req),
    ]);
    if entry == super::Entry::Suspended {
        let mut bytes = memory(
            &boundary.vram,
            boundary.cgram.iter().copied(),
            &boundary.oam,
        );
        bytes.extend(words([word(ram, 0x330)? / 7, word(ram, 0x334)? / 9]));
        if dispatched {
            bytes.extend(memory(&[], boundary.cgram.iter().copied(), &boundary.oam));
        }
        fields.push(field("memory", bytes));
    }
    Ok(ExpectedCut {
        semantics: fields.iter().take(2).cloned().collect(),
        semantic_count: 2,
        output_count: fields.len().saturating_sub(2),
        replies: 0,
        fields,
    })
}

fn audio(last: &[u8], now: &[u8], cut: u64) -> Result<Vec<u8>, Outcome> {
    let requests = super::super::music_request::queued_since(last, now)?;
    let [[0, delay]] = requests.as_slice() else {
        return Err(data_failure(Some(cut), "station music queue"));
    };
    let mut r = Vec::from([
        6,
        u8::try_from(*delay).map_err(|_| data_failure(Some(cut), "station music delay"))?,
    ]);
    for (cursor, base, cue, intent) in [
        (0x646, 0x656_usize, 2, 7),
        (0x647, 0x666, 113, 8),
        (0x648, 0x676, 1, 9),
    ] {
        if super::byte(now, cursor)? != (super::byte(last, cursor)?.wrapping_add(1) & 15)
            || super::byte(
                now,
                base.saturating_add(usize::from(super::byte(last, cursor)?)),
            )? != cue
        {
            return Err(data_failure(Some(cut), "station silence queue"));
        }
        r.push(intent);
    }
    r.push(10);
    Ok(r)
}

#[test]
fn shaft_comparison_hides_only_the_first_colour_of_each_sprite_row() {
    let vram = vec![0x1111; game::state::video::VRAM_WORDS];
    let colours = [0x2222; render::PALETTE_SLOTS];
    let oam = vec![0x33; OAM_BYTES];
    let mut raw = memory(&vram, colours, &oam);
    raw.extend(words([7, 9]));
    let dispatched = [0x4444; render::PALETTE_SLOTS];
    raw.extend(memory(&[], dispatched, &oam));
    let mut observations = [field("memory", raw.clone()), field("room", raw.clone())];
    sprite_firsts_unseen(&mut observations);

    let mut expected = raw.clone();
    for (start, value) in [(VRAM_BYTES, 0x22), (DISPATCH_COLOURS, 0x44)] {
        let palette = start..start + CGRAM_BYTES;
        assert!(raw[palette.clone()].iter().all(|&byte| byte == value));
        let (rows, rest) = expected[palette].as_chunks_mut::<SET_BYTES>();
        assert_eq!(rest, []);
        for row in rows.iter_mut().skip(8) {
            row[..COLOUR_BYTES].fill(0);
        }
    }
    assert_eq!(observations[0].bytes, expected);
    assert_eq!(observations[1].bytes, raw);
}
