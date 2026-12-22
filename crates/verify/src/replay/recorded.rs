use super::compare::Observation;
use super::index::{
    Case, Checkpoints, ExpectedProvider, FixtureFile, InputProvider, Responsibility, Start,
};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader, record,
};
use super::result::Outcome;
use super::{Sources, appearance, camera, data_failure, production_failure, progress, weapons};
use crate::cache::Cache;
use game::production::escape_departure::Output as EscapeOutput;
use game::production::escape_departure::State as Escape;
use game::production::{
    Borrowed, Content as WorldContent, FrameInput, Production, ProductionContent,
    ProductionOutputs, ProductionRules, ProjectileContent, ProjectileOutputs, Selection, System,
};
use game::production::{SceneContent, SceneFrame};

use oracle_record::FrameRecord;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ObservedCut {
    row: String,
    cut: u64,
    preceding_wram_sha256: String,
}

impl ObservedCut {
    fn valid(&self, case: &Case) -> bool {
        self.row == case.row
            && self.cut > 0
            && super::index::valid_hash(&self.preceding_wram_sha256)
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
    pub(crate) fn valid_for(case: &Case) -> bool {
        let declared = case.expectations.provider == ExpectedProvider::WitnessedRecordCache;
        declared == case.ordinary_witness.is_some()
            && !matches!(case.ordinary_witness.as_ref(), Some(witness) if !witness.binds(case))
    }

    fn binds(&self, case: &Case) -> bool {
        match self {
            Self::WallCells {
                source, reached, ..
            } => {
                source.valid(case)
                    && case.expectations.output_cut == Some(source.cut)
                    && !reached.is_empty()
                    && reached.iter().copied().all(projectable_cell)
            }
            Self::CameraFollow { source } => {
                source.valid(case)
                    && case.end.cut_inclusive == source.cut
                    && case.first_cut() == Some(source.cut)
            }
            Self::DoorVisits { inputs, actors } => {
                inputs.valid() && super::shot_drawing::valid_slots(actors)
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
        if crate::lock::Sha256::of(&prior.wram).to_string() != source.preceding_wram_sha256 {
            return Err(data_failure(Some(cut), "observed predecessor WRAM"));
        }
        Ok(())
    }
}

const fn projectable_cell(touch: types::Touch) -> bool {
    touch.cell.x.checked_mul(16).is_some() && touch.cell.y.checked_mul(16).is_some()
}

#[derive(Clone)]
enum Context {
    Weapons(Arc<weapons::Content>),
    DoorInputs(Arc<weapons::Content>, Arc<CutTape<weapons::Input>>),
    ShotInputs(
        Arc<weapons::Content>,
        Arc<CutTape<super::shot_drawing::InputCut>>,
    ),
    ShotExpected(
        Arc<weapons::Content>,
        Arc<CutTape<super::shot_drawing::ExpectedCut>>,
    ),
    Camera,
    Appearance(Arc<appearance::Content>),
    Progress,
    ColourEffects(Arc<data::assets::zebes::Zebes>),
    Explosion {
        requested: u16,
    },
    Departure,
}

struct Frames {
    cache: Box<Cache>,
    last: Option<FrameRecord>,
}

impl Frames {
    fn pair(&mut self, cut: u64) -> Result<(FrameRecord, &FrameRecord), Outcome> {
        let prior = match self.last.take() {
            Some(frame) if frame.index.checked_add(1) == Some(cut) => frame,
            _ => preceding(&mut self.cache, cut)?,
        };
        let current = self.last.insert(record(&mut self.cache, cut)?);
        Ok((prior, current))
    }
}

pub(crate) struct Inputs {
    frames: Frames,
    recipe: Context,
}

pub(crate) struct Expected {
    semantic_count: usize,
    output_count: usize,
    frames: Frames,
    recipe: Context,
}

#[derive(Clone)]
pub(crate) enum Actual {
    Weapons,
    ShotDrawing,
    Camera,
    Appearance(Arc<appearance::Content>),
    Progress,
    ColourEffects,
    Explosion(Arc<data::assets::explosion::Station>),
    Departure,
}

impl PartialEq for Actual {
    fn eq(&self, other: &Self) -> bool {
        match self {
            Self::Appearance(content) => {
                matches!(other, Self::Appearance(next) if Arc::ptr_eq(content, next))
            }
            Self::Explosion(content) => {
                matches!(other, Self::Explosion(next) if Arc::ptr_eq(content, next))
            }
            Self::Weapons
            | Self::ShotDrawing
            | Self::Camera
            | Self::Progress
            | Self::ColourEffects
            | Self::Departure => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

impl Eq for Actual {}

struct Recipe {
    source: Context,
    actual: Actual,
    seed: (Box<game::State>, Selection),
    content: ProductionContent,
    rules: ProductionRules,
}

fn weapons_recipe(
    wram: &[u8],
    sources: &Sources,
    case: &Case,
    cache: &mut Cache,
) -> Result<Recipe, Outcome> {
    let content = Arc::new(weapons::Content::load(&sources.rom)?);
    let seed = (
        Box::new(game::State {
            projectiles: Some(Box::new(weapons::seed(wram, &content)?)),
            ..game::State::default()
        }),
        Selection::from_fn(|system| system == System::Projectiles),
    );
    let production_content = WorldContent {
        projectiles: Some(ProjectileContent::Ordinary(Box::new(
            content.weapons.clone(),
        ))),
        ..WorldContent::default()
    };
    let (source, actual) = if case.inputs == InputProvider::ScopedShotDrawingInputs {
        let fixtures = case.fixture_pair()?;
        (
            Context::ShotInputs(
                content,
                Arc::new(super::shot_drawing::InputCut::load(
                    case,
                    &sources.native,
                    &fixtures.inputs,
                    fixtures
                        .door_slots()
                        .ok_or_else(|| data_failure(None, "shot door roster"))?,
                )?),
            ),
            Actual::ShotDrawing,
        )
    } else {
        let window = case.cache_window()?;
        let first = *window.cuts.start();
        let Some(Witness::DoorVisits { inputs, actors }) = case.ordinary_witness() else {
            return Err(data_failure(None, "ordinary door visit source"));
        };
        let observed = super::shot_drawing::InputCut::load(case, &sources.native, inputs, actors)?;
        let visits = window
            .cuts
            .map(|cut| {
                observed
                    .at(cut)?
                    .ordinary(&preceding(cache, cut)?.wram, &content)
            })
            .collect::<Result<_, _>>()?;
        (
            Context::DoorInputs(content, Arc::new(CutTape::new(first, visits))),
            Actual::Weapons,
        )
    };
    Ok(Recipe {
        source,
        actual,
        seed,
        content: production_content,
        rules: ProductionRules::default(),
    })
}

fn scene_seed(seed: game::State) -> (Box<game::State>, Selection) {
    (
        Box::new(seed),
        Selection::from_fn(|system| system == System::Scene),
    )
}

fn scene_content(scene: SceneContent) -> ProductionContent {
    WorldContent {
        scene: Some(scene),
        ..WorldContent::default()
    }
}

fn departure_recipe(
    case: &Case,
    sources: &Sources,
    start: &FrameRecord,
) -> Result<Recipe, Outcome> {
    if case.inputs != InputProvider::DepartureCuts {
        return Err(data_failure(None, "departure provider contract"));
    }
    let (seed, departure) = super::played::explosion::seed(&sources.rom, start)?;
    Ok(Recipe {
        source: Context::Departure,
        actual: Actual::Departure,
        seed: scene_seed(seed),
        content: scene_content(SceneContent::Departure(Box::new(departure))),
        rules: ProductionRules::default(),
    })
}

fn appearance_recipe(wram: &[u8], sources: &Sources) -> Result<Recipe, Outcome> {
    let content = Arc::new(appearance::Content::load(&sources.rom)?);
    let world = game::State {
        appearance: Some(appearance::seed(wram, &content)?),
        ..game::State::default()
    };
    let clips = WorldContent {
        appearance: Some(Box::new(content.model.clone())),
        ..WorldContent::default()
    };
    Ok(Recipe {
        source: Context::Appearance(content.clone()),
        actual: Actual::Appearance(content),
        seed: (
            Box::new(world),
            Selection::from_fn(|system| system == System::Appearance),
        ),
        content: clips,
        rules: ProductionRules::default(),
    })
}

fn recipe(
    case: &Case,
    start: &FrameRecord,
    sources: &Sources,
    cache: &mut Cache,
) -> Result<Recipe, Outcome> {
    let wram = &start.wram;
    let (source, actual, seed, content, rules) = match case.responsibilities.as_slice() {
        [Responsibility::Weapons, Responsibility::Contact] => {
            return weapons_recipe(wram, sources, case, cache);
        }
        [Responsibility::Camera] => {
            let world = game::State {
                camera: Some(camera::seed(wram, &camera::Content)?),
                ..game::State::default()
            };
            (
                Context::Camera,
                Actual::Camera,
                (
                    Box::new(world),
                    Selection::from_fn(|system| system == System::Camera),
                ),
                WorldContent::default(),
                ProductionRules::default(),
            )
        }
        [Responsibility::Appearance] => return appearance_recipe(wram, sources),
        [Responsibility::ColourEffects] => {
            if case.inputs != InputProvider::FlightFinishedFrames {
                return Err(data_failure(None, "colour effects provider contract"));
            }
            let (state, flight) = super::zebes::seed_state(&sources.rom, start)?;
            let shared_flight = Arc::new(flight);
            (
                Context::ColourEffects(shared_flight.clone()),
                Actual::ColourEffects,
                scene_seed(state),
                scene_content(SceneContent::Zebes(Box::new((*shared_flight).clone()))),
                ProductionRules::default(),
            )
        }
        [Responsibility::Explosion] => {
            if case.inputs != InputProvider::StationFinishedFrames {
                return Err(data_failure(None, "station provider contract"));
            }
            let (seed, departure) = super::played::explosion::seed(&sources.rom, start)?;
            let station = Arc::new(departure.station.clone());
            (
                Context::Explosion {
                    requested: super::explosion::scoped::requested(start)?,
                },
                Actual::Explosion(station),
                scene_seed(seed),
                scene_content(SceneContent::Departure(Box::new(departure))),
                ProductionRules::default(),
            )
        }
        [Responsibility::Departure] => return departure_recipe(case, sources, start),
        [Responsibility::Progress] => (
            Context::Progress,
            Actual::Progress,
            (
                Box::new(game::State {
                    progress: Some(progress::decode(wram)?),
                    ..game::State::default()
                }),
                Selection::from_fn(|system| system == System::Progress),
            ),
            WorldContent::default(),
            game::production::Rules {
                progress: session::progress::Rules::reference(),
                ..game::production::Rules::default()
            },
        ),
        _ => return Err(data_failure(None, "recorded production recipe")),
    };
    Ok(Recipe {
        source,
        actual,
        seed,
        content,
        rules,
    })
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "recorded recipe start"));
    };
    let mut inputs = Box::new(super::row_cache(
        sources,
        &case.row,
        case.end.cut_inclusive,
    )?);
    let expected = Box::new(super::row_cache(
        sources,
        &case.row,
        case.end.cut_inclusive,
    )?);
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
    let production = Production::admit(seed, content, rules)
        .map_err(|_| data_failure(Some(frame), "recorded production admission"))?;
    if case.checkpoints == Checkpoints::Required {
        let _ = production
            .save()
            .map_err(|_| Outcome::CheckpointFailure { cut: frame })?;
    }
    Ok(AdmittedCase {
        production,
        inputs: InputReader::Recorded(Box::new(Inputs {
            frames: Frames {
                cache: inputs,
                last: Some(seed_record),
            },
            recipe: recipe.clone(),
        })),
        expected: ExpectedReader::Recorded(Box::new(Expected {
            semantic_count: case.expectations.fields.len(),
            output_count: case.expectations.outputs.len(),
            frames: Frames {
                cache: expected,
                last: None,
            },
            recipe: match recipe {
                Context::DoorInputs(door_content, _) => Context::Weapons(door_content),
                Context::ShotInputs(shot_content, _) => Context::ShotExpected(
                    shot_content,
                    Arc::new(super::shot_drawing::ExpectedCut::load(
                        case,
                        &sources.native,
                        &case.fixture_pair()?.expected,
                    )?),
                ),
                expected_recipe @ (Context::ShotExpected(..)
                | Context::Weapons(_)
                | Context::Camera
                | Context::Appearance(_)
                | Context::Progress
                | Context::ColourEffects(_)
                | Context::Explosion { .. }
                | Context::Departure) => expected_recipe,
            },
        })),
        actual: ActualReader::Recorded(actual),
        schedule: (frame
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(frame), "recorded start range"))?
            ..=case.end.cut_inclusive)
            .collect(),
    })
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
    ) -> Result<ProductionOutputs, Outcome> {
        if let Context::DoorInputs(_, tape) = &self.recipe {
            let input = tape.at(cut)?;
            return production
                .advance(
                    game::production::weapons::Opportunity {
                        input: &input.update,
                        world: &input.world,
                        contacts: &input.opportunities,
                    }
                    .into(),
                )
                .map_err(|fault| production_failure(cut, fault));
        }
        let outputs = match &self.recipe {
            Context::Weapons(_) | Context::ShotExpected(..) | Context::DoorInputs(..) => {
                return Err(data_failure(
                    Some(cut),
                    "expected reader cannot advance production",
                ));
            }
            Context::ShotInputs(content, tape) => {
                let prior = preceding(&mut self.frames.cache, cut)?;
                return tape.at(cut)?.advance(&prior.wram, content, production);
            }
            Context::Camera => {
                let (prior, current) = self.frames.pair(cut)?;
                camera::validate_step(&prior.wram, &current.wram)?;
                let input = camera::input(&prior.wram, &camera::Content)?;
                production.advance(FrameInput {
                    borrowed: Borrowed {
                        camera: Some(&input.frame()),
                        ..Borrowed::default()
                    },
                })
            }
            Context::Appearance(content) => {
                let (prior, current) = self.frames.pair(cut)?;
                appearance::validate_step(&prior.wram, &current.wram)?;
                let input = appearance::input(&prior.wram, content)?;
                production.advance(FrameInput {
                    borrowed: Borrowed {
                        appearance: Some((&input, appearance::sounds_waiting(&prior.wram)?)),
                        ..Borrowed::default()
                    },
                })
            }
            Context::Progress => {
                let input = progress::input(&record(&mut self.frames.cache, cut)?);
                production.advance(input.as_slice().into())
            }
            Context::ColourEffects(_) => production.advance(
                SceneFrame::Zebes(super::zebes::cadence(&record(&mut self.frames.cache, cut)?))
                    .into(),
            ),
            Context::Explosion { .. } | Context::Departure => {
                let (prior, current) = self.frames.pair(cut)?;
                let timing = super::explosion::timing(&prior, current)?;
                production.advance(
                    SceneFrame::Departure(&game::production::played::departure::Input::Scene(
                        timing,
                    ))
                    .into(),
                )
            }
        };
        outputs.map_err(|fault| production_failure(cut, fault))
    }
}

impl Expected {
    pub(crate) fn read(&mut self, cut: u64) -> Result<ExpectedCut, Outcome> {
        let mut current = || record(&mut self.frames.cache, cut);
        let fields = match &self.recipe {
            Context::DoorInputs(..) | Context::ShotInputs(..) => {
                return Err(data_failure(
                    Some(cut),
                    "input reader cannot read expectations",
                ));
            }
            Context::ShotExpected(content, tape) => {
                super::shot_drawing::ExpectedCut::read(tape, &current()?.wram, content, cut)?
            }
            Context::Weapons(content) => weapons::expected(&current()?.wram, content)?,
            Context::Camera => camera::expected(&current()?.wram)?,
            Context::Appearance(content) => appearance::expected(&current()?.wram, content)?,
            Context::Progress => progress::expected(&current()?.wram)?,
            Context::ColourEffects(content) => {
                super::colour_effects::expected(&current()?.wram, content)?
            }
            Context::Explosion { requested } => {
                let (prior, now) = self.frames.pair(cut)?;
                super::explosion::scoped::expected(*requested, &prior, now)?
            }
            Context::Departure => super::departure::scoped::expected(&current()?)?,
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

fn zebes_colours(state: &Escape, cut: Option<u64>) -> Result<Vec<Observation>, Outcome> {
    let Escape::Zebes(zebes) = state else {
        return Err(data_failure(cut, "recorded Zebes state"));
    };
    super::colour_effects::actual(zebes)
}

impl Actual {
    pub(crate) fn accept(
        &mut self,
        production: &Production,
        outputs: &ProductionOutputs,
        cut: u64,
    ) -> Result<Vec<Observation>, Outcome> {
        match (self, production.state(), outputs) {
            (actual @ (Self::Weapons | Self::ShotDrawing), world, bus) => {
                actual.projectile(world, bus.projectiles.as_ref(), cut)
            }
            (actual @ (Self::Camera | Self::Appearance(_) | Self::Progress), _, _) => {
                actual.initial(production)
            }
            (Self::ColourEffects, _, output)
                if matches!(output.escape(), Some(EscapeOutput::Zebes(_))) =>
            {
                let state = production
                    .escape()
                    .ok_or_else(|| data_failure(Some(cut), "flight scope"))?;
                zebes_colours(state, Some(cut))
            }
            (Self::Explosion(content), _, output) => match output.escape() {
                Some(EscapeOutput::Explosion(explosion)) => {
                    super::explosion::scoped::actual(production, Some(explosion), content)
                }
                _ => Err(data_failure(Some(cut), "recorded explosion scope")),
            },
            (Self::Departure, _, output)
                if matches!(
                    output.escape(),
                    Some(EscapeOutput::Explosion(_) | EscapeOutput::Zebes(_))
                ) =>
            {
                super::departure::scoped::actual(production)
            }
            _ => Err(data_failure(Some(cut), "recorded actual scope")),
        }
    }

    fn projectile(
        &self,
        world: &game::State,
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

    pub(crate) fn initial(&self, production: &Production) -> Result<Vec<Observation>, Outcome> {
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
            (Self::Appearance(content), world) => world
                .appearance
                .as_ref()
                .ok_or_else(|| data_failure(None, "recorded appearance state"))
                .and_then(|state| appearance::actual(state, content)),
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
            (Self::Explosion(content), _) => {
                super::explosion::scoped::actual(production, None, content)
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
        let (before, now) = frames.pair(cut)?;
        assert_eq!((before.index, now.index), (cut - 1, cut));
    }
    assert!(matches!(
        frames.pair(0),
        Err(Outcome::DataFailure { cut: Some(0), .. })
    ));
    let (before, now) = frames.pair(241)?;
    assert_eq!((before.index, now.index), (240, 241));
    Ok(())
}
