use super::{Content, Observation, word};
use crate::replay::{
    Sources, cartridge, data_failure, hud,
    index::{
        Borrowed, Case, CaseKind, Checkpoints, ContentProvider, ExpectedProvider, InputProvider,
        Responsibility, Start,
    },
    movement,
    played::{platform, samus, shaft_sound},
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

pub(crate) fn is_valid_for(case: &Case<Borrowed>) -> bool {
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
    let Prepared {
        production,
        input,
        content,
    } = prepare(&origin, imported)?;
    let expected = Expected { cache, content };
    Ok(AdmittedCase {
        production,
        inputs: InputReader::Power(CutTape::new(LAUNCH, Vec::from([input]))),
        expected: ExpectedReader::Power(Box::new(expected)),
        actual: ActualReader::Power,
        schedule: Vec::from([LAUNCH]),
    })
}

struct Prepared {
    production: Production,
    input: Input,
    content: Content,
}

fn prepare(
    origin: &FrameRecord,
    imported: cartridge::ContentWithPlaces,
) -> Result<Prepared, Outcome> {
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
        shaft_sound::seed(wram)?,
    )
    .map_err(|_| data_failure(Some(ORIGIN), "held room sound"))?;
    let content = Content::from_import(imported)?;
    let shots = super::seed(wram, &content)?;
    let input = entering(wram, player, sender, &content)?;
    let production = admit_shots(shots, &content)?;
    Ok(Prepared {
        production,
        input,
        content,
    })
}

fn admit_shots(shots: projectiles::State, content: &Content) -> Result<Production, Outcome> {
    Production::admit(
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
    .map_err(|_| data_failure(Some(ORIGIN), "ordinary shot admission"))
}

#[derive(Clone, Copy)]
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
    if bindings != live.profile.controls || has_unrecognized_binding(&bindings) {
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

fn has_unrecognized_binding(bindings: &types::save_files::ControlBindings) -> bool {
    bindings
        .values()
        .any(|binding| matches!(binding, types::save_files::Binding::Unrecognized(_)))
}

fn standing(wram: &[u8]) -> Result<super::CannonWords, Outcome> {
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
    Ok(words)
}

fn cannon_clock(wram: &[u8]) -> Result<projectiles::CannonClock, Outcome> {
    Ok(match word(wram, 0x0a78)? {
        0 => projectiles::CannonClock::Running,
        _ => projectiles::CannonClock::Stopped,
    })
}

fn position(wram: &[u8]) -> Result<types::Position, Outcome> {
    Ok(types::Position {
        x: movement::fixed(wram, source::SAMUS_X_POS, source::SAMUS_X_SUBPOS)?,
        y: movement::fixed(wram, source::SAMUS_Y_POS, source::SAMUS_Y_SUBPOS)?,
    })
}

pub(super) const fn activity(word: u16, inactive: u16) -> EquipmentActivity {
    if word == inactive {
        EquipmentActivity::Inactive
    } else {
        EquipmentActivity::Active
    }
}

fn aim(pending: u16) -> Result<Option<types::weapons::FiringDirection>, Outcome> {
    if pending == 0 {
        Ok(None)
    } else {
        super::heading(pending & 255).map(Some)
    }
}

fn muzzle(content: &Content, pose: data::pose::PoseId) -> Result<projectiles::Muzzle, Outcome> {
    content
        .weapons
        .muzzle(pose)
        .map_err(|_| data_failure(Some(ORIGIN), "ordinary shot muzzle"))
}

fn entering(
    wram: &[u8],
    player: Player,
    sender: sound::EffectSender,
    content: &Content,
) -> Result<Input, Outcome> {
    let words = standing(wram)?;
    let pending = word(wram, 0x0b5e)?;
    Ok(Input {
        start: session::modes::WorkStart::Began,
        lock: types::RoomLock::Open,
        pad: types::PadHold::Released,
        clock: cannon_clock(wram)?,
        position: position(wram)?,
        facing: hud::facing(wram)?,
        physical: player.physical,
        drawn: player::controls::DrawnControls {
            sample: samus::last_draw_pad(wram)?,
        },
        stock: hud::stock_at_start(wram)?,
        moved_by: ::hud::MovedBy::Player,
        hud: Box::new(hud::decode_state(wram)?),
        later: None,
        pose: projectiles::PowerPose::Standing,
        active_beams: player.active_beams,
        charge: word(wram, 0x0cd0)?,
        hyper: activity(word(wram, 0x0a76)?, 0),
        grapple: Some(activity(word(wram, 0x0d32)?, 0xc4f0)),
        pending_aim: aim(pending)?,
        muzzle: muzzle(content, words.pose)?,
        previous_muzzle: muzzle(content, words.previous_pose)?.aim,
        muzzle_motion: projectiles::MuzzleMotion::Stationary,
        inheritance: super::inheritance(wram)?,
        camera: projectiles::ScreenOrigin(super::pair(wram, 0x0911, 0x0915)?),
        room: projectiles::RoomScreens(super::pair(wram, 0x07a9, 0x07ab)?),
        world: super::terrain(wram)?,
        sender,
    })
}

#[cfg(test)]
pub(crate) mod tests;
