use flow::modes::OpeningMusicState;
mod expected;
mod inputs;
mod observe;

use super::{
    Sources, cache_failure,
    compare::Observation,
    data_failure,
    index::{Borrowed, Case},
    readers,
    result::Outcome,
};
use crate::cache::CacheError;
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

pub(crate) fn admit(
    case: &Case<Borrowed>,
    sources: &Sources,
) -> Result<readers::AdmittedCase, Outcome> {
    let super::index::Start::CacheCut { frame: first } = case.start else {
        return Err(data_failure(None, "missile cache origin"));
    };
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let image = super::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let assets = super::cartridge::from_rom(&image)?;
    let content = weapon_content(assets)?;
    let offset =
        usize::try_from(first).map_err(|_| data_failure(Some(first), "missile row offset"))?;
    let mut records = cache.records().skip(offset);
    let origin = next_record(&mut records, first)?;
    let seed = seed(&origin)?;
    let world = super::weapons::terrain(&origin.wram)?;
    let schedule: Vec<u64> = (first..=case.end.cut_inclusive).collect();
    let tape = Inputs::new(inputs::Demo::load(rom)?, world, first);
    let observations = Expected::load(rom)?;
    let start = Recording::start(tape, schedule.len(), content, observations);
    let opening = start.record(origin)?;
    let recorded = schedule
        .iter()
        .skip(1)
        .copied()
        .map(|cut| next_record(&mut records, cut))
        .try_fold(opening, |state, cut| state.record(cut?))?;
    admitted(recorded, seed, schedule, first)
}

fn next_record(
    records: &mut impl Iterator<Item = Result<FrameRecord, CacheError>>,
    cut: u64,
) -> Result<FrameRecord, Outcome> {
    let frame = records
        .next()
        .ok_or_else(|| data_failure(Some(cut), "missile record cut"))?
        .map_err(|error| cache_failure(Some(cut), &error))?;
    if frame.index == cut {
        Ok(frame)
    } else {
        Err(data_failure(Some(cut), "missile record coordinate"))
    }
}

fn admitted(
    Recording {
        inputs,
        expected,
        content: weapon,
        ..
    }: Recording,
    seed: game::State<OpeningMusicState>,
    schedule: Vec<u64>,
    first: u64,
) -> Result<readers::AdmittedCase, Outcome> {
    Ok(readers::AdmittedCase {
        production: admit_weapons(seed, weapon)?,
        schedule,
        inputs: readers::InputReader::IntroMissiles(inputs),
        expected: readers::ExpectedReader::RecordedCuts(readers::CutTape::new(first, expected)),
        actual: readers::ActualReader::IntroMissiles,
    })
}

fn weapon_content(assets: data::assets::Content) -> Result<Content, Outcome> {
    let art = assets.intro_missile;
    let power = PowerContent::new(assets.projectiles)
        .map_err(|_| data_failure(None, "ordinary weapon content"))?;
    Content::new(art, power).map_err(|_| data_failure(None, "cinematic weapon content"))
}

fn admit_weapons(
    seed: game::State<OpeningMusicState>,
    weapon: Content,
) -> Result<Production, Outcome> {
    let production_content = game::production::Content {
        projectiles: Some(ProjectileContent::IntroMissiles(Box::new(weapon))),
        ..game::production::Content::default()
    };
    Production::admit_world(
        seed,
        types::set_of([System::Projectiles]),
        production_content,
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "cinematic weapon admission"))
}

enum BattleBoundary {
    Ongoing,
    Ended,
}

struct Recording {
    inputs: Inputs,
    expected: Vec<readers::ExpectedCut>,
    previous: Option<FrameRecord>,
    boundary: BattleBoundary,
    content: Content,
    observations: Expected,
}

impl Recording {
    fn start(inputs: Inputs, cuts: usize, content: Content, observations: Expected) -> Self {
        Self {
            inputs,
            expected: Vec::with_capacity(cuts),
            previous: None,
            boundary: BattleBoundary::Ongoing,
            content,
            observations,
        }
    }

    fn record(mut self, frame: FrameRecord) -> Result<Self, Outcome> {
        let boundary = match self.boundary {
            BattleBoundary::Ended => Err(data_failure(Some(frame.index), "missile battle ended")),
            BattleBoundary::Ongoing => boundary_after(self.previous.as_ref(), &frame),
        }?;
        self.inputs
            .read(self.previous.as_ref(), &frame, &self.content)?;
        self.expected
            .push(self.observations.read(self.previous.as_ref(), &frame)?);
        Ok(Self {
            inputs: self.inputs,
            expected: self.expected,
            previous: Some(frame),
            boundary,
            content: self.content,
            observations: self.observations,
        })
    }
}

fn boundary_after(
    previous: Option<&FrameRecord>,
    frame: &FrameRecord,
) -> Result<BattleBoundary, Outcome> {
    match previous {
        Some(prior) => hidden_twice(prior, frame),
        None => Ok(BattleBoundary::Ongoing),
    }
}

fn hidden_twice(prior: &FrameRecord, frame: &FrameRecord) -> Result<BattleBoundary, Outcome> {
    if inputs::visibility(prior)? == FightVisibility::Hidden
        && inputs::visibility(frame)? == FightVisibility::Hidden
    {
        Ok(BattleBoundary::Ended)
    } else {
        Ok(BattleBoundary::Ongoing)
    }
}

fn origin_fraction(
    frame: &FrameRecord,
    index: usize,
) -> Result<types::Pair<projectiles::PixelFraction>, Outcome> {
    let offset = index.saturating_mul(2);
    let w = |column: usize| word(frame, column.saturating_add(offset));
    if w(0x0c40)? != 0 || w(0x0c90)? != 0 {
        Err(data_failure(
            Some(frame.index),
            "cinematic weapon origin slots",
        ))
    } else {
        Ok(types::Pair {
            x: projectiles::PixelFraction(w(0x0b8c)?),
            y: projectiles::PixelFraction(w(0x0ba0)?),
        })
    }
}

fn seed(frame: &FrameRecord) -> Result<game::State<OpeningMusicState>, Outcome> {
    inputs::check_demo_origin(frame)?;
    let fractions = enum_map::EnumMap::try_from_fn(|slot| {
        origin_fraction(frame, enum_map::Enum::into_usize(slot))
    })?;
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
