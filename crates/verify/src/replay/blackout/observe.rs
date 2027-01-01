use super::{ExpectedCut, Outcome, data_failure, digits, word};
use crate::replay::compare::{Observation, ObservationLanes, encode};
use crate::replay::light::ObservedLight;
use crate::replay::music_request::QueueEntry;
use crate::replay::sprites::{SpritePicture, oam_bytes};
use game::production::{
    Production,
    blackout::{Output, Request, RoomWork},
};
use game::state::video::{BgMode, ColourMathLayers, ColourMathSelect, Layer, Oam, WindowSettings};
use oracle_record::{Cut, FrameRecord, NmiKind};
use scenes::blackout::{BlackoutPhase, ShaftStage, TimerActivity, WorkPass};
use scenes::zebes::content::SubtitleChoice;

fn field(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("blackout.{name}"),
        bytes,
    }
}
fn words(values: &[u16]) -> Vec<u8> {
    values.iter().copied().flat_map(u16::to_le_bytes).collect()
}
#[derive(Clone, Copy, serde::Serialize)]
enum SceneStage {
    Shaft,
    Hold,
    Fade,
    AwaitBlank,
    Saving,
    Explosion,
    Dispatched,
}

impl SceneStage {
    const fn is_setup_prepared(self) -> bool {
        matches!(self, Self::Saving | Self::Explosion | Self::Dispatched)
    }

    const fn is_setup_published(self) -> bool {
        matches!(self, Self::Explosion | Self::Dispatched)
    }
}

struct PhaseReading {
    stage: SceneStage,
    wait: u16,
}

impl PhaseReading {
    fn carried(phase: BlackoutPhase) -> Self {
        match phase {
            BlackoutPhase::Shaft => Self::immediate(SceneStage::Shaft),
            BlackoutPhase::Hold(left) => Self {
                stage: SceneStage::Hold,
                wait: u16::from(left.get()),
            },
            BlackoutPhase::Fade => Self::immediate(SceneStage::Fade),
            BlackoutPhase::AwaitBlank => Self::immediate(SceneStage::AwaitBlank),
            BlackoutPhase::Saving(_) => Self::immediate(SceneStage::Saving),
            BlackoutPhase::Explosion(_) => Self::immediate(SceneStage::Explosion),
            BlackoutPhase::Dispatched(_) => Self::immediate(SceneStage::Dispatched),
        }
    }

    const fn immediate(stage: SceneStage) -> Self {
        Self { stage, wait: 0 }
    }
}

#[derive(Clone, Copy, serde::Serialize)]
enum PassStage {
    Finished,
    Prepared,
}

#[derive(serde::Serialize)]
struct SceneReading {
    phase: SceneStage,
    wait: u16,
    prepared_light: ObservedLight,
    published_light: ObservedLight,
    display_light: ObservedLight,
    finished_frames: u16,
    pass: PassStage,
    shaft: ShaftStage,
    timer: TimerActivity,
}

impl PassStage {
    const fn recorded(cut: Cut) -> Self {
        match cut {
            Cut::NmiReturn(oracle_record::Nmi {
                kind: NmiKind::Overrun,
                ..
            }) => Self::Prepared,
            Cut::NmiReturn(_) | Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => {
                Self::Finished
            }
        }
    }

    const fn carried(pass: &WorkPass) -> Self {
        match pass {
            WorkPass::Finished => Self::Finished,
            WorkPass::Prepared(_) => Self::Prepared,
        }
    }
}

pub(crate) fn check_entry(
    previous: &FrameRecord,
    actual: &scenes::blackout::OrdinaryHudInputs,
    cut: u64,
) -> Result<(), Outcome> {
    let super::seed::EntryHud { stock, room } = super::seed::entry_hud(previous)
        .map_err(|_| data_failure(Some(cut), "Blackout entry stock and room"))?;
    let differs = |field: &str| Outcome::Difference {
        cut,
        field: field.into(),
    };
    if actual.stock == stock {
        Ok(())
    } else {
        Err(differs("blackout.entry.stock"))
    }?;
    if actual.room == room {
        Ok(())
    } else {
        Err(differs("blackout.entry.room"))
    }
}

enum LiveField {
    Phase,
    Wait,
    PreparedLight,
    DisplayLight,
    FinishedFrames,
    Pass,
    PendingVideoLight,
    CommittedVideoLight,
}

impl LiveField {
    fn observation(&self, bytes: Vec<u8>) -> Observation {
        let name = match self {
            Self::Phase => "phase",
            Self::Wait => "wait",
            Self::PreparedLight => "prepared-light",
            Self::DisplayLight => "published-light",
            Self::FinishedFrames => "finished",
            Self::Pass => "prepared-pass",
            Self::PendingVideoLight => "video-prepared-light",
            Self::CommittedVideoLight => "video-published-light",
        };
        field(name, bytes)
    }
}

struct SceneField {
    key: LiveField,
    expected: Vec<u8>,
    actual: Vec<u8>,
}

pub(crate) fn live_scene(
    r: &FrameRecord,
    scene: &scenes::blackout::BlackoutState,
    live: &crate::replay::played::Room<'_>,
    ObservationLanes { expected, actual }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    let prepared_light = ObservedLight::recorded(super::byte(&r.wram, 0x51)?);
    let phase = phase_fields(r, scene, prepared_light)?;
    let frame = frame_fields(r, scene, live.clock)?;
    let video = video_fields(r, &live.video.video, prepared_light)?;
    for SceneField {
        key,
        expected: observed,
        actual: carried,
    } in phase.into_iter().chain(frame).chain(video)
    {
        expected.push(key.observation(observed));
        actual.push(key.observation(carried));
    }
    expected.push(field("frozen-clock", digits(&r.wram)?.to_le_bytes().into()));
    actual.push(field("frozen-clock", scene.timer.time.to_le_bytes().into()));
    Ok(())
}

fn live_phase(r: &FrameRecord, prepared_light: ObservedLight) -> Result<SceneStage, Outcome> {
    match (word(&r.wram, 0x998)?, prepared_light) {
        (8, _) => Ok(SceneStage::Shaft),
        (32, _) => Ok(SceneStage::Hold),
        (33, ObservedLight::Lit(_)) => Ok(SceneStage::Fade),
        (33, _) => Ok(SceneStage::AwaitBlank),
        _ => Err(data_failure(Some(r.index), "live blackout phase")),
    }
}

fn phase_fields(
    r: &FrameRecord,
    scene: &scenes::blackout::BlackoutState,
    prepared_light: ObservedLight,
) -> Result<[SceneField; 3], Outcome> {
    let phase = live_phase(r, prepared_light)?;
    let PhaseReading {
        stage: carried_phase,
        wait,
    } = PhaseReading::carried(scene.phase);
    Ok([
        SceneField {
            key: LiveField::Phase,
            expected: encode("blackout.phase", &phase)?,
            actual: encode("blackout.phase", &carried_phase)?,
        },
        SceneField {
            key: LiveField::Wait,
            expected: words(&[word(&r.wram, 0xaa0)?]),
            actual: words(&[wait]),
        },
        SceneField {
            key: LiveField::PreparedLight,
            expected: encode("blackout.prepared-light", &prepared_light)?,
            actual: encode(
                "blackout.prepared-light",
                &ObservedLight::carried(scene.light),
            )?,
        },
    ])
}

fn frame_fields(
    r: &FrameRecord,
    scene: &scenes::blackout::BlackoutState,
    clock: game::production::played::frame::State,
) -> Result<[SceneField; 3], Outcome> {
    Ok([
        SceneField {
            key: LiveField::DisplayLight,
            expected: encode(
                "blackout.published-light",
                &ObservedLight::recorded(r.ppu.inidisp),
            )?,
            actual: encode(
                "blackout.published-light",
                &ObservedLight::carried(scene.published.light),
            )?,
        },
        SceneField {
            key: LiveField::FinishedFrames,
            expected: words(&[word(&r.wram, 0x5b6)?]),
            actual: words(&[clock.finished_frames]),
        },
        SceneField {
            key: LiveField::Pass,
            expected: encode("blackout.prepared-pass", &PassStage::recorded(r.cut))?,
            actual: encode("blackout.prepared-pass", &PassStage::carried(&scene.pass))?,
        },
    ])
}

fn video_fields(
    r: &FrameRecord,
    video: &game::state::video::Video,
    prepared_light: ObservedLight,
) -> Result<[SceneField; 2], Outcome> {
    Ok([
        SceneField {
            key: LiveField::PendingVideoLight,
            expected: encode("blackout.video-prepared-light", &prepared_light)?,
            actual: encode(
                "blackout.video-prepared-light",
                &ObservedLight::committed(&video.batch.registers),
            )?,
        },
        SceneField {
            key: LiveField::CommittedVideoLight,
            expected: encode(
                "blackout.video-published-light",
                &ObservedLight::recorded(r.ppu.inidisp),
            )?,
            actual: encode(
                "blackout.video-published-light",
                &ObservedLight::committed(&video.committed),
            )?,
        },
    ])
}
pub(super) const TIMER_END: usize = 17;
pub(super) const BODY_END: usize = 24;
const HUD_GRID: core::ops::Range<usize> = 0x5820..0x5880;
const PLATFORM_ROW: core::ops::Range<usize> = 0x060e..0x0612;
const BEACON_FIRST: usize = data::assets::actors::BeaconColours::FIRST;
const BEACON_COLOURS: core::ops::Range<usize> = BEACON_FIRST..BEACON_FIRST + 6;
#[derive(serde::Serialize)]
enum Composition {
    Gameplay,
    FirstBackground,
    SecondBackground,
    ThirdBackground,
    Objects,
    MaskedObjects,
    BlendedLayers,
    Clipped,
}

const GAMEPLAY_MODE: u8 = 1;
const MODE: u8 = 0x07;
const OBJECT_MATH: u8 = 0x10;
const BACKDROP_MATH: u8 = 0x20;

struct LayerComposition {
    layer: Layer,
    part: Composition,
}

const LAYER_COMPOSITIONS: [LayerComposition; 4] = [
    LayerComposition {
        layer: Layer::Bg1,
        part: Composition::FirstBackground,
    },
    LayerComposition {
        layer: Layer::Bg2,
        part: Composition::SecondBackground,
    },
    LayerComposition {
        layer: Layer::Bg3,
        part: Composition::ThirdBackground,
    },
    LayerComposition {
        layer: Layer::Objects,
        part: Composition::Objects,
    },
];

fn sprite_view(registers: &game::state::video::Registers) -> Vec<Composition> {
    let [_, _, WindowSettings(object_and_colour)] = registers.windows.select;
    let ColourMathSelect(select) = registers.colour_math.select;
    let ColourMathLayers(math_layers) = registers.colour_math.layers;
    let BgMode(mode) = registers.mode;
    let clip_mode = select >> 6;
    let active = registers.main_screen;
    let gameplay = if mode & MODE == GAMEPLAY_MODE {
        Some(Composition::Gameplay)
    } else {
        None
    };
    let layers = LAYER_COMPOSITIONS
        .into_iter()
        .filter(|row| active.contains(row.layer))
        .map(|row| row.part);
    let masked =
        if object_and_colour & 0x0a != 0 && registers.main_window_mask.contains(Layer::Objects) {
            Some(Composition::MaskedObjects)
        } else {
            None
        };
    let blended = if math_layers & (OBJECT_MATH | BACKDROP_MATH) != 0 {
        Some(Composition::BlendedLayers)
    } else {
        None
    };
    let clipped = if clip_mode != 0 && (clip_mode != 2 || object_and_colour & 0xa0 != 0) {
        Some(Composition::Clipped)
    } else {
        None
    };
    gameplay
        .into_iter()
        .chain(layers)
        .chain(masked)
        .chain(blended)
        .chain(clipped)
        .collect()
}

fn recorded_view(record: &FrameRecord) -> Result<Vec<Composition>, Outcome> {
    use game::state::video::{Layers, Registers};
    let ram = &record.wram;
    let layers = |at| {
        Ok(Layers {
            bits: u32::from(super::byte(ram, at)?),
            ..Layers::default()
        })
    };
    Ok(sprite_view(&Registers {
        mode: BgMode(super::byte(ram, 0x55)?),
        main_screen: layers(0x69)?,
        main_window_mask: layers(0x6d)?,
        colour_math: game::state::video::ColourMath {
            select: ColourMathSelect(super::byte(ram, 0x70)?),
            layers: ColourMathLayers(super::byte(ram, 0x71)?),
            ..Default::default()
        },
        windows: crate::ppu::registers(&record.ppu).windows,
        ..Registers::default()
    }))
}

fn pending_oam(record: &FrameRecord) -> Result<&[u8], Outcome> {
    crate::source::OAM
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), "prepared shaft drawings"))
}

fn platform_tiles(vram: &[u16]) -> Result<Vec<u8>, Outcome> {
    Ok(vram
        .get(PLATFORM_ROW)
        .ok_or_else(|| data_failure(None, "shaft platform tiles"))?
        .iter()
        .map(|word| word.to_le_bytes()[0])
        .collect())
}

fn hud_grid(vram: &[u16]) -> Result<Vec<u8>, Outcome> {
    let grid = vram
        .get(HUD_GRID)
        .ok_or_else(|| data_failure(None, "shaft HUD grid"))?;
    Ok(words(grid))
}

fn carried_blackout(prod: &Production) -> Result<&game::production::blackout::State, Outcome> {
    prod.blackout()
        .ok_or_else(|| data_failure(None, "blackout projection"))
}

fn carried_capacity(prod: &Production) -> Result<u16, Outcome> {
    Ok(prod
        .blackout_supplies()
        .ok_or_else(|| data_failure(None, "blackout supplies"))?
        .energy_capacity
        .get())
}

fn carried_video(prod: &Production) -> Result<&game::state::video::Video, Outcome> {
    prod.video()
        .ok_or_else(|| data_failure(None, "blackout video"))
}

fn carried_clock(prod: &Production) -> Result<game::production::played::frame::State, Outcome> {
    prod.frame_clock()
        .ok_or_else(|| data_failure(None, "blackout frame clock"))
}

fn carried_battery(prod: &Production) -> Result<Observation, Outcome> {
    Ok(field(
        "battery",
        prod.battery()
            .ok_or_else(|| data_failure(None, "blackout cartridge"))?
            .into(),
    ))
}

fn scene_shape(
    scene: &scenes::blackout::BlackoutState,
    regs: &game::state::video::Registers,
    finished_frames: u16,
) -> Result<Vec<u8>, Outcome> {
    let PhaseReading { stage: phase, wait } = PhaseReading::carried(scene.phase);
    encode(
        "blackout.scene",
        &SceneReading {
            phase,
            wait,
            prepared_light: ObservedLight::carried(scene.light),
            published_light: ObservedLight::carried(scene.published.light),
            display_light: ObservedLight::committed(regs),
            finished_frames,
            pass: PassStage::carried(&scene.pass),
            shaft: scene.shaft,
            timer: scene.timer.activity,
        },
    )
}

fn room_words(
    o: &game::production::blackout::Owners,
    clock: game::production::played::frame::State,
    capacity: u16,
) -> Vec<u8> {
    let play_time = o.run.profile.play_time;
    words(&[
        u16::from(play_time.frames.get()),
        u16::from(play_time.seconds.get()),
        u16::from(play_time.minutes.get()),
        u16::from(play_time.hours.get()),
        clock.random.number.value(),
        o.health.energy.whole.get(),
        capacity,
    ])
}

pub(crate) fn actual(
    prod: &Production,
    out: &Output,
    entry: super::Entry,
) -> Result<Vec<Observation>, Outcome> {
    let state = carried_blackout(prod)?;
    let capacity = carried_capacity(prod)?;
    let video = carried_video(prod)?;
    let clock = carried_clock(prod)?;
    let o = &state.owners;
    let scene = &o.scene;
    let PhaseReading { stage: phase, .. } = PhaseReading::carried(scene.phase);
    let regs = &video.committed;
    let shape = scene_shape(scene, regs, clock.finished_frames)?;
    let room = room_words(o, clock, capacity);
    let objects = published_objects(video, out);
    let live = SpritePicture::read_selected(&oam_bytes(&objects.oam), regs.objects)?;
    let vram = video.memory.vram.as_slice();
    let drawing = live.drawing(0..TIMER_END, vram)?;
    let fields = Vec::from([
        field("scene", shape),
        field("room", room),
        field("frozen-clock", scene.timer.time.to_le_bytes().into()),
        field("timer-drawing", drawing),
        timer_colours(&live, vram, &objects.colours)?,
        carried_battery(prod)?,
        requests(out, capacity)?,
        field(
            "sprite-view",
            view(phase, || Ok(sprite_view(&video.batch.registers)), regs)?,
        ),
    ]);
    let picture = if entry == super::Entry::Suspended {
        shaft_picture(state, video, out)?.fields(&live, vram, &objects.colours)?
    } else {
        Vec::new()
    };
    Ok(fields.into_iter().chain(picture).collect())
}

struct PublishedObjects {
    oam: Oam,
    colours: [u16; render::PALETTE_SLOTS],
}

fn published_objects(video: &game::state::video::Video, out: &Output) -> PublishedObjects {
    match out.dispatch.as_deref() {
        Some(&game::production::blackout::Dispatch {
            ref sprites,
            colours: render::Palette(colours),
            ..
        }) => PublishedObjects {
            oam: game::exact::sprites::table::encode(sprites, &video.memory.oam),
            colours: colours.map(render::Colour::bits),
        },
        None => PublishedObjects {
            oam: video.memory.oam,
            colours: video.memory.cgram.map(game::state::video::CgramWord::bits),
        },
    }
}

#[derive(serde::Serialize)]
struct SpriteView {
    pending: Option<Vec<Composition>>,
    visible: Option<Vec<Composition>>,
}

fn view(
    phase: SceneStage,
    prepared: impl FnOnce() -> Result<Vec<Composition>, Outcome>,
    published: &game::state::video::Registers,
) -> Result<Vec<u8>, Outcome> {
    let pending = if phase.is_setup_prepared() {
        Some(prepared()?)
    } else {
        None
    };
    let visible = if phase.is_setup_published() {
        Some(sprite_view(published))
    } else {
        None
    };
    encode("blackout.sprite-view", &SpriteView { pending, visible })
}

fn beacon(cgram: &[u16]) -> Result<Observation, Outcome> {
    let colours = cgram
        .get(BEACON_COLOURS)
        .ok_or_else(|| data_failure(None, "shaft beacon"))?;
    Ok(field(
        "beacon",
        words(&colours.iter().map(|rgb| rgb & 0x7fff).collect::<Vec<u16>>()),
    ))
}

fn timer_colours(
    live: &SpritePicture,
    vram: &[u16],
    cgram: &[u16],
) -> Result<Observation, Outcome> {
    Ok(field(
        "timer-colours",
        live.colours(0..TIMER_END, vram, cgram)?,
    ))
}

fn backdrop(cgram: &[u16]) -> Result<Observation, Outcome> {
    let rgb = cgram
        .first()
        .ok_or_else(|| data_failure(None, "shaft backdrop"))?;
    Ok(field("backdrop", words(&[rgb & 0x7fff])))
}

#[derive(Clone, Copy, serde::Serialize)]
enum PlatformUpdate {
    Held,
    Pending,
}

#[derive(serde::Serialize)]
enum HudUpdate {
    Pending,
    Published,
}

enum HudTransfers {
    None,
    Pending,
    Published,
    Both,
}

impl HudTransfers {
    const fn updates(&self) -> &[HudUpdate] {
        match self {
            Self::None => &[],
            Self::Pending => &[HudUpdate::Pending],
            Self::Published => &[HudUpdate::Published],
            Self::Both => &[HudUpdate::Pending, HudUpdate::Published],
        }
    }
}

struct ShaftPicture {
    prepared: Option<SpritePicture>,
    platform: PlatformUpdate,
    hud: HudTransfers,
}

impl ShaftPicture {
    fn fields(
        &self,
        live: &SpritePicture,
        vram: &[u16],
        cgram: &[u16],
    ) -> Result<Vec<Observation>, Outcome> {
        let objects = game::state::video::OAM_SPRITES;
        let prepared = self
            .prepared
            .iter()
            .flat_map(|picture| picture.placements(0..objects))
            .collect();
        Ok(Vec::from([
            field("standing", live.drawing(TIMER_END..BODY_END, vram)?),
            field("overlay", live.drawing(BODY_END..objects, vram)?),
            field(
                "room-sprite-colours",
                live.colours(TIMER_END..objects, vram, cgram)?,
            ),
            field("platform-tiles", platform_tiles(vram)?),
            Observation::encoded("blackout.platform-pending", &self.platform)?,
            field("hud-grid", hud_grid(vram)?),
            Observation::encoded("blackout.hud-transfer", self.hud.updates())?,
            beacon(cgram)?,
            backdrop(cgram)?,
            field("prepared-room-sprites", prepared),
        ]))
    }
}

fn shaft_picture(
    state: &game::production::blackout::State,
    video: &game::state::video::Video,
    out: &Output,
) -> Result<ShaftPicture, Outcome> {
    let prepared = if matches!(state.owners.scene.pass, WorkPass::Prepared(_)) {
        Some(SpritePicture::read_selected(
            &oam_bytes(&video.batch.oam),
            video.batch.registers.objects,
        )?)
    } else {
        None
    };
    Ok(ShaftPicture {
        prepared,
        platform: match state.platform {
            Some(_) => PlatformUpdate::Pending,
            None => PlatformUpdate::Held,
        },
        hud: hud_transfer(video, out),
    })
}

fn is_hud(transfer: &game::state::video::VramTransfer) -> bool {
    usize::from(transfer.to.address()) == HUD_GRID.start
        && transfer.step == game::state::video::VramStep::Row
        && transfer.words.len() == HUD_GRID.len()
}

fn hud_transfer(video: &game::state::video::Video, out: &Output) -> HudTransfers {
    let pending = video.batch.vram.iter().find(|transfer| is_hud(transfer));
    let published = out
        .regular_publication
        .iter()
        .find(|transfer| is_hud(transfer));
    match (pending, published) {
        (None, None) => HudTransfers::None,
        (Some(_), None) => HudTransfers::Pending,
        (None, Some(_)) => HudTransfers::Published,
        (Some(_), Some(_)) => HudTransfers::Both,
    }
}

fn expected_picture(
    prior: Option<&FrameRecord>,
    record: &FrameRecord,
    live: &SpritePicture,
) -> Result<Vec<Observation>, Outcome> {
    let prepared = if matches!(record.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Overrun) {
        Some(SpritePicture::read(pending_oam(record)?, record.ppu.obsel)?)
    } else {
        None
    };
    let hud = if word(&record.wram, 0x330)? != 0 {
        HudTransfers::Pending
    } else {
        match prior.map(|before| word(&before.wram, 0x330)).transpose()? {
            Some(0) | None => HudTransfers::None,
            Some(_) => HudTransfers::Published,
        }
    };
    ShaftPicture {
        prepared,
        platform: match word(&record.wram, 0x334)? {
            0 => PlatformUpdate::Held,
            _ => PlatformUpdate::Pending,
        },
        hud,
    }
    .fields(live, &record.vram, &record.cgram)
}

fn stop_delay(request: &sound::MusicRequest) -> Result<u8, Outcome> {
    let Some(delay) = QueueEntry::requested(request)?.stop_passes() else {
        return Err(data_failure(None, "blackout music stop"));
    };
    u8::try_from(delay).map_err(|_| data_failure(None, "blackout music delay"))
}

#[derive(serde::Serialize)]
enum ObservedRequest {
    OrdinaryRoomPass,
    LockedRoomPass,
    LockStanding,
    DisableShaftInterrupts,
    PrepareSpriteOnly,
    CaptureEscapeSave,
    MusicStop(u8),
    SamusSilence,
    BackgroundSilence,
    ContactSilence,
    FinishSaveWrite,
    PrepareStationExplosion,
    DispatchExplosion,
}

#[derive(serde::Serialize)]
struct Dispatch {
    finished_frames: u16,
    energy: u16,
    capacity: u16,
    subtitles: SubtitleChoice,
}

#[derive(serde::Serialize)]
struct RequestReading {
    requests: Vec<ObservedRequest>,
    dispatch: Option<Dispatch>,
}

fn observed_request(offered: &Request) -> Result<ObservedRequest, Outcome> {
    Ok(match offered {
        Request::RoomPass(pass) => match pass.work {
            RoomWork::Ordinary => ObservedRequest::OrdinaryRoomPass,
            RoomWork::Locked(_) => ObservedRequest::LockedRoomPass,
        },
        Request::LockStanding => ObservedRequest::LockStanding,
        Request::DisableShaftInterrupts => ObservedRequest::DisableShaftInterrupts,
        Request::PrepareSpriteOnly => ObservedRequest::PrepareSpriteOnly,
        Request::CaptureEscapeSave(_) => ObservedRequest::CaptureEscapeSave,
        Request::Music(request) => ObservedRequest::MusicStop(stop_delay(request)?),
        Request::Effect(offer) => match (offer.cue, offer.occasion) {
            (sound::CueId::SamusSilence, sound::EffectOccasion::Usual) => {
                Ok(ObservedRequest::SamusSilence)
            }
            (sound::CueId::BackgroundSilence, sound::EffectOccasion::Usual) => {
                Ok(ObservedRequest::BackgroundSilence)
            }
            (sound::CueId::ContactSilence, sound::EffectOccasion::Blackout) => {
                Ok(ObservedRequest::ContactSilence)
            }
            _ => Err(data_failure(None, "unexpected blackout effect")),
        }?,
        Request::FinishSaveWrite => ObservedRequest::FinishSaveWrite,
        Request::PrepareStationExplosion(_) => ObservedRequest::PrepareStationExplosion,
        Request::DispatchExplosion(_) => ObservedRequest::DispatchExplosion,
    })
}

fn requests(out: &Output, capacity: u16) -> Result<Observation, Outcome> {
    let requests = out
        .requests
        .iter()
        .map(observed_request)
        .collect::<Result<Vec<ObservedRequest>, Outcome>>()?;
    let dispatch = out.dispatch.as_ref().map(|dispatch| Dispatch {
        finished_frames: dispatch.run.finished.completed(),
        energy: dispatch.health.energy.whole.get(),
        capacity,
        subtitles: dispatch.run.subtitles,
    });
    let reading = RequestReading { requests, dispatch };
    Observation::unframed("blackout.requests", &reading)
}

fn recorded_shape(
    boundary: &FrameRecord,
    phase: SceneStage,
    pass: PassStage,
) -> Result<Vec<u8>, Outcome> {
    let ram = &boundary.wram;
    let shaft = if word(ram, 0x93f)? & 0x8000 == 0 {
        ShaftStage::Cleared
    } else {
        ShaftStage::Rotating
    };
    let activity = if word(ram, 0x943)? == 0 {
        TimerActivity::Retired
    } else {
        TimerActivity::Active
    };
    let published_light = ObservedLight::recorded(boundary.ppu.inidisp);
    encode(
        "blackout.scene",
        &SceneReading {
            phase,
            wait: word(ram, 0xaa0)?,
            prepared_light: ObservedLight::recorded(super::byte(ram, 0x51)?),
            published_light,
            display_light: published_light,
            finished_frames: word(ram, 0x5b6)?,
            pass,
            shaft,
            timer: activity,
        },
    )
}

#[derive(Clone, Copy)]
enum StationProgress {
    InShaft,
    AtStation,
    Dispatched,
}

impl StationProgress {
    fn read(last: &[u8], now: &[u8]) -> Result<Self, Outcome> {
        if word(now, 0x1f51)? == 0 {
            Ok(Self::InShaft)
        } else {
            Self::beyond_shaft(last, now)
        }
    }

    fn beyond_shaft(last: &[u8], now: &[u8]) -> Result<Self, Outcome> {
        if word(last, 0x1f51)? != 0 && word(now, 0x5b6)? == word(last, 0x5b6)?.wrapping_add(1) {
            Ok(Self::Dispatched)
        } else {
            Ok(Self::AtStation)
        }
    }

    const fn scene(self) -> SceneStage {
        match self {
            Self::InShaft => SceneStage::Saving,
            Self::AtStation => SceneStage::Explosion,
            Self::Dispatched => SceneStage::Dispatched,
        }
    }

    const fn preceding_work(self, prior: &FrameRecord) -> Option<&FrameRecord> {
        match self {
            Self::Dispatched => None,
            Self::InShaft | Self::AtStation => Some(prior),
        }
    }
}

struct FlowChange {
    previous: u16,
    current: u16,
}

impl FlowChange {
    fn shaft_requests(self) -> Vec<ObservedRequest> {
        match (self.previous, self.current) {
            (33, 34) => Vec::from([
                ObservedRequest::DisableShaftInterrupts,
                ObservedRequest::PrepareSpriteOnly,
                ObservedRequest::CaptureEscapeSave,
            ]),
            (8, 32) => Vec::from([
                ObservedRequest::OrdinaryRoomPass,
                ObservedRequest::LockStanding,
            ]),
            (32 | 33, _) => Vec::from([ObservedRequest::LockedRoomPass]),
            _ => Vec::new(),
        }
    }
}

fn recorded_requests(
    station: StationProgress,
    prior: &FrameRecord,
    current: &FrameRecord,
    flow: FlowChange,
) -> Result<RequestReading, Outcome> {
    let last = &prior.wram;
    let now = &current.wram;
    match station {
        StationProgress::Dispatched => dispatch_request(last),
        StationProgress::AtStation => Ok(RequestReading {
            requests: explosion_requests(last, now, current.index)?,
            dispatch: None,
        }),
        StationProgress::InShaft => Ok(RequestReading {
            requests: flow.shaft_requests(),
            dispatch: None,
        }),
    }
}

fn dispatch_request(last: &[u8]) -> Result<RequestReading, Outcome> {
    let subtitles = if word(last, 0x9e2)? == 0 {
        SubtitleChoice::EnglishOnly
    } else {
        SubtitleChoice::WithJapanese
    };
    Ok(RequestReading {
        requests: Vec::from([ObservedRequest::DispatchExplosion]),
        dispatch: Some(Dispatch {
            finished_frames: word(last, 0x5b6)?,
            energy: word(last, 0x9c2)?,
            capacity: word(last, 0x9c4)?,
            subtitles,
        }),
    })
}

pub(crate) fn expected(
    prior: &FrameRecord,
    current: &FrameRecord,
    entry: super::Entry,
) -> Result<ExpectedCut, Outcome> {
    let now = &current.wram;
    let previous_flow = word(&prior.wram, 0x998)?;
    let flow = word(now, 0x998)?;
    let station = StationProgress::read(&prior.wram, now)?;
    let boundary = match station {
        StationProgress::Dispatched => prior,
        StationProgress::InShaft | StationProgress::AtStation => current,
    };
    let phase = escape_phase(flow, now, station, current)?;
    let shape = recorded_shape(boundary, phase, PassStage::recorded(current.cut))?;
    let room = recorded_room(&boundary.wram)?;
    let live = SpritePicture::read(&boundary.oam, boundary.ppu.obsel)?;
    let drawing = live.drawing(0..TIMER_END, &boundary.vram)?;
    let change = FlowChange {
        previous: previous_flow,
        current: flow,
    };
    let reading = recorded_requests(station, prior, current, change)?;
    let recorded = Vec::from([
        field("scene", shape),
        field("room", room),
        field("frozen-clock", digits(&boundary.wram)?.to_le_bytes().into()),
        field("timer-drawing", drawing),
        timer_colours(&live, &boundary.vram, &boundary.cgram)?,
        field("battery", boundary.sram.clone()),
        Observation::unframed("blackout.requests", &reading)?,
        recorded_sprite_view(phase, boundary)?,
    ]);
    let picture = if entry == super::Entry::Suspended {
        expected_picture(station.preceding_work(prior), boundary, &live)?
    } else {
        Vec::new()
    };
    Ok(scene_cut(recorded.into_iter().chain(picture).collect()))
}

fn scene_cut(fields: Vec<Observation>) -> ExpectedCut {
    ExpectedCut {
        semantics: fields.iter().take(3).cloned().collect(),
        semantic_count: 3,
        output_count: fields.len().saturating_sub(3),
        replies: 0,
        fields,
    }
}

fn escape_phase(
    flow: u16,
    now: &[u8],
    station: StationProgress,
    current: &FrameRecord,
) -> Result<SceneStage, Outcome> {
    match (flow, super::byte(now, 0x51)? & 128) {
        (8, _) => Ok(SceneStage::Shaft),
        (32, _) => Ok(SceneStage::Hold),
        (33, 0) => Ok(SceneStage::Fade),
        (33, _) => Ok(SceneStage::AwaitBlank),
        (34, _) => Ok(station.scene()),
        _ => Err(data_failure(Some(current.index), "escape phase")),
    }
}

fn recorded_room(ram: &[u8]) -> Result<Vec<u8>, Outcome> {
    Ok(words(&[
        word(ram, 0x9da)?,
        word(ram, 0x9dc)?,
        word(ram, 0x9de)?,
        word(ram, 0x9e0)?,
        word(ram, 0x5e5)?,
        word(ram, 0x9c2)?,
        word(ram, 0x9c4)?,
    ]))
}

fn recorded_sprite_view(phase: SceneStage, boundary: &FrameRecord) -> Result<Observation, Outcome> {
    Ok(field(
        "sprite-view",
        view(
            phase,
            || recorded_view(boundary),
            &crate::ppu::registers(&boundary.ppu),
        )?,
    ))
}

struct SilenceQueue {
    cursor: usize,
    base: usize,
    cue: u8,
    request: ObservedRequest,
}

const SILENCE_QUEUES: [SilenceQueue; 3] = [
    SilenceQueue {
        cursor: 0x646,
        base: 0x656,
        cue: 2,
        request: ObservedRequest::SamusSilence,
    },
    SilenceQueue {
        cursor: 0x647,
        base: 0x666,
        cue: 113,
        request: ObservedRequest::BackgroundSilence,
    },
    SilenceQueue {
        cursor: 0x648,
        base: 0x676,
        cue: 1,
        request: ObservedRequest::ContactSilence,
    },
];

fn station_stop_passes(requests: &[QueueEntry], cut: u64) -> Result<u16, Outcome> {
    match requests {
        [entry] => entry.stop_passes(),
        _ => None,
    }
    .ok_or_else(|| data_failure(Some(cut), "station music queue"))
}

fn explosion_requests(last: &[u8], now: &[u8], cut: u64) -> Result<Vec<ObservedRequest>, Outcome> {
    let requests = QueueEntry::appended(last, now)?;
    let delay = station_stop_passes(&requests, cut)?;
    let stop = u8::try_from(delay).map_err(|_| data_failure(Some(cut), "station music delay"))?;
    let silences = SILENCE_QUEUES
        .into_iter()
        .map(|queue| silence_request(last, now, cut, queue))
        .collect::<Result<Vec<ObservedRequest>, Outcome>>()?;
    Ok([
        ObservedRequest::FinishSaveWrite,
        ObservedRequest::MusicStop(stop),
    ]
    .into_iter()
    .chain(silences)
    .chain([ObservedRequest::PrepareStationExplosion])
    .collect())
}

fn silence_request(
    last: &[u8],
    now: &[u8],
    cut: u64,
    SilenceQueue {
        cursor,
        base,
        cue,
        request,
    }: SilenceQueue,
) -> Result<ObservedRequest, Outcome> {
    if super::byte(now, cursor)? != (super::byte(last, cursor)?.wrapping_add(1) & 15)
        || super::byte(
            now,
            base.saturating_add(usize::from(super::byte(last, cursor)?)),
        )? != cue
    {
        Err(data_failure(Some(cut), "station silence queue"))
    } else {
        Ok(request)
    }
}

#[cfg(test)]
fn suspended_compare(
    previous: &FrameRecord,
    current: &FrameRecord,
    changed: &FrameRecord,
) -> Result<(), Outcome> {
    let before = expected(previous, current, super::Entry::Suspended)?;
    let after = expected(previous, changed, super::Entry::Suspended)?;
    crate::replay::compared(current.index, &before.fields, &after.fields)
}

#[cfg(test)]
fn difference(cut: u64, field: &str) -> Result<(), Outcome> {
    Err(Outcome::Difference {
        cut,
        field: field.into(),
    })
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct Toggle<T> {
    at: usize,
    mask: T,
}

#[cfg(test)]
fn toggled_byte(toggles: &[Toggle<u8>], at: usize, cell: u8) -> u8 {
    toggles
        .iter()
        .filter(|toggle| toggle.at == at)
        .fold(cell, |value, toggle| value ^ toggle.mask)
}

#[cfg(test)]
fn toggled_word(toggles: &[Toggle<u16>], at: usize, cell: u16) -> u16 {
    toggles
        .iter()
        .filter(|toggle| toggle.at == at)
        .fold(cell, |value, toggle| value ^ toggle.mask)
}

#[cfg(test)]
fn toggled_bytes(cells: &[u8], toggles: &[Toggle<u8>]) -> Vec<u8> {
    cells
        .iter()
        .enumerate()
        .map(|(at, &cell)| toggled_byte(toggles, at, cell))
        .collect()
}

#[cfg(test)]
fn toggled_words(cells: &[u16], toggles: &[Toggle<u16>]) -> Vec<u16> {
    cells
        .iter()
        .enumerate()
        .map(|(at, &cell)| toggled_word(toggles, at, cell))
        .collect()
}

#[cfg(test)]
fn tile_colour(
    vram: &[u16],
    tile: &crate::replay::sprites::SpriteTile,
) -> Result<Option<usize>, Outcome> {
    Ok(tile
        .pixels(&crate::replay::sprites::read_tile(vram, tile.address)?)
        .into_iter()
        .find(|&pixel| pixel != 0)
        .map(|colour| tile.palette_start().strict_add(usize::from(colour))))
}

#[cfg(test)]
fn first_timer_colour(saved: &FrameRecord) -> Result<usize, Outcome> {
    let picture = SpritePicture::read(&saved.oam, saved.ppu.obsel)?;
    picture
        .tiles(0..TIMER_END)
        .iter()
        .map(|tile| tile_colour(&saved.vram, tile))
        .find_map(Result::transpose)
        .transpose()?
        .ok_or_else(|| data_failure(Some(240), "timer colour control"))
}

#[cfg(test)]
fn harmless_changes_pass(seed: &FrameRecord, saved: &FrameRecord) {
    let hidden = 127 * 4;
    let object_rows = (crate::replay::sprites::CGRAM_OBJECT_FIRST..)
        .step_by(render::ROW_COLOURS)
        .take(8)
        .map(|at| Toggle { at, mask: 1 })
        .collect::<Vec<Toggle<u16>>>();
    let harmless = FrameRecord {
        oam: toggled_bytes(
            &saved.oam,
            &[
                Toggle {
                    at: hidden + 2,
                    mask: 1,
                },
                Toggle {
                    at: hidden + 3,
                    mask: 0x80,
                },
            ],
        ),
        cgram: toggled_words(&saved.cgram, &object_rows),
        wram: toggled_bytes(
            &saved.wram,
            &[Toggle { at: 0x55, mask: 8 }, Toggle { at: 0x71, mask: 4 }],
        ),
        vram: toggled_words(
            &saved.vram,
            &[Toggle {
                at: PLATFORM_ROW.start,
                mask: 0x0100,
            }],
        ),
        ..saved.clone()
    };
    assert_eq!(suspended_compare(seed, saved, &harmless), Ok(()));
}

#[cfg(test)]
fn drawing_changes_fail(seed: &FrameRecord, saved: &FrameRecord) -> Result<(), Outcome> {
    let hidden_timer = FrameRecord {
        oam: saved
            .oam
            .iter()
            .enumerate()
            .map(|(at, &cell)| if at == 1 { 240 } else { cell })
            .collect(),
        ..saved.clone()
    };
    assert_eq!(
        suspended_compare(seed, saved, &hidden_timer),
        difference(240, "blackout.timer-drawing")
    );
    let no_objects = FrameRecord {
        wram: toggled_bytes(&saved.wram, &[Toggle { at: 0x69, mask: 16 }]),
        ..saved.clone()
    };
    assert_eq!(
        suspended_compare(seed, saved, &no_objects),
        difference(240, "blackout.sprite-view")
    );
    let used_colour = FrameRecord {
        cgram: toggled_words(
            &saved.cgram,
            &[Toggle {
                at: first_timer_colour(saved)?,
                mask: 1,
            }],
        ),
        ..saved.clone()
    };
    assert_eq!(
        suspended_compare(seed, saved, &used_colour),
        difference(240, "blackout.timer-colours")
    );
    Ok(())
}

#[cfg(test)]
fn held_platform_fails(saved: &FrameRecord, published: &FrameRecord) {
    let held = saved.vram.get(PLATFORM_ROW).expect("platform row in VRAM");
    let platform_still_held = FrameRecord {
        vram: published
            .vram
            .iter()
            .take(PLATFORM_ROW.start)
            .chain(held)
            .chain(published.vram.iter().skip(PLATFORM_ROW.end))
            .copied()
            .collect(),
        ..published.clone()
    };
    assert_eq!(
        suspended_compare(saved, published, &platform_still_held),
        difference(241, "blackout.platform-tiles")
    );
}

#[cfg(test)]
fn counted_clock_fails(arrived: &FrameRecord, waiting: &FrameRecord) -> Result<(), Outcome> {
    let counted = FrameRecord {
        wram: toggled_bytes(&waiting.wram, &[Toggle { at: 0x945, mask: 1 }]),
        ..waiting.clone()
    };
    let expected_clock = expected(arrived, waiting, super::Entry::Ordinary)?;
    let counted_clock = expected(arrived, &counted, super::Entry::Ordinary)?;
    assert_eq!(
        crate::replay::compared(165, &expected_clock.fields, &counted_clock.fields),
        difference(165, "blackout.frozen-clock"),
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache"]
fn suspended_picture_uses_only_reachable_colours_and_geometry() -> Result<(), Outcome> {
    let sources = crate::replay::played::tests::sources();
    let mut cache = crate::replay::row_cache(&sources, "chain-any-0011-DF45", 241)?;
    let seed = super::record(&mut cache, 239)?;
    let saved = super::record(&mut cache, 240)?;
    let published = super::record(&mut cache, 241)?;
    harmless_changes_pass(&seed, &saved);
    drawing_changes_fail(&seed, &saved)?;
    held_platform_fails(&saved, &published);
    let arrived = super::record(&mut cache, 164)?;
    let waiting = super::record(&mut cache, 165)?;
    counted_clock_fails(&arrived, &waiting)
}
