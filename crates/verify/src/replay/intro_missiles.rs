mod expected;
mod inputs;
mod observe;

use super::{
    Sources, cache_failure, compare::Observation, data_failure, index::Case, readers,
    result::Outcome,
};
use game::{
    production::{
        Bus, Production, ProjectileContent, ProjectileOutputs, Rules, System,
        intro_missile_scope::{Output, State},
        played::intro_missiles::{Content, ITEM},
    },
    weapons_projectiles_bridge::PowerContent,
};
use hud::Selection;
use oracle_record::FrameRecord;
use scenes::intro::state::FightVisibility;
use types::supplies::Stock;

pub(crate) use expected::Expected;
pub(crate) use inputs::Inputs;
pub(crate) use observe::WeaponState;

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<readers::AdmittedCase, Outcome> {
    let super::index::Start::CacheCut { frame: first } = case.start else {
        return Err(data_failure(None, "missile cache origin"));
    };
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let image = super::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let assets = super::cartridge::from_rom(&image)?;
    let art = assets.intro_missile.clone();
    let power = PowerContent::new(assets.projectiles)
        .map_err(|_| data_failure(None, "ordinary weapon content"))?;
    let content =
        Content::new(art, power).map_err(|_| data_failure(None, "cinematic weapon content"))?;
    let offset =
        usize::try_from(first).map_err(|_| data_failure(Some(first), "missile row offset"))?;
    let mut records = cache.records().skip(offset);
    let mut read = |cut| {
        let (actual, frame) = records
            .next()
            .ok_or_else(|| data_failure(Some(cut), "missile record cut"))?
            .map_err(cache_failure(Some(cut)))?;
        if actual == oracle_record::lock::Frame(cut) {
            Ok(frame)
        } else {
            Err(data_failure(Some(cut), "missile record coordinate"))
        }
    };
    let origin = read(first)?;
    let seed = seed(&origin)?;
    let world = super::weapons::terrain(&origin.wram)?;
    let schedule: Vec<u64> = (first..=case.end.cut_inclusive).collect();
    let mut inputs = Inputs::new(inputs::Demo::load(rom)?, world, first);
    let observations = Expected::load(rom)?;
    let mut expected = Vec::with_capacity(schedule.len());
    let mut previous = None;
    let mut boundary = BattleBoundary::Ongoing;
    for record in std::iter::once(Ok(origin)).chain(schedule.iter().skip(1).copied().map(read)) {
        let frame = record?;
        if matches!(boundary, BattleBoundary::Ended) {
            return Err(data_failure(Some(frame.index), "missile battle ended"));
        }
        if let Some(prior) = previous.as_ref()
            && inputs::visibility(prior)? == FightVisibility::Hidden
            && inputs::visibility(&frame)? == FightVisibility::Hidden
        {
            boundary = BattleBoundary::Ended;
        }
        inputs.read(previous.as_ref(), &frame, &content)?;
        expected.push(observations.read(previous.as_ref(), &frame)?);
        previous = Some(frame);
    }

    let production_content = game::production::Content {
        projectiles: Some(ProjectileContent::IntroMissiles(Box::new(content))),
        ..game::production::Content::default()
    };
    let production = Production::admit_world(
        seed,
        types::set_of([System::Projectiles]),
        production_content,
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "cinematic weapon admission"))?;
    Ok(readers::AdmittedCase {
        production,
        schedule,
        inputs: readers::InputReader::IntroMissiles(inputs),
        expected: readers::ExpectedReader::RecordedCuts(readers::CutTape::new(first, expected)),
        actual: readers::ActualReader::IntroMissiles,
    })
}

enum BattleBoundary {
    Ongoing,
    Ended,
}

fn seed(frame: &FrameRecord) -> Result<game::State, Outcome> {
    inputs::check_demo_origin(frame)?;
    let mut fractions = enum_map::EnumMap::from_fn(|_| types::Pair {
        x: projectiles::PixelFraction(0),
        y: projectiles::PixelFraction(0),
    });
    for (index, fraction) in fractions.values_mut().enumerate() {
        let offset = index.saturating_mul(2);
        let w = |column: usize| word(frame, column.saturating_add(offset));
        if w(0x0c40)? != 0 || w(0x0c90)? != 0 {
            return Err(data_failure(
                Some(frame.index),
                "cinematic weapon origin slots",
            ));
        }
        fraction.x = projectiles::PixelFraction(w(0x0b8c)?);
        fraction.y = projectiles::PixelFraction(w(0x0ba0)?);
    }
    let selection = match (word(frame, 0x09d2)?, word(frame, 0x0a04)?) {
        (0, 0) => Ok(Selection::None),
        (1, 0) => Ok(Selection::Item(ITEM)),
        (1, _) => Ok(Selection::OneShot(ITEM)),
        _ => Err(data_failure(
            Some(frame.index),
            "cinematic missile selection",
        )),
    }?;
    Ok(game::State {
        projectiles: Some(Box::new(projectiles::State::reset(fractions))),
        mode: Some(game::ModeState::Intro(game::IntroState::Missiles(
            Box::new(State {
                stock: Stock {
                    count: word(frame, 0x09c6)?,
                    capacity: word(frame, 0x09c8)?,
                },
                selection,
                protection: word(frame, 0x18ac)?,
                pending: None,
            }),
        ))),
        ..game::State::default()
    })
}

pub(crate) fn actual(
    production: &Production,
    output: Option<&Output>,
) -> Result<Vec<Observation>, Outcome> {
    let missing = || data_failure(None, "cinematic weapon owned scope");
    let world = production.world();
    let weapons = world.projectiles.as_deref().ok_or_else(missing)?;
    let Some(game::ModeState::Intro(game::IntroState::Missiles(state))) = &world.mode else {
        return Err(missing());
    };
    let mut observations = observe::weapon_state(WeaponState {
        shots: weapons,
        stock: state.stock,
        selection: state.selection,
        protection: state.protection,
    })?;
    observations.extend(observe::actual_output(output)?);
    Ok(observations)
}

pub(crate) fn actual_turn(
    production: &Production,
    bus: Bus,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ProjectileOutputs::IntroMissiles(output)) = bus.projectiles else {
        return Err(data_failure(Some(cut), "cinematic weapon output"));
    };
    actual(production, Some(&output))
}

fn word(frame: &FrameRecord, address: usize) -> Result<u16, Outcome> {
    super::weapons::word(&frame.wram, address)
}
