use super::{Content, Observation, word};
use crate::replay::{
    Sources, cartridge, data_failure, hud,
    index::{
        Borrowed, Case, CaseKind, Checkpoints, ContentProvider, ExpectedProvider, InputProvider,
        Responsibility, Start,
    },
    movement,
    played::{platform, samus, sound_seed},
    readers::{ActualReader, AdmittedCase, CutTape, ExpectedReader, InputReader, record},
    result::Outcome,
    row_cache,
};
use crate::source;
use game::production::{
    self, Bus, Production, ProjectileContent, ProjectileOutputs, System,
    played::frame::PhysicalControls, power::Input,
};
use oracle_record::FrameRecord;
use projectiles::EquipmentActivity;
use save_files::SaveFormat;

const ORIGIN: u64 = 156;
const LAUNCH: u64 = 157;

pub(crate) fn scope(case: &Case<Borrowed>) -> bool {
    if case.inputs != InputProvider::OrdinaryPowerLaunch {
        return true;
    }
    case.kind == CaseKind::Scoped
        && case.row == "chain-any-0003-DFD7"
        && case.start == Start::CacheCut { frame: ORIGIN }
        && case.end.cut_inclusive == LAUNCH
        && case.responsibilities == [Responsibility::Weapons]
        && case.content == ContentProvider::PlayerRomImport
        && case.expectations.provider == ExpectedProvider::PinnedRecordCache
        && case.expectations.fields == ["weapons.state"]
        && case.expectations.outputs.is_empty()
        && case.checkpoints == Checkpoints::Required
}

pub(crate) struct Expected {
    cache: crate::cache::Cache,
    content: Content,
}

impl Expected {
    pub(crate) fn read(&mut self, cut: u64) -> Result<Vec<Observation>, Outcome> {
        if cut != LAUNCH {
            return Err(data_failure(Some(cut), "ordinary shot comparison"));
        }
        let expected = record(&mut self.cache, cut)?;
        let state = super::decode(&expected.wram, &self.content)?;
        Ok(Vec::from([super::project_shots(&state)?]))
    }
}

pub(crate) fn held(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let shots = production
        .state()
        .projectiles
        .as_deref()
        .ok_or_else(|| data_failure(None, "ordinary shot state"))?;
    Ok(Vec::from([super::project_shots(shots)?]))
}

pub(crate) fn actual(
    production: &Production,
    bus: &Bus,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    match &bus.projectiles {
        Some(ProjectileOutputs::Power(report)) if report.completed.is_none() => held(production),
        _ => Err(data_failure(Some(cut), "ordinary shot visit")),
    }
}

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let mut cache = row_cache(sources, &case.row, ORIGIN)?;
    let origin = record(&mut cache, ORIGIN)?;
    let imported = cartridge::with_places(&cartridge::open(&sources.rom)?)?;
    let (production, input, content) = prepare(&origin, imported)?;
    let expected = Expected { cache, content };
    Ok(AdmittedCase {
        production,
        inputs: InputReader::Power(CutTape::new(LAUNCH, Vec::from([input]))),
        expected: ExpectedReader::Power(Box::new(expected)),
        actual: ActualReader::Power,
        schedule: Vec::from([LAUNCH]),
    })
}

fn prepare(
    origin: &FrameRecord,
    imported: cartridge::ContentWithPlaces,
) -> Result<(Production, Input, Content), Outcome> {
    if origin.index != ORIGIN || !platform::is_finished(origin) || !platform::is_polled(origin) {
        return Err(data_failure(
            Some(origin.index),
            "ordinary shot entering poll",
        ));
    }
    let wram = &origin.wram;
    let player = controls(
        origin,
        &game::exact::save_files::Format(imported.assets.save.clone()),
    )?;
    let sender = sound::EffectSender::restore(
        &imported.assets.sound.content.effect_bank,
        sound_seed(wram)?,
    )
    .map_err(|_| data_failure(Some(ORIGIN), "held room sound"))?;
    let content = Content::from_import(imported)?;
    let shots = super::seed(wram, &content)?;
    let input = entering(wram, player, sender, &content)?;
    let production = Production::admit(
        Box::new(game::State {
            projectiles: Some(Box::new(shots)),
            ..game::State::default()
        }),
        types::set_of([System::Projectiles]),
        production::Content {
            projectiles: Some(ProjectileContent::Ordinary(Box::new(
                content.weapons.clone(),
            ))),
            ..production::Content::default()
        },
        production::Rules::default(),
    )
    .map_err(|_| data_failure(Some(ORIGIN), "ordinary shot admission"))?;
    Ok((production, input, content))
}

struct Player {
    physical: PhysicalControls,
    active_beams: types::Set<types::Beam>,
}

fn controls(
    origin: &FrameRecord,
    format: &game::exact::save_files::Format,
) -> Result<Player, Outcome> {
    use types::file_select::Slot;
    let wram = &origin.wram;
    let image = save_files::BatteryImage::new(origin.sram.clone())
        .ok_or_else(|| data_failure(Some(ORIGIN), "ordinary shot battery"))?;
    let cartridge = format.cartridge(&image);
    let file = &cartridge.slots[Slot::First];
    let check = save_files::integrity_pair(&file.payload);
    let controller = platform::Controller::seeded(wram)?;
    if cartridge.selection != save_files::selection_of(Slot::First)
        || word(wram, 0x0952)? != cartridge.selection.slot_word
        || file.primary != check
        || file.mirror != check
        || controller.held != origin.pad.0
    {
        return Err(data_failure(
            Some(ORIGIN),
            "ordinary shot selected file and poll",
        ));
    }
    let bindings = format.decode(&file.payload).profile.controls;
    let live = crate::replay::save_files::Capture::from_record(origin)
        .ok_or_else(|| data_failure(Some(ORIGIN), "ordinary shot live profile"))?;
    if bindings != live.profile.controls
        || bindings
            .values()
            .any(|binding| matches!(binding, types::save_files::Binding::Unrecognized(_)))
    {
        return Err(data_failure(Some(ORIGIN), "ordinary shot control settings"));
    }
    Ok(Player {
        physical: PhysicalControls {
            sample: controller.pad(),
            bindings,
        },
        active_beams: live.profile.in_use.beams,
    })
}

fn entering(
    wram: &[u8],
    Player {
        physical,
        active_beams,
    }: Player,
    sender: sound::EffectSender,
    content: &Content,
) -> Result<Input, Outcome> {
    let words = super::CannonWords::read(wram)?;
    if word(wram, 0x0998)? != 8
        || word(wram, 0x0a42)? != 0xe695
        || word(wram, 0x0e18)? != 0
        || words.movement != 0
        || hud::facing(wram)? != types::Facing::Right
        || word(wram, 0x09a6)? != 0
    {
        return Err(super::unsupported("observed ordinary standing Power visit"));
    }
    let pending = word(wram, 0x0b5e)?;
    let muzzle = |pose| {
        content
            .weapons
            .muzzle(pose)
            .map_err(|_| data_failure(Some(ORIGIN), "ordinary shot muzzle"))
    };
    Ok(Input {
        start: session::modes::WorkStart::Began,
        lock: types::RoomLock::Open,
        pad: types::PadHold::Released,
        clock: match word(wram, 0x0a78)? {
            0 => projectiles::CannonClock::Running,
            _ => projectiles::CannonClock::Stopped,
        },
        position: types::Position {
            x: movement::fixed(wram, source::SAMUS_X_POS, source::SAMUS_X_SUBPOS)?,
            y: movement::fixed(wram, source::SAMUS_Y_POS, source::SAMUS_Y_SUBPOS)?,
        },
        facing: hud::facing(wram)?,
        physical,
        drawn: player::controls::DrawnControls {
            sample: samus::last_draw_pad(wram)?,
        },
        stock: hud::stock_at_start(wram)?,
        moved_by: ::hud::MovedBy::Player,
        hud: Box::new(hud::decode_state(wram)?),
        later: None,
        pose: projectiles::PowerPose::Standing,
        active_beams,
        charge: word(wram, 0x0cd0)?,
        hyper: match word(wram, 0x0a76)? {
            0 => EquipmentActivity::Inactive,
            _ => EquipmentActivity::Active,
        },
        grapple: Some(match word(wram, 0x0d32)? {
            0xc4f0 => EquipmentActivity::Inactive,
            _ => EquipmentActivity::Active,
        }),
        pending_aim: if pending == 0 {
            None
        } else {
            Some(super::heading(pending & 255)?)
        },
        muzzle: muzzle(words.pose)?,
        previous_muzzle: muzzle(words.previous_pose)?.aim,
        muzzle_motion: projectiles::MuzzleMotion::Stationary,
        inheritance: super::inheritance(wram)?,
        camera: projectiles::ScreenOrigin(super::pair(wram, 0x0911, 0x0915)?),
        room: projectiles::RoomScreens(super::pair(wram, 0x07a9, 0x07ab)?),
        world: super::terrain(wram)?,
        sender,
    })
}

#[cfg(test)]
mod tests;
