use super::compare::Observation;
use super::index::{
    Borrowed, Case, Checkpoints, ExpectedProvider, FixtureFile, InputProvider, Responsibility,
    Start,
};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader, Projection,
    record,
};
use super::result::Outcome;
use super::{Sources, appearance, camera, data_failure, production_failure, progress, weapons};
use crate::cache::Cache;
use flow::modes::OpeningMusicState;
use game::production::escape_departure;

use game::production::{
    self, Bus, Content, FrameInput, Production, ProjectileContent, ProjectileOutputs, Rules,
    Selection, System,
};
use game::production::{SceneContent, SceneFrame};

use oracle_record::FrameRecord;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ObservedCut {
    row: String,
    cut: u64,
    preceding_wram_sha256: String,
}

impl ObservedCut {
    fn is_valid(&self, case: &Case<Borrowed>) -> bool {
        self.row == case.row
            && self.cut > 0
            && super::index::is_valid_hash(&self.preceding_wram_sha256)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Witness {
    WallCells {
        source: ObservedCut,
        wall: player::movement::WallTest,
        reached: Vec<types::Touch>,
    },
    CameraFollow {
        source: ObservedCut,
    },
    DoorVisits {
        inputs: FixtureFile,
        actors: Vec<u8>,
    },
}

impl Witness {
    pub(crate) fn is_valid_for(case: &Case<Borrowed>) -> bool {
        (case.expectations.provider == ExpectedProvider::WitnessedRecordCache)
            == case.ordinary_witness.is_some()
            && !matches!(case.ordinary_witness.as_ref(), Some(witness) if !witness.is_witness_for(case))
    }

    fn is_witness_for(&self, case: &Case<Borrowed>) -> bool {
        match self {
            Self::WallCells {
                source, reached, ..
            } => {
                source.is_valid(case)
                    && case.expectations.output_cut == Some(source.cut)
                    && !reached.is_empty()
                    && reached.iter().copied().all(can_project_cell)
            }
            Self::CameraFollow { source } => {
                source.is_valid(case)
                    && case.end.cut_inclusive == source.cut
                    && case.first_cut() == Some(source.cut)
            }
            Self::DoorVisits { inputs, actors } => {
                inputs.is_valid() && super::shot_drawing::has_valid_slots(actors)
            }
        }
    }

    pub(crate) fn qualify_origin(&self, cache: &mut Cache) -> Result<(), Outcome> {
        let (Self::CameraFollow { source } | Self::WallCells { source, .. }) = self else {
            return Ok(());
        };
        let cut = source
            .cut
            .checked_sub(1)
            .ok_or_else(|| data_failure(None, "missing observed predecessor"))?;
        let prior = record(cache, cut)?;
        if crate::lock::Sha256::of(&prior.wram).to_string() == source.preceding_wram_sha256 {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "observed predecessor WRAM"))
        }
    }
}

const fn can_project_cell(touch: types::Touch) -> bool {
    touch.cell.x.checked_mul(16).is_some() && touch.cell.y.checked_mul(16).is_some()
}

enum InputContext {
    DoorVisits {
        content: Box<weapons::Content>,
        tape: CutTape<weapons::Input>,
    },
    ShotDrawing {
        content: Box<weapons::Content>,
        tape: CutTape<super::shot_drawing::InputCut>,
    },
    Camera,
    Appearance(Box<appearance::Content>),
    Progress,
    ColourEffects(Box<data::assets::zebes::Zebes>),
    Explosion {
        requested: u16,
    },
    Departure,
}

enum ExpectedContext {
    Weapons,
    ShotDrawing(CutTape<super::shot_drawing::ExpectedCut>),
    Camera,
    Appearance,
    Progress,
    ColourEffects,
    Explosion { requested: u16 },
    Departure,
}

impl InputContext {
    fn expected(
        &self,
        case: &Case<Borrowed>,
        sources: &Sources,
    ) -> Result<ExpectedContext, Outcome> {
        Ok(match self {
            Self::DoorVisits { .. } => ExpectedContext::Weapons,
            Self::ShotDrawing { .. } => {
                ExpectedContext::ShotDrawing(super::shot_drawing::ExpectedCut::load(
                    case,
                    &sources.native,
                    &case.fixture_pair()?.expected,
                )?)
            }
            Self::Camera => ExpectedContext::Camera,
            Self::Appearance(_) => ExpectedContext::Appearance,
            Self::Progress => ExpectedContext::Progress,
            Self::ColourEffects(_) => ExpectedContext::ColourEffects,
            &Self::Explosion { requested } => ExpectedContext::Explosion { requested },
            Self::Departure => ExpectedContext::Departure,
        })
    }

    fn weapons(&self, cut: u64) -> Result<&weapons::Content, Outcome> {
        let (Self::DoorVisits { content, .. } | Self::ShotDrawing { content, .. }) = self else {
            return Err(data_failure(Some(cut), "recorded weapons content"));
        };
        Ok(content)
    }

    fn appearance(&self, cut: Option<u64>) -> Result<&appearance::Content, Outcome> {
        let Self::Appearance(content) = self else {
            return Err(data_failure(cut, "recorded appearance content"));
        };
        Ok(content)
    }

    fn colour_effects(&self, cut: u64) -> Result<&data::assets::zebes::Zebes, Outcome> {
        let Self::ColourEffects(content) = self else {
            return Err(data_failure(Some(cut), "recorded colour effects content"));
        };
        Ok(content)
    }
}

struct Frames {
    cache: Box<Cache>,
    last: Option<FramePair>,
}

struct FramePair {
    prior: FrameRecord,
    current: FrameRecord,
}

impl Frames {
    fn current(&mut self, cut: u64) -> Result<FrameRecord, Outcome> {
        record(&mut self.cache, cut)
    }

    fn pair(&mut self, cut: u64) -> Result<&FramePair, Outcome> {
        let prior = match self.last.take() {
            Some(FramePair { current, .. }) if current.index.checked_add(1) == Some(cut) => current,
            _ => preceding(&mut self.cache, cut)?,
        };
        let current = record(&mut self.cache, cut)?;
        Ok(self.last.insert(FramePair { prior, current }))
    }
}

pub(crate) struct Inputs {
    frames: Frames,
    recipe: InputContext,
}

pub(crate) struct Expected {
    semantic_count: usize,
    output_count: usize,
    frames: Frames,
    recipe: ExpectedContext,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Actual {
    Weapons,
    ShotDrawing,
    Camera,
    Appearance,
    Progress,
    ColourEffects,
    Explosion,
    Departure,
}

struct RecipeSeed {
    world: Box<game::State<OpeningMusicState>>,
    selected_systems: Selection,
}

struct Recipe {
    source: InputContext,
    actual: Actual,
    seed: RecipeSeed,
    content: Content,
    rules: Rules,
}

fn weapons_recipe(
    wram: &[u8],
    sources: &Sources,
    case: &Case<Borrowed>,
    cache: &mut Cache,
) -> Result<Recipe, Outcome> {
    let content = Box::new(weapons::Content::load(&sources.rom)?);
    let seed = RecipeSeed {
        world: Box::new(game::State {
            projectiles: Some(Box::new(weapons::seed(wram, &content)?)),
            ..game::State::default()
        }),
        selected_systems: types::set_of([System::Projectiles]),
    };
    let production_content = production::Content {
        projectiles: Some(ProjectileContent::Ordinary(Box::new(
            content.weapons.clone(),
        ))),
        ..production::Content::default()
    };
    let WeaponSource { source, actual } = if case.inputs == InputProvider::ScopedShotDrawing {
        shot_drawing_source(case, sources, content)?
    } else {
        door_visit_source(case, sources, cache, content)?
    };
    Ok(Recipe {
        source,
        actual,
        seed,
        content: production_content,
        rules: Rules::default(),
    })
}

struct WeaponSource {
    source: InputContext,
    actual: Actual,
}

fn shot_drawing_source(
    case: &Case<Borrowed>,
    sources: &Sources,
    content: Box<weapons::Content>,
) -> Result<WeaponSource, Outcome> {
    let fixtures = case.fixture_pair()?;
    Ok(WeaponSource {
        source: InputContext::ShotDrawing {
            content,
            tape: super::shot_drawing::InputCut::load(
                case,
                &sources.native,
                &fixtures.inputs,
                fixtures
                    .door_slots()
                    .ok_or_else(|| data_failure(None, "shot door roster"))?,
            )?,
        },
        actual: Actual::ShotDrawing,
    })
}

fn door_visit_source(
    case: &Case<Borrowed>,
    sources: &Sources,
    cache: &mut Cache,
    content: Box<weapons::Content>,
) -> Result<WeaponSource, Outcome> {
    let window = case.cache_window()?;
    let &first = window.cuts.start();
    let Some(Witness::DoorVisits { inputs, actors }) = case.ordinary_witness() else {
        return Err(data_failure(None, "ordinary door visit source"));
    };
    let observed = super::shot_drawing::InputCut::load(case, &sources.native, inputs, actors)?;
    let visits = window
        .cuts
        .map(|cut| door_visit(&observed, cache, cut, &content))
        .collect::<Result<Vec<weapons::Input>, Outcome>>()?;
    Ok(WeaponSource {
        source: InputContext::DoorVisits {
            content,
            tape: CutTape::new(first, visits),
        },
        actual: Actual::Weapons,
    })
}

fn door_visit(
    observed: &CutTape<super::shot_drawing::InputCut>,
    cache: &mut Cache,
    cut: u64,
    content: &weapons::Content,
) -> Result<weapons::Input, Outcome> {
    observed
        .at(cut)?
        .ordinary(&preceding(cache, cut)?.wram, content)
}

fn scene_seed(world: game::State<OpeningMusicState>) -> RecipeSeed {
    RecipeSeed {
        world: Box::new(world),
        selected_systems: types::set_of([System::Scene]),
    }
}

fn scene_content(scene: SceneContent) -> Content {
    production::Content {
        scene: Some(scene),
        ..production::Content::default()
    }
}

fn departure_recipe(
    case: &Case<Borrowed>,
    sources: &Sources,
    start: &FrameRecord,
) -> Result<Recipe, Outcome> {
    if case.inputs == InputProvider::DepartureCuts {
        let super::played::explosion::DepartureSeed {
            world: seed,
            content: departure,
        } = super::played::explosion::seed(&sources.rom, start)?;
        Ok(Recipe {
            source: InputContext::Departure,
            actual: Actual::Departure,
            seed: scene_seed(seed),
            content: scene_content(SceneContent::Departure(Box::new(departure))),
            rules: Rules::default(),
        })
    } else {
        Err(data_failure(None, "departure provider contract"))
    }
}

fn appearance_recipe(wram: &[u8], sources: &Sources) -> Result<Recipe, Outcome> {
    let content = Box::new(appearance::Content::load(&sources.rom)?);
    let world = game::State {
        appearance: Some(appearance::seed(wram, &content)?),
        ..game::State::default()
    };
    let clips = production::Content {
        appearance: Some(Box::new(content.model.clone())),
        ..production::Content::default()
    };
    Ok(Recipe {
        source: InputContext::Appearance(content),
        actual: Actual::Appearance,
        seed: RecipeSeed {
            world: Box::new(world),
            selected_systems: types::set_of([System::Appearance]),
        },
        content: clips,
        rules: Rules::default(),
    })
}

fn recipe(
    case: &Case<Borrowed>,
    start: &FrameRecord,
    sources: &Sources,
    cache: &mut Cache,
) -> Result<Recipe, Outcome> {
    let wram = &start.wram;
    match case.responsibilities.as_slice() {
        [Responsibility::Weapons, Responsibility::Contact] => {
            weapons_recipe(wram, sources, case, cache)
        }
        [Responsibility::Camera] => camera_recipe(wram),
        [Responsibility::Appearance] => appearance_recipe(wram, sources),
        [Responsibility::ColourEffects] => colour_effects_recipe(case, sources, start),
        [Responsibility::Explosion] => explosion_recipe(case, sources, start),
        [Responsibility::Departure] => departure_recipe(case, sources, start),
        [Responsibility::Progress] => progress_recipe(wram),
        _ => Err(data_failure(None, "recorded production recipe")),
    }
}

fn camera_recipe(wram: &[u8]) -> Result<Recipe, Outcome> {
    let world = game::State {
        camera: Some(camera::seed(wram)?),
        ..game::State::default()
    };
    Ok(Recipe {
        source: InputContext::Camera,
        actual: Actual::Camera,
        seed: RecipeSeed {
            world: Box::new(world),
            selected_systems: types::set_of([System::Camera]),
        },
        content: production::Content::default(),
        rules: Rules::default(),
    })
}

fn colour_effects_recipe(
    case: &Case<Borrowed>,
    sources: &Sources,
    start: &FrameRecord,
) -> Result<Recipe, Outcome> {
    if case.inputs == InputProvider::FlightFinishedFrames {
        let super::zebes::FlightSeed {
            world: state,
            content: flight,
        } = super::zebes::seed_state(&sources.rom, start)?;
        let content = scene_content(SceneContent::Zebes(Box::new(flight.clone())));
        Ok(Recipe {
            source: InputContext::ColourEffects(Box::new(flight)),
            actual: Actual::ColourEffects,
            seed: scene_seed(state),
            content,
            rules: Rules::default(),
        })
    } else {
        Err(data_failure(None, "colour effects provider contract"))
    }
}

fn explosion_recipe(
    case: &Case<Borrowed>,
    sources: &Sources,
    start: &FrameRecord,
) -> Result<Recipe, Outcome> {
    if case.inputs == InputProvider::StationFinishedFrames {
        let super::played::explosion::DepartureSeed {
            world: seed,
            content: departure,
        } = super::played::explosion::seed(&sources.rom, start)?;
        Ok(Recipe {
            source: InputContext::Explosion {
                requested: super::explosion::scoped::requested(start)?,
            },
            actual: Actual::Explosion,
            seed: scene_seed(seed),
            content: scene_content(SceneContent::Departure(Box::new(departure))),
            rules: Rules::default(),
        })
    } else {
        Err(data_failure(None, "station provider contract"))
    }
}

fn progress_recipe(wram: &[u8]) -> Result<Recipe, Outcome> {
    Ok(Recipe {
        source: InputContext::Progress,
        actual: Actual::Progress,
        seed: RecipeSeed {
            world: Box::new(game::State {
                progress: Some(progress::decode(wram)?),
                ..game::State::default()
            }),
            selected_systems: types::set_of([System::Progress]),
        },
        content: production::Content::default(),
        rules: game::production::Rules {
            progress: session::progress::Rules::reference(),
            ..game::production::Rules::default()
        },
    })
}

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "recorded recipe start"));
    };
    let mut inputs = case_cache(case, sources)?;
    let expected = case_cache(case, sources)?;
    if let Some(witness) = case.ordinary_witness() {
        witness.qualify_origin(&mut inputs)?;
    }
    let seed_record = record(&mut inputs, frame)?;
    if case.responsibilities == [Responsibility::Progress] {
        progress::validate_watches(inputs.watched())?;
    }
    let Recipe {
        source: recipe,
        actual,
        seed,
        content,
        rules,
    } = recipe(case, &seed_record, sources, &mut inputs)?;
    let production = Production::admit(seed.world, seed.selected_systems, content, rules)
        .map_err(|_| data_failure(Some(frame), "recorded production admission"))?;
    check_checkpoint(case, &production, frame)?;
    let input = Box::new(Inputs {
        frames: Frames {
            cache: inputs,
            last: None,
        },
        recipe,
    });
    let expectation = expectation(case, sources, expected, &input.recipe)?;
    Ok(AdmittedCase {
        production,
        inputs: InputReader::Recorded(input),
        expected: ExpectedReader::Recorded(expectation),
        actual: ActualReader::Recorded(actual),
        schedule: schedule(case, frame)?,
    })
}

fn case_cache(case: &Case<Borrowed>, sources: &Sources) -> Result<Box<Cache>, Outcome> {
    Ok(Box::new(super::row_cache(
        sources,
        &case.row,
        case.end.cut_inclusive,
    )?))
}

fn check_checkpoint(
    case: &Case<Borrowed>,
    production: &Production,
    frame: u64,
) -> Result<(), Outcome> {
    if case.checkpoints == Checkpoints::Required {
        let _ = production
            .save()
            .map_err(|_| Outcome::CheckpointFailure { cut: frame })?;
    }
    Ok(())
}

fn expectation(
    case: &Case<Borrowed>,
    sources: &Sources,
    expected: Box<Cache>,
    recipe: &InputContext,
) -> Result<Box<Expected>, Outcome> {
    Ok(Box::new(Expected {
        semantic_count: case.expectations.fields.len(),
        output_count: case.expectations.outputs.len(),
        frames: Frames {
            cache: expected,
            last: None,
        },
        recipe: recipe.expected(case, sources)?,
    }))
}

fn schedule(case: &Case<Borrowed>, frame: u64) -> Result<Vec<u64>, Outcome> {
    Ok((frame
        .checked_add(1)
        .ok_or_else(|| data_failure(Some(frame), "recorded start range"))?
        ..=case.end.cut_inclusive)
        .collect())
}

fn preceding(cache: &mut Cache, cut: u64) -> Result<oracle_record::FrameRecord, Outcome> {
    record(
        cache,
        cut.checked_sub(1)
            .ok_or_else(|| data_failure(Some(cut), "recorded preceding cut"))?,
    )
}

impl Inputs {
    pub(crate) fn advance(
        &mut self,
        production: &mut Production,
        cut: u64,
    ) -> Result<Bus, Outcome> {
        let frames = &mut self.frames;
        match &self.recipe {
            InputContext::DoorVisits { tape, .. } => advance_door_visit(production, tape, cut),
            InputContext::ShotDrawing { content, tape } => preceding(&mut frames.cache, cut)
                .and_then(|prior| tape.at(cut)?.advance(&prior.wram, content, production)),
            InputContext::Camera => advance_camera(frames, production, cut),
            InputContext::Appearance(content) => {
                advance_appearance(frames, content, production, cut)
            }
            InputContext::Progress => advance_progress(frames, production, cut),
            InputContext::ColourEffects(_) => advance_colours(frames, production, cut),
            InputContext::Explosion { .. } | InputContext::Departure => {
                advance_departure(frames, production, cut)
            }
        }
    }
}

fn advanced(
    outputs: Result<Bus, game::production::ProductionFault>,
    cut: u64,
) -> Result<Bus, Outcome> {
    outputs.map_err(|fault| production_failure(cut, fault))
}

fn advance_progress(
    frames: &mut Frames,
    production: &mut Production,
    cut: u64,
) -> Result<Bus, Outcome> {
    let input = progress::input(&record(&mut frames.cache, cut)?);
    advanced(production.advance(input.as_slice().into()), cut)
}

fn advance_colours(
    frames: &mut Frames,
    production: &mut Production,
    cut: u64,
) -> Result<Bus, Outcome> {
    let cadence = super::zebes::cadence(&record(&mut frames.cache, cut)?);
    advanced(production.advance(SceneFrame::Zebes(cadence).into()), cut)
}

fn advance_door_visit(
    production: &mut Production,
    tape: &CutTape<weapons::Input>,
    cut: u64,
) -> Result<Bus, Outcome> {
    let input = tape.at(cut)?;
    advanced(
        production.advance(
            game::production::weapons::Opportunity {
                input: &input.update,
                world: &input.world,
                contacts: &input.opportunities,
            }
            .into(),
        ),
        cut,
    )
}

fn advance_camera(
    frames: &mut Frames,
    production: &mut Production,
    cut: u64,
) -> Result<Bus, Outcome> {
    let pair = frames.pair(cut)?;
    camera::validate_step(&pair.prior.wram, &pair.current.wram)?;
    let input = camera::input(&pair.prior.wram)?;
    advanced(
        production.advance(FrameInput {
            camera: Some(input.frame()),
            ..FrameInput::default()
        }),
        cut,
    )
}

fn advance_appearance(
    frames: &mut Frames,
    content: &appearance::Content,
    production: &mut Production,
    cut: u64,
) -> Result<Bus, Outcome> {
    let pair = frames.pair(cut)?;
    appearance::validate_step(&pair.prior.wram, &pair.current.wram)?;
    let input = appearance::input(&pair.prior.wram, content)?;
    advanced(
        production.advance(FrameInput {
            appearance: Some(game::production::ObservedAppearance {
                frame: &input,
                waiting: appearance::sounds_waiting(&pair.prior.wram)?,
            }),
            ..FrameInput::default()
        }),
        cut,
    )
}

fn advance_departure(
    frames: &mut Frames,
    production: &mut Production,
    cut: u64,
) -> Result<Bus, Outcome> {
    let pair = frames.pair(cut)?;
    let timing = super::explosion::timing(&pair.prior, &pair.current)?;
    advanced(
        production.advance(
            SceneFrame::Departure(&game::production::played::departure::Input::Scene(timing))
                .into(),
        ),
        cut,
    )
}

impl Expected {
    pub(crate) fn read(&mut self, inputs: &Inputs, cut: u64) -> Result<ExpectedCut, Outcome> {
        let source = &inputs.recipe;
        let fields = match &self.recipe {
            ExpectedContext::ShotDrawing(tape) => super::shot_drawing::ExpectedCut::read(
                tape,
                &self.frames.current(cut)?.wram,
                source.weapons(cut)?,
                cut,
            )?,
            ExpectedContext::Weapons => {
                weapons::expected(&self.frames.current(cut)?.wram, source.weapons(cut)?)?
            }
            ExpectedContext::Camera => camera::expected(&self.frames.current(cut)?.wram)?,
            ExpectedContext::Appearance => appearance::expected(
                &self.frames.current(cut)?.wram,
                source.appearance(Some(cut))?,
            )?,
            ExpectedContext::Progress => progress::expected(&self.frames.current(cut)?.wram)?,
            ExpectedContext::ColourEffects => super::colour_effects::expected(
                &self.frames.current(cut)?.wram,
                source.colour_effects(cut)?,
            )?,
            &ExpectedContext::Explosion { requested } => {
                let pair = self.frames.pair(cut)?;
                super::explosion::scoped::expected(requested, &pair.prior, &pair.current)?
            }
            ExpectedContext::Departure => {
                super::departure::scoped::expected(&self.frames.current(cut)?)?
            }
        };
        Ok(ExpectedCut {
            semantics: fields.iter().take(self.semantic_count).cloned().collect(),
            fields,
            semantic_count: self.semantic_count,
            output_count: self.output_count,
            replies: 0,
        })
    }
}

fn zebes_colours(
    state: &escape_departure::State,
    cut: Option<u64>,
) -> Result<Vec<Observation>, Outcome> {
    let escape_departure::State::Zebes(zebes) = state else {
        return Err(data_failure(cut, "recorded Zebes state"));
    };
    super::colour_effects::actual(zebes)
}

fn station(production: &Production) -> Result<&data::assets::explosion::Station, Outcome> {
    match production.content().scene.as_ref() {
        Some(SceneContent::Departure(departure)) => Ok(&departure.station),
        _ => Err(data_failure(None, "recorded station content")),
    }
}

fn explosion(production: &Production, output: &Bus, cut: u64) -> Result<Vec<Observation>, Outcome> {
    let Some(escape_departure::Output::Explosion(explosion)) = output.escape() else {
        return Err(data_failure(Some(cut), "recorded explosion scope"));
    };
    super::explosion::scoped::actual(production, Some(explosion), station(production)?)
}

impl Actual {
    pub(crate) fn accept(
        self,
        source: &Inputs,
        production: &Production,
        Projection { outputs, cut }: Projection,
    ) -> Result<Vec<Observation>, Outcome> {
        match (self, production.state(), &outputs) {
            (actual @ (Self::Weapons | Self::ShotDrawing), world, bus) => {
                actual.projectile(world, bus.projectiles.as_ref(), cut)
            }
            (actual @ (Self::Camera | Self::Appearance | Self::Progress), _, _) => {
                actual.initial(source, production)
            }
            (Self::ColourEffects, _, output)
                if matches!(output.escape(), Some(escape_departure::Output::Zebes(_))) =>
            {
                let state = production
                    .escape()
                    .ok_or_else(|| data_failure(Some(cut), "flight scope"))?;
                zebes_colours(state, Some(cut))
            }
            (Self::Explosion, _, output) => explosion(production, output, cut),
            (Self::Departure, _, output)
                if matches!(
                    output.escape(),
                    Some(
                        escape_departure::Output::Explosion(_) | escape_departure::Output::Zebes(_)
                    )
                ) =>
            {
                super::departure::scoped::actual(production)
            }
            _ => Err(data_failure(Some(cut), "recorded actual scope")),
        }
    }

    fn projectile(
        self,
        world: &game::State<OpeningMusicState>,
        output: Option<&ProjectileOutputs>,
        cut: u64,
    ) -> Result<Vec<Observation>, Outcome> {
        let state = world
            .projectiles
            .as_deref()
            .ok_or_else(|| data_failure(Some(cut), "recorded projectile state"))?;
        match (self, output) {
            (Self::Weapons, Some(ProjectileOutputs::Contact(outputs))) => {
                weapons::actual(state, outputs)
            }
            (Self::ShotDrawing, Some(ProjectileOutputs::Drawing(outputs))) => {
                super::shot_drawing::actual(state, outputs, cut)
            }
            _ => Err(data_failure(Some(cut), "recorded projectile outputs")),
        }
    }

    pub(crate) fn initial(
        self,
        source: &Inputs,
        production: &Production,
    ) -> Result<Vec<Observation>, Outcome> {
        match (self, production.state()) {
            (Self::Weapons, world) => world
                .projectiles
                .as_deref()
                .ok_or_else(|| data_failure(None, "recorded projectile state"))
                .and_then(weapons::initial),
            (Self::ShotDrawing, world) => world
                .projectiles
                .as_deref()
                .ok_or_else(|| data_failure(None, "recorded projectile state"))
                .and_then(super::shot_drawing::held),
            (Self::Camera, world) => world
                .camera
                .as_ref()
                .map(camera::initial)
                .ok_or_else(|| data_failure(None, "recorded camera state")),
            (Self::Appearance, world) => world
                .appearance
                .as_ref()
                .ok_or_else(|| data_failure(None, "recorded appearance state"))
                .and_then(|state| appearance::actual(state, source.recipe.appearance(None)?)),
            (Self::Progress, world) => world
                .progress
                .as_ref()
                .ok_or_else(|| data_failure(None, "recorded progress state"))
                .and_then(progress::actual),
            (Self::ColourEffects, _) => zebes_colours(
                production
                    .escape()
                    .ok_or_else(|| data_failure(None, "flight scope"))?,
                None,
            ),
            (Self::Explosion, _) => {
                super::explosion::scoped::actual(production, None, station(production)?)
            }
            (Self::Departure, _) => super::departure::scoped::actual(production),
        }
    }
}

#[test]
#[ignore = "pinned record cache"]
fn frame_pairs_follow_seeks_and_retries() -> Result<(), Outcome> {
    let sources = super::played::tests::sources();
    let cache = super::row_cache(&sources, "chain-any-0011-DF45", 260)?;
    let mut frames = Frames {
        cache: Box::new(cache),
        last: None,
    };
    for cut in [241, 242, 242, 260, 255, 256, 257] {
        let pair = frames.pair(cut)?;
        assert_eq!((pair.prior.index, pair.current.index), (cut - 1, cut));
    }
    assert_eq!(
        frames.pair(0).err(),
        Some(data_failure(Some(0), "recorded preceding cut"))
    );
    let pair = frames.pair(241)?;
    assert_eq!((pair.prior.index, pair.current.index), (240, 241));
    Ok(())
}
