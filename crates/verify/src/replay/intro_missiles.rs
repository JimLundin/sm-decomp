mod expected;
mod inputs;
mod observe;

use super::{
    Sources, cache_failure, compare::Observation, data_failure, index::Case, readers,
    result::Outcome,
};
use game::{
    production::{
        Bus, Production, ProjectileContent, ProjectileOutputs, Rules, Selection as Systems, System,
        intro_missile_scope::{Output, State},
        played::intro_missiles::{Content, ITEM},
    },
    weapons_projectiles_bridge::PowerContent,
};
use hud::Selection;
use oracle_record::FrameRecord;
use projectiles as w1;
use types::supplies::Stock;

pub(crate) use expected::{Expected, WeaponState};
pub(crate) use inputs::Inputs;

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
        if actual.0 != cut {
            return Err(data_failure(Some(cut), "missile record coordinate"));
        }
        Ok(frame)
    };
    let origin = read(first)?;
    let seed = seed(&origin)?;
    let world = super::weapons::terrain(&origin.wram)?;
    let schedule: Vec<_> = (first..=case.end.cut_inclusive).collect();
    let mut inputs = Inputs::new(inputs::Demo::load(rom)?, world, first);
    let observations = Expected::load(rom)?;
    let mut expected = Vec::with_capacity(schedule.len());
    let mut previous = None;
    let mut ended = false;
    for record in std::iter::once(Ok(origin)).chain(schedule.iter().skip(1).copied().map(read)) {
        let frame = record?;
        if ended {
            return Err(data_failure(Some(frame.index), "missile battle ended"));
        }
        if let Some(prior) = previous.as_ref() {
            ended = inputs::hidden(prior)? && inputs::hidden(&frame)?;
        }
        inputs.read(previous.as_ref(), &frame, &content)?;
        expected.push(observations.read(previous.as_ref(), &frame)?);
        previous = Some(frame);
    }

    let content = game::production::Content {
        projectiles: Some(ProjectileContent::IntroMissiles(Box::new(content))),
        ..game::production::Content::default()
    };
    let production = Production::admit_world(
        seed,
        Systems::from_fn(|system| system == System::Projectiles),
        content,
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "cinematic weapon admission"))?;
    Ok(readers::AdmittedCase {
        production,
        schedule,
        inputs: readers::InputReader::IntroMissiles(inputs),
        expected: readers::ExpectedReader::RecordedCuts(readers::CutTape {
            first,
            values: expected,
        }),
        actual: readers::ActualReader::IntroMissiles,
    })
}

fn seed(frame: &FrameRecord) -> Result<game::State, Outcome> {
    if !inputs::starts_demo(frame)? || word(frame, 0x0ccc)? != 0 || word(frame, 0x0cce)? != 0 {
        return Err(data_failure(
            Some(frame.index),
            "missile battle demo origin",
        ));
    }
    let mut fractions = enum_map::EnumMap::from_fn(|_| types::Pair {
        x: w1::PixelFraction(0),
        y: w1::PixelFraction(0),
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
        fraction.x = w1::PixelFraction(w(0x0b8c)?);
        fraction.y = w1::PixelFraction(w(0x0ba0)?);
    }
    let selection = match (word(frame, 0x09d2)?, word(frame, 0x0a04)? != 0) {
        (0, false) => Selection::None,
        (1, false) => Selection::Item(ITEM),
        (1, true) => Selection::OneShot(ITEM),
        _ => {
            return Err(data_failure(
                Some(frame.index),
                "cinematic missile selection",
            ));
        }
    };
    Ok(game::State {
        projectiles: Some(Box::new(w1::State::reset(fractions))),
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
    let world = production.world().ok_or_else(missing)?;
    let weapons = world.projectiles.as_deref().ok_or_else(missing)?;
    let Some(game::ModeState::Intro(game::IntroState::Missiles(state))) = &world.mode else {
        return Err(missing());
    };
    let mut observations =
        observe::weapon_state(weapons, (state.stock, state.selection, state.protection));
    observations.extend(observe::actual_output(output));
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
