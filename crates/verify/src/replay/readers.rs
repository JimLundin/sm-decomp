use super::compare::Observation;
use super::result::Outcome;
use super::{audio, data_failure, movement};
use crate::cache::Cache;
use crate::lock::Frame;
use crate::replay::cache_failure;
use game::production::{Production, ProductionOutputs};

pub(crate) enum InputReader {
    Blackout(CutTape<game::production::blackout::Cut>),
    Intro(CutTape<game::production::played::intro::ScriptTurn>),
    IntroRooms(CutTape<game::production::played::intro_rooms::Opportunity>),
    Flashback(super::flashback::Inputs),
    Playback(CutTape<game::production::playback::Cut>),
    IntroMissiles(super::intro_missiles::Inputs),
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
    StandingBody(std::rc::Rc<data::dma::StandingStripSources>),
    Intro,
    IntroRooms {
        missiles: u16,
    },
    Flashback,
    Playback,
    IntroMissiles,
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
        mut fields: Vec<Observation>,
        role: impl Fn(&str) -> Option<FieldRole>,
    ) -> Self {
        let mut semantics = Vec::new();
        fields.retain(|field| match role(&field.field) {
            Some(FieldRole::Semantic) => {
                semantics.push(field.clone());
                true
            }
            Some(FieldRole::Output) => true,
            None => false,
        });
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
    cache.record(requested).map_err(|error| {
        let frame = error.frame().unwrap_or(requested);
        cache_failure(Some(first.saturating_add(frame.0)))(error)
    })
}

impl InputReader {
    pub fn advance(
        &mut self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        use game::production::SceneFrame;
        let mut scene = |frame: SceneFrame<'_>| {
            production
                .advance(frame.into())
                .map_err(|fault| super::production_failure(cut, fault))
        };
        match self {
            Self::Blackout(inputs) => scene(SceneFrame::Blackout(*inputs.at(cut)?)),
            Self::IntroRooms(inputs) => scene(SceneFrame::IntroRooms(*inputs.at(cut)?)),
            Self::Playback(inputs) => scene(SceneFrame::Playback(*inputs.at(cut)?)),
            Self::Discovery(inputs) => scene(SceneFrame::Discovery(*inputs.at(cut)?)),
            Self::LandingSite(inputs) => scene(SceneFrame::LandingSite(*inputs.at(cut)?)),
            Self::Intro(inputs) => scene(SceneFrame::Intro(
                game::production::played::intro::ScriptCut {
                    turn: *inputs.at(cut)?,
                    load: flow::modes::MusicLoadTiming::NoReturn,
                },
            )),
            Self::Flashback(inputs) => inputs.advance(production, cut),
            Self::IntroMissiles(inputs) => inputs.advance(production, cut),
            Self::MovementTouchdown(inputs) => inputs.advance(production, cut),
            Self::SenderOffer(work) => super::sender_offer::advance(production, work, cut),
            Self::NativeSearch(inputs) => inputs.advance(production, cut),
            Self::Recorded(reader) => reader.advance(production, cut),
            Self::Audio(tape) => audio::advance(production, tape, cut),
            Self::Movement { cache, content } => advance_movement(production, cache, content, cut),
        }
    }
}

fn advance_movement(
    production: &mut Production,
    cache: &mut Cache,
    content: &super::ordinary::Content,
    cut: u64,
) -> Result<ProductionOutputs, Outcome> {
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
    use types::Parts;

    Ok(Vec::from([
        movement::landing_pose(state.pose)?,
        movement::movement_pose(state.pose)?,
        movement::jump_part(state.jump_held),
        Observation::quantity("movement.base-speed", i64::from(state.run.speed.0)),
        Observation::quantity("movement.position.x", i64::from(state.position.x.0)),
        Observation::quantity("movement.position.y", i64::from(state.position.y.0)),
        Observation::quantity(
            "movement.vertical_speed",
            i64::from(state.vertical.speed.size().0),
        ),
    ]))
}

fn movement_actual(
    production: &Production,
    outputs: &player::movement::Outcome,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let Some(state) = production.world().movement.as_ref() else {
        return Err(data_failure(Some(cut), "movement owned scope"));
    };
    let mut actual = movement_state_fields(state)?;
    actual.extend(outputs.travelled.iter().map(|(direction, travel)| {
        Observation::quantity(movement::travel_field(direction), i64::from(travel.0.0))
    }));
    actual.push(movement::wall(outputs.wall_test));
    actual.push(movement::reached(&outputs.reached));
    actual.push(Observation::quantity(
        "movement.landing.floor",
        i64::from(matches!(
            outputs.floor_response,
            Some(floor) if floor.kind == player::movement::FloorResponseKind::UprightTouchdown
        )),
    ));
    Ok(actual)
}

pub(crate) struct Projection<'a> {
    pub production: &'a Production,
    pub outputs: ProductionOutputs,
    pub cut: u64,
}

impl ActualReader {
    fn accept_scene(
        &self,
        inputs: &InputReader,
        scene: game::production::SceneOutputs,
        (production, cut): (&Production, u64),
    ) -> Result<Vec<Observation>, Outcome> {
        use game::production::SceneOutputs;
        match (self, inputs, scene) {
            (Self::Intro, InputReader::Intro(_), SceneOutputs::Intro(report)) => {
                super::played::intro::indexed::actual(production, report.as_deref())
            }
            (
                Self::IntroRooms { missiles },
                InputReader::IntroRooms(_),
                SceneOutputs::IntroRooms(_),
            ) => super::intro_rooms::actual(production, *missiles),
            (Self::Flashback, InputReader::Flashback(_), SceneOutputs::Flashback(output)) => {
                super::flashback::actual(production, &output, Some(cut))
            }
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
            (
                Self::StandingBody(sources),
                InputReader::Blackout(_),
                SceneOutputs::Blackout(out),
            ) => super::blackout::standing::actual(production, &out, sources),
            (Self::Blackout(entry), InputReader::Blackout(_), SceneOutputs::Blackout(out)) => {
                super::blackout::actual(production, &out, *entry)
            }
            _ => Err(data_failure(Some(cut), "selected scene output")),
        }
    }

    pub fn accept(
        &mut self,
        inputs: &InputReader,
        projection: Projection<'_>,
    ) -> Result<Vec<Observation>, Outcome> {
        let Projection {
            production,
            mut outputs,
            cut,
        } = projection;
        if !matches!(self, Self::Recorded(_))
            && let Some(scene) = outputs.scene.take()
        {
            return self.accept_scene(inputs, scene, (production, cut));
        }
        match (self, inputs, outputs) {
            (Self::IntroMissiles, InputReader::IntroMissiles(_), bus) => {
                super::intro_missiles::actual_turn(production, bus, cut)
            }
            (Self::MovementTouchdown(retained), InputReader::MovementTouchdown(_), bus) => {
                let outputs = Box::new(super::movement_touchdown::outputs(bus, cut)?);
                let fields = super::movement_touchdown::actual(production, &outputs)?;
                *retained = Some(outputs);
                Ok(fields)
            }
            (Self::SenderOffer(group, observed), InputReader::SenderOffer(_), bus) => {
                super::sender_offer::verify_report(bus.audio, *group, *observed, cut)?;
                super::sender_offer::actual(production, *group)
            }
            (Self::NativeSearch(retained), InputReader::NativeSearch(_), outputs) => {
                let outputs = outputs
                    .movement
                    .ok_or_else(|| data_failure(Some(cut), "native search movement output"))?;
                let fields = super::touched_cells::actual(&outputs)?;
                *retained = Some(Box::new(outputs));
                Ok(fields)
            }
            (Self::Recorded(actual), InputReader::Recorded(_), outputs) => {
                actual.accept(production, &outputs, cut)
            }
            (Self::Audio(aliases), InputReader::Audio(_), _) => audio::actual(production, aliases),
            (Self::Movement, InputReader::Movement { .. }, outputs) => {
                let outputs = outputs
                    .movement
                    .ok_or_else(|| data_failure(Some(cut), "movement output"))?;
                movement_actual(production, &outputs, cut)
            }
            _ => Err(data_failure(Some(cut), "actual projection scope")),
        }
    }

    pub fn held(&self, production: &Production) -> Result<Vec<Observation>, Outcome> {
        match self {
            Self::Intro => super::played::intro::indexed::initial(production),
            Self::Flashback => super::flashback::actual(
                production,
                &game::production::played::flashback::Publication::default(),
                None,
            ),
            Self::Playback => super::playback::initial(production),
            Self::IntroMissiles => super::intro_missiles::actual(production, None),
            Self::Discovery(projection) => super::discovery::actual(production, projection, None),
            Self::StandingBody(sources) => super::blackout::standing::actual(
                production,
                &game::production::blackout::Output::default(),
                sources,
            ),
            Self::Blackout(entry) => super::blackout::actual(
                production,
                &game::production::blackout::Output::default(),
                *entry,
            ),
            Self::LandingSite => super::landing_site::actual(production),
            Self::IntroRooms { missiles } => super::intro_rooms::actual(production, *missiles),
            Self::SenderOffer(group, _) => super::sender_offer::actual(production, *group),
            Self::MovementTouchdown(_) => super::movement_touchdown::initial(production),
            Self::NativeSearch(_) => super::touched_cells::initial(),
            Self::Recorded(actual) => actual.initial(production),
            Self::Audio(aliases) => audio::actual(production, aliases),
            Self::Movement => movement_null(production),
        }
    }

    pub fn same_retained_outputs(&self, direct: &Self) -> bool {
        match (self, direct) {
            (Self::MovementTouchdown(restored), Self::MovementTouchdown(direct)) => {
                restored == direct
            }
            (Self::MovementTouchdown(_), _) | (_, Self::MovementTouchdown(_)) => false,
            _ => true,
        }
    }
}

fn movement_null(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let Some(state) = production.world().movement.as_ref() else {
        return Err(data_failure(None, "movement null scope"));
    };
    let mut null = movement_state_fields(state)?;
    null.extend(movement::TRAVELS.map(|field| Observation::quantity(field, 0)));
    null.push(Observation::quantity("movement.landing.floor", 0));
    null.push(Observation::quantity("movement.wall_test", 0));
    null.push(Observation {
        field: "movement.reached".to_owned(),
        bytes: Vec::new(),
    });
    Ok(null)
}

impl ExpectedReader {
    pub fn read(&mut self, cut: u64) -> Result<ExpectedCut, Outcome> {
        match self {
            Self::RecordedCuts(expected) => expected.at(cut).cloned(),
            Self::MovementTouchdown(expected) => expected.read(cut),
            Self::SenderOffer(fields) => Ok(ExpectedCut {
                fields: fields.clone(),
                semantics: fields.clone(),
                semantic_count: fields.len(),
                output_count: 0,
                replies: 0,
            }),
            Self::NativeSearch(expected) => {
                let fields = expected.read(cut)?;
                Ok(ExpectedCut {
                    semantics: fields.clone(),
                    semantic_count: fields.len(),
                    output_count: 0,
                    replies: 0,
                    fields,
                })
            }
            Self::Recorded(reader) => reader.read(cut),
            Self::Audio(tape) => {
                let capture = tape
                    .cuts
                    .iter()
                    .find(|(number, _)| *number == cut)
                    .map(|(_, expected)| expected)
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
            Self::Movement(expected) => expected.read(cut),
        }
    }
}

#[test]
fn recorded_cuts_preserve_the_requested_position_on_both_sides_of_the_tape() {
    let tape = CutTape::new(8, vec![23, 42]);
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
