use super::compare::Observation;
use super::result::Outcome;
use super::{audio, data_failure, movement};
use crate::cache::Cache;
use crate::lock::Frame;
use crate::replay::cache_failure;
use game::production::{Bus, Production, SceneOutputs};

pub(crate) enum InputReader {
    Blackout(CutTape<game::production::blackout::Cut>),
    Intro(CutTape<game::production::played::intro::ScriptTurn>),
    IntroRooms(CutTape<game::production::played::intro_rooms::Opportunity>),
    Flashback(super::flashback::Inputs),
    Playback(CutTape<game::production::playback::Cut>),
    IntroMissiles(super::intro_missiles::Inputs),
    Power(CutTape<game::production::power::Input>),
    Discovery(CutTape<game::production::played::discovery::Frame>),
    LandingSite(CutTape<game::production::played::landing_site::Work>),
    SenderOffer(Vec<sound::EffectWork>),
    MovementTouchdown(Box<super::movement_touchdown::Inputs>),
    NativeSearch(Box<super::native_search::Inputs>),
    Recorded(Box<super::recorded::Inputs>),
    Audio(Box<audio::InputTape>),
    Movement {
        cache: Box<Cache>,
        content: Box<super::ordinary::Content>,
    },
}

pub(crate) enum ExpectedReader {
    Power(Box<super::weapons::launch::Expected>),
    RecordedCuts(CutTape<ExpectedCut>),
    SenderOffer(Vec<Observation>),
    MovementTouchdown(super::movement_touchdown::Expected),
    NativeSearch(super::native_search::Expected),
    Recorded(Box<super::recorded::Expected>),
    Audio(Box<audio::ExpectedTape>),
    Movement(Box<movement::Expected>),
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ActualReader {
    Blackout(super::blackout::Entry),
    StandingBody,
    Intro,
    IntroRooms {
        missiles: u16,
    },
    Flashback,
    Playback,
    IntroMissiles,
    Power,
    Discovery(super::discovery::Projection),
    LandingSite,
    SenderOffer(
        sound::SoundGroup,
        Option<super::sender_offer::ObservedOffer>,
    ),
    MovementTouchdown(Option<Box<super::movement_touchdown::Outputs>>),
    NativeSearch(Option<Box<player::movement::Outcome>>),
    Recorded(super::recorded::Actual),
    Audio(data::assets::audio::CueAliases),
    Movement,
}

#[derive(Clone)]
pub(crate) struct ExpectedCut {
    pub fields: Vec<Observation>,
    pub semantics: Vec<Observation>,
    pub semantic_count: usize,
    pub output_count: usize,
    pub replies: usize,
}

pub(crate) enum FieldRole {
    Semantic,
    Output,
}

impl ExpectedCut {
    pub(crate) fn select(
        all_fields: Vec<Observation>,
        role: impl Fn(&str) -> Option<FieldRole>,
    ) -> Self {
        let fields = Vec::from_iter(
            all_fields
                .into_iter()
                .filter(|field| role(&field.field).is_some()),
        );
        let semantics = Vec::from_iter(
            fields
                .iter()
                .filter(|field| matches!(role(&field.field), Some(FieldRole::Semantic)))
                .cloned(),
        );
        Self {
            semantic_count: semantics.len(),
            output_count: fields.len().saturating_sub(semantics.len()),
            semantics,
            fields,
            replies: 0,
        }
    }
}

pub(crate) struct CutTape<T> {
    first: u64,
    values: Vec<T>,
}

impl<T> CutTape<T> {
    pub(crate) const fn new(first: u64, values: Vec<T>) -> Self {
        Self { first, values }
    }

    pub(crate) fn push(&mut self, value: T) {
        self.values.push(value);
    }

    pub(crate) fn at(&self, cut: u64) -> Result<&T, Outcome> {
        cut.checked_sub(self.first)
            .and_then(|offset| usize::try_from(offset).ok())
            .and_then(|index| self.values.get(index))
            .ok_or_else(|| data_failure(Some(cut), "cut outside recorded tape"))
    }
}

pub(crate) struct AdmittedCase {
    pub production: Production,
    pub inputs: InputReader,
    pub expected: ExpectedReader,
    pub actual: ActualReader,
    pub schedule: Vec<u64>,
}

pub(crate) fn record(cache: &mut Cache, cut: u64) -> Result<oracle_record::FrameRecord, Outcome> {
    record_in_row(cache, 0, Frame(cut))
}

pub(super) fn record_in_row(
    cache: &mut Cache,
    first: u64,
    requested: Frame,
) -> Result<oracle_record::FrameRecord, Outcome> {
    cache
        .record(requested)
        .map_err(|error| row_failure(first, requested, &error))
}

fn row_failure(first: u64, requested: Frame, error: &crate::cache::CacheError) -> Outcome {
    let Frame(frame) = error.frame().unwrap_or(requested);
    cache_failure(Some(first.saturating_add(frame)), error)
}

impl InputReader {
    fn recorded(&self, cut: Option<u64>) -> Result<&super::recorded::Inputs, Outcome> {
        let Self::Recorded(source) = self else {
            return Err(data_failure(cut, "recorded reader inputs"));
        };
        Ok(source)
    }

    pub(crate) fn advance(
        &mut self,
        production: &mut Production,
        cut: u64,
    ) -> Result<Bus, Outcome> {
        use game::production::SceneFrame;
        let scene = SceneStep { production, cut };
        match self {
            Self::Blackout(inputs) => scene.play(SceneFrame::Blackout(inputs.at(cut).copied()?)),
            Self::IntroRooms(inputs) => {
                scene.play(SceneFrame::IntroRooms(inputs.at(cut).copied()?))
            }
            Self::Playback(inputs) => scene.play(SceneFrame::Playback(inputs.at(cut).copied()?)),
            Self::Discovery(inputs) => scene.play(SceneFrame::Discovery(inputs.at(cut).copied()?)),
            Self::LandingSite(inputs) => {
                scene.play(SceneFrame::LandingSite(inputs.at(cut).copied()?))
            }
            Self::Intro(inputs) => scene.play(SceneFrame::Intro(
                game::production::played::intro::ScriptCut {
                    turn: inputs.at(cut).copied()?,
                    load: flow::modes::MusicLoadTiming::NoReturn,
                },
            )),
            Self::Flashback(inputs) => inputs.advance(scene.production, cut),
            Self::IntroMissiles(inputs) => inputs.advance(scene.production, cut),
            Self::Power(inputs) => scene
                .production
                .advance(game::production::ProjectileFrame::Power(inputs.at(cut)?).into())
                .map_err(|error| super::production_failure(cut, error)),
            Self::MovementTouchdown(inputs) => inputs.advance(scene.production, cut),
            Self::SenderOffer(work) => super::sender_offer::advance(scene.production, work, cut),
            Self::NativeSearch(inputs) => inputs.advance(scene.production, cut),
            Self::Recorded(reader) => reader.advance(scene.production, cut),
            Self::Audio(tape) => audio::advance(scene.production, tape, cut),
            Self::Movement { cache, content } => {
                advance_movement(scene.production, cache, content, cut)
            }
        }
    }
}

struct SceneStep<'production> {
    production: &'production mut Production,
    cut: u64,
}

impl SceneStep<'_> {
    fn play(self, frame: game::production::SceneFrame<'_>) -> Result<Bus, Outcome> {
        let cut = self.cut;
        self.production
            .advance(frame.into())
            .map_err(|fault| super::production_failure(cut, fault))
    }
}

fn advance_movement(
    production: &mut Production,
    cache: &mut Cache,
    content: &super::ordinary::Content,
    cut: u64,
) -> Result<Bus, Outcome> {
    let Some(samus) = production.world().movement.as_ref() else {
        return Err(data_failure(Some(cut), "movement owned scope"));
    };
    let initial_pose = samus.pose;
    let preceding = cut
        .checked_sub(1)
        .ok_or_else(|| data_failure(Some(cut), "movement preceding cut"))?;
    let inputs = movement::input(&record(cache, preceding)?.wram, initial_pose, content)?;
    production
        .advance(
            game::production::MovementFrame {
                inputs: inputs.stimuli(),
                world: &inputs.world,
            }
            .into(),
        )
        .map_err(|fault| {
            movement::advance_failure(cut, initial_pose, "admitted movement body content", fault)
        })
}

fn movement_state_fields(state: &player::movement::Samus) -> Result<Vec<Observation>, Outcome> {
    use core::num::Wrapping;
    use types::Parts;

    let Wrapping(base_speed) = state.run.speed;
    let types::Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    } = state.position;
    let Wrapping(vertical_speed) = state.vertical.speed.size();
    Ok(Vec::from([
        movement::landing_pose(state.pose)?,
        movement::movement_pose(state.pose)?,
        movement::jump_part(state.jump_held)?,
        Observation::quantity("movement.base-speed", i64::from(base_speed)),
        Observation::quantity("movement.position.x", i64::from(x)),
        Observation::quantity("movement.position.y", i64::from(y)),
        Observation::quantity("movement.vertical_speed", i64::from(vertical_speed)),
    ]))
}

fn travel_reading(
    direction: types::Heading,
    player::movement::TravelDistance(core::num::Wrapping(travel)): player::movement::TravelDistance,
) -> Observation {
    Observation::quantity(movement::travel_field(direction), i64::from(travel))
}

fn movement_actual(
    production: &Production,
    outputs: &player::movement::Outcome,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let Some(state) = production.world().movement.as_ref() else {
        return Err(data_failure(Some(cut), "movement owned scope"));
    };
    let fields = movement_state_fields(state)?;
    let travelled = Vec::from_iter(
        outputs
            .travelled
            .iter()
            .map(|(way, &travel)| travel_reading(way, travel)),
    );
    let closing = [
        movement::wall(outputs.wall_test)?,
        movement::reached(&outputs.reached_touches())?,
        movement::landing_floor(outputs.floor_response.map(|floor| floor.kind))?,
    ];
    Ok(Vec::from_iter(
        fields.into_iter().chain(travelled).chain(closing),
    ))
}

pub(crate) struct Projection {
    pub outputs: Bus,
    pub cut: u64,
}

struct SceneCut {
    scene: SceneOutputs,
    cut: u64,
}

impl ActualReader {
    fn accept_scene(
        &self,
        inputs: &InputReader,
        production: &Production,
        SceneCut { scene, cut }: SceneCut,
    ) -> Result<Vec<Observation>, Outcome> {
        match (self, inputs, scene) {
            (Self::Intro, InputReader::Intro(_), SceneOutputs::Intro(report)) => {
                super::played::intro::indexed::actual(production, report.as_deref())
            }
            (
                &Self::IntroRooms { missiles },
                InputReader::IntroRooms(_),
                SceneOutputs::IntroRooms(_),
            ) => super::intro_rooms::actual(production, missiles),
            (
                Self::Flashback,
                InputReader::Flashback(flashback_inputs),
                SceneOutputs::Flashback(output),
            ) => super::flashback::actual(
                production,
                &output,
                Some(super::flashback::Projection {
                    inputs: flashback_inputs,
                    cut,
                }),
            ),
            (Self::Playback, InputReader::Playback(_), SceneOutputs::Playback(output)) => {
                super::playback::actual(production, output)
            }
            (
                Self::Discovery(projection),
                InputReader::Discovery(_),
                SceneOutputs::Discovery(output),
            ) => super::discovery::actual(production, projection, Some(&output)),
            (
                Self::LandingSite,
                InputReader::LandingSite(_),
                SceneOutputs::Escape(game::production::escape_departure::Output::LandingSite),
            ) => super::landing_site::actual(production),
            (Self::StandingBody, InputReader::Blackout(_), SceneOutputs::Blackout(out)) => {
                super::blackout::standing::actual(production, &out)
            }
            (&Self::Blackout(entry), InputReader::Blackout(_), SceneOutputs::Blackout(out)) => {
                super::blackout::actual(production, &out, entry)
            }
            _ => Err(data_failure(Some(cut), "selected scene output")),
        }
    }

    pub(crate) fn accept(
        &mut self,
        inputs: &InputReader,
        production: &Production,
        projection: Projection,
    ) -> Result<Vec<Observation>, Outcome> {
        match (&*self, inputs) {
            (&Self::Recorded(actual), InputReader::Recorded(source)) => {
                actual.accept(source, production, projection)
            }
            (Self::Recorded(_), _) => self.accept_bus(inputs, production, projection),
            _ => self.accept_any(inputs, production, projection),
        }
    }

    fn accept_any(
        &mut self,
        inputs: &InputReader,
        production: &Production,
        mut projection: Projection,
    ) -> Result<Vec<Observation>, Outcome> {
        match projection.outputs.scene.take() {
            Some(scene) => self.accept_scene(
                inputs,
                production,
                SceneCut {
                    scene,
                    cut: projection.cut,
                },
            ),
            None => self.accept_bus(inputs, production, projection),
        }
    }

    fn accept_bus(
        &mut self,
        inputs: &InputReader,
        production: &Production,
        projection: Projection,
    ) -> Result<Vec<Observation>, Outcome> {
        let Projection { outputs, cut } = projection;
        match (self, inputs, outputs) {
            (Self::Power, InputReader::Power(_), bus) => {
                super::weapons::launch::actual(production, &bus, cut)
            }
            (Self::IntroMissiles, InputReader::IntroMissiles(_), bus) => {
                super::intro_missiles::actual_turn(production, bus, cut)
            }
            (Self::MovementTouchdown(retained), InputReader::MovementTouchdown(_), bus) => {
                touchdown_turn(retained, production, bus, cut)
            }
            (Self::SenderOffer(group, observed), InputReader::SenderOffer(_), bus) => {
                super::sender_offer::verify_report(
                    bus.audio,
                    *group,
                    observed.as_ref().copied(),
                    cut,
                )?;
                super::sender_offer::actual(production, *group)
            }
            (Self::NativeSearch(retained), InputReader::NativeSearch(_), search_outputs) => {
                native_search_turn(retained, search_outputs, cut)
            }
            (Self::Audio(aliases), InputReader::Audio(_), _) => audio::actual(production, aliases),
            (Self::Movement, InputReader::Movement { .. }, movement_outputs) => {
                movement_turn(production, movement_outputs, cut)
            }
            _ => Err(data_failure(Some(cut), "actual projection scope")),
        }
    }

    pub(crate) fn held(
        &self,
        inputs: &InputReader,
        production: &Production,
    ) -> Result<Vec<Observation>, Outcome> {
        match self {
            Self::Intro => super::played::intro::indexed::initial(production),
            Self::Flashback => super::flashback::actual(
                production,
                &game::production::played::flashback::Publication::default(),
                None,
            ),
            Self::Playback => super::playback::initial(production),
            Self::Power => super::weapons::launch::held(production),
            Self::IntroMissiles => super::intro_missiles::actual(production, None),
            Self::Discovery(projection) => super::discovery::actual(production, projection, None),
            Self::StandingBody => super::blackout::standing::actual(
                production,
                &game::production::blackout::Output::default(),
            ),
            &Self::Blackout(entry) => super::blackout::actual(
                production,
                &game::production::blackout::Output::default(),
                entry,
            ),
            Self::LandingSite => super::landing_site::actual(production),
            &Self::IntroRooms { missiles } => super::intro_rooms::actual(production, missiles),
            &Self::SenderOffer(group, _) => super::sender_offer::actual(production, group),
            Self::MovementTouchdown(_) => super::movement_touchdown::initial(production),
            Self::NativeSearch(_) => super::touched_cells::initial(),
            &Self::Recorded(actual) => actual.initial(inputs.recorded(None)?, production),
            Self::Audio(aliases) => audio::actual(production, aliases),
            Self::Movement => movement_null(production),
        }
    }

    pub(crate) fn has_matching_retention(&self, direct: &Self) -> bool {
        self.retained_touchdown() == direct.retained_touchdown()
    }

    const fn retained_touchdown(&self) -> Option<&Option<Box<super::movement_touchdown::Outputs>>> {
        match self {
            Self::MovementTouchdown(retained) => Some(retained),
            Self::Blackout(_)
            | Self::StandingBody
            | Self::Intro
            | Self::IntroRooms { .. }
            | Self::Flashback
            | Self::Playback
            | Self::Power
            | Self::IntroMissiles
            | Self::Discovery(_)
            | Self::LandingSite
            | Self::SenderOffer(..)
            | Self::NativeSearch(_)
            | Self::Recorded(_)
            | Self::Audio(_)
            | Self::Movement => None,
        }
    }
}

fn touchdown_turn(
    retained: &mut Option<Box<super::movement_touchdown::Outputs>>,
    production: &Production,
    bus: Bus,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let touchdown_outputs = Box::new(super::movement_touchdown::outputs(bus, cut)?);
    let fields = super::movement_touchdown::actual(production, &touchdown_outputs)?;
    let _ = retained.replace(touchdown_outputs);
    Ok(fields)
}

fn native_search_turn(
    retained: &mut Option<Box<player::movement::Outcome>>,
    search_outputs: Bus,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let recorded_outputs = search_outputs
        .movement
        .ok_or_else(|| data_failure(Some(cut), "native search movement output"))?;
    let fields = super::touched_cells::actual(&recorded_outputs)?;
    let _ = retained.replace(Box::new(recorded_outputs));
    Ok(fields)
}

fn movement_turn(
    production: &Production,
    movement_outputs: Bus,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let movement = movement_outputs
        .movement
        .ok_or_else(|| data_failure(Some(cut), "movement output"))?;
    movement_actual(production, &movement, cut)
}

fn movement_null(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let Some(state) = production.world().movement.as_ref() else {
        return Err(data_failure(None, "movement null scope"));
    };
    let fields = movement_state_fields(state)?;
    let closing = [
        movement::landing_floor(None)?,
        movement::wall(player::movement::WallTest::Neither)?,
        movement::reached(&[])?,
    ];
    Ok(Vec::from_iter(
        fields
            .into_iter()
            .chain(movement::TRAVELS.map(|field| Observation::quantity(field, 0)))
            .chain(closing),
    ))
}

impl ExpectedReader {
    #[cfg(test)]
    pub(crate) fn audio_mut(&mut self) -> Option<&mut audio::ExpectedTape> {
        match self {
            Self::Audio(tape) => Some(tape),
            Self::RecordedCuts(_)
            | Self::Power(_)
            | Self::SenderOffer(_)
            | Self::MovementTouchdown(_)
            | Self::NativeSearch(_)
            | Self::Recorded(_)
            | Self::Movement(_) => None,
        }
    }

    pub(crate) fn read(&mut self, inputs: &InputReader, cut: u64) -> Result<ExpectedCut, Outcome> {
        match self {
            Self::Power(expected) => expected.read(cut).map(semantic_only),
            Self::RecordedCuts(expected) => expected.at(cut).cloned(),
            Self::MovementTouchdown(expected) => expected.read(cut),
            Self::SenderOffer(fields) => Ok(semantic_only(fields.clone())),
            Self::NativeSearch(expected) => expected.read(cut).map(semantic_only),
            Self::Recorded(reader) => reader.read(inputs.recorded(Some(cut))?, cut),
            Self::Audio(tape) => read_audio_cut(tape, cut),
            Self::Movement(expected) => expected.read(cut),
        }
    }
}

fn semantic_only(fields: Vec<Observation>) -> ExpectedCut {
    ExpectedCut {
        semantic_count: fields.len(),
        semantics: fields.clone(),
        fields,
        output_count: 0,
        replies: 0,
    }
}

fn read_audio_cut(tape: &audio::ExpectedTape, cut: u64) -> Result<ExpectedCut, Outcome> {
    let capture = tape
        .cuts
        .iter()
        .find(|capture| capture.number == cut)
        .map(|capture| &capture.value)
        .ok_or_else(|| data_failure(Some(cut), "missing native expected cut"))?;
    Ok(ExpectedCut {
        fields: capture.fields.clone(),
        semantics: capture
            .fields
            .iter()
            .take(capture.semantic_count)
            .cloned()
            .collect(),
        semantic_count: capture.semantic_count,
        output_count: capture.replies.saturating_add(3),
        replies: capture.replies,
    })
}

#[test]
fn recorded_cuts_preserve_the_requested_position_on_both_sides_of_the_tape() {
    let tape = CutTape::new(8, Vec::from([23, 42]));
    for cut in [7, 10, u64::MAX] {
        assert_eq!(
            tape.at(cut),
            Err(Outcome::DataFailure {
                cut: Some(cut),
                source: "cut outside recorded tape".into(),
            })
        );
    }
    assert_eq!(tape.at(9), Ok(&42));
    assert_eq!(tape.at(8), Ok(&23));
}
