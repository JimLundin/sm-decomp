use super::*;
use actors::bosses::ridley::outcome::AreaBoss;
use actors::population::{
    HeadReport, ScopedFrameStart, TurnInputs, WarningVisit,
    encounter::{
        LiveWarningEncounter, REFERENCE_WARNING, SavedWarningEncounter, WarningCandidate,
        WarningCountdownInput, WarningDefinition, WarningEncounter, WarningMusic, WarningRefusal,
        WarningResource, WarningSuccessorFamily, WarningTiming, WarningTimingChoice,
        WarningTrigger,
    },
    supplementary::SupplementaryActors,
};
use actors::warning::{
    WarningRules,
    picture::{PositionedGlyph, WarningArtUpdate, WarningContent, WarningSheet},
    state::WarningPhase,
};
use support::population::ProgressKey;
use support::warning::{self, Art};

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
pub(crate) enum SecondsRow {
    Whole(i64),
    Fractional(f64),
}

impl SecondsRow {
    fn input(self) -> WarningCountdownInput {
        match self {
            Self::Whole(value) => WarningCountdownInput::Whole(value),
            Self::Fractional(value) => {
                assert_ne!(value.classify(), std::num::FpCategory::Infinite);
                assert_ne!(value.classify(), std::num::FpCategory::Nan);
                WarningCountdownInput::Fractional
            }
        }
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Choices {
    pub(crate) trigger: Option<WarningTrigger>,
    pub(crate) slot: Option<u8>,
    pub(crate) replacement_timing: Option<WarningTimingChoice>,
    pub(crate) successor: Option<String>,
    pub(crate) music: Option<WarningMusic>,
    pub(crate) countdown_seconds: Option<SecondsRow>,
    pub(crate) progress_key: Option<ProgressKey>,
}

impl Choices {
    fn candidate(&self) -> WarningCandidate<'_> {
        WarningCandidate {
            trigger: self.trigger,
            slot: self.slot,
            replacement_timing: self.replacement_timing,
            successor: self.successor.as_deref(),
            music: self.music,
            countdown_seconds: self.countdown_seconds.map(SecondsRow::input),
            progress_key: self.progress_key.map(|key| AreaBoss {
                area: key.area,
                boss: key.boss,
            }),
        }
    }

    pub(crate) fn rules(&self) -> WarningRules {
        self.candidate().warning_rules().unwrap()
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
    family: WarningSuccessorFamily,
    immediate_successor: Option<String>,
    sprite_batches: Vec<Art>,
    foreground_batches: Vec<Art>,
}

fn control_art(rows: &[Art], fallback: Art) -> Vec<Art> {
    match rows {
        [] => Vec::from([fallback]),
        _ => rows.to_vec(),
    }
}

impl Named {
    fn valid_control(&self) -> Self {
        Self {
            name: self.name.clone(),
            family: WarningSuccessorFamily::Warning,
            immediate_successor: None,
            sprite_batches: control_art(&self.sprite_batches, Art::SpriteA),
            foreground_batches: control_art(&self.foreground_batches, Art::BackgroundA),
        }
    }

    fn batches(&self) -> NamedArt<'_, Vec<Vec<Art>>> {
        NamedArt {
            row: self,
            art: self.runs(),
        }
    }

    fn runs(&self) -> Vec<Vec<Art>> {
        actors::warning::schedule::warning_schedule(&self.sprite_batches, &self.foreground_batches)
            .map(|run| run.copied().collect())
            .collect()
    }
}

struct NamedArt<'a, T> {
    row: &'a Named,
    art: T,
}

impl<T> NamedArt<'_, T> {
    fn map<'b, U>(&'b self, prepare: impl FnOnce(&'b T) -> U) -> NamedArt<'b, U> {
        NamedArt {
            row: self.row,
            art: prepare(&self.art),
        }
    }
}

impl NamedArt<'_, Vec<Vec<Art>>> {
    fn pictures(&self) -> NamedArt<'_, Vec<Vec<WarningArtUpdate<'_, Art>>>> {
        self.map(|runs| runs.iter().map(|row| warning::art_run(row)).collect())
    }
}

fn reference_art() -> Named {
    Named {
        name: REFERENCE_WARNING.into(),
        family: WarningSuccessorFamily::Warning,
        immediate_successor: None,
        sprite_batches: Vec::from([Art::SpriteA; 7]),
        foreground_batches: Vec::from([Art::BackgroundA; 8]),
    }
}

fn with_content<R>(
    reference: &WarningReference,
    rows: &[Named],
    check: impl FnOnce(&WarningContent<'_, Art>, &[WarningDefinition<'_, Art>]) -> R,
) -> R {
    let common = reference_art();
    let batches = std::iter::once(&common)
        .chain(rows)
        .map(Named::batches)
        .collect::<Vec<_>>();
    let pictures = batches.iter().map(NamedArt::pictures).collect::<Vec<_>>();
    let schedules = pictures
        .iter()
        .map(|picture| picture.map(|runs| runs.iter().map(Vec::as_slice).collect::<Vec<_>>()))
        .collect::<Vec<_>>();
    let heading = [PositionedGlyph {
        cell: Pair { x: 11, y: 6 },
        glyph: warning::look(0),
    }];
    let lettering = warning::english_cells(&reference.text);
    let glow = warning::glow();
    let contents = schedules
        .iter()
        .map(|source| {
            source.map(|schedule| WarningContent {
                schedule,
                heading: &heading,
                english: &lettering.english,
                subtitle: None,
                glow: &glow,
            })
        })
        .collect::<Vec<_>>();
    let (first, extra) = contents.split_first().unwrap();
    let definitions = extra.iter().map(NamedArt::definition).collect::<Vec<_>>();
    check(&first.art, &definitions)
}

impl NamedArt<'_, WarningContent<'_, Art>> {
    fn definition(&self) -> WarningDefinition<'_, Art> {
        WarningDefinition {
            name: &self.row.name,
            family: self.row.family,
            immediate_successor: self.row.immediate_successor.as_deref(),
            content: &self.art,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    stage: Stage,
    outcome: Option<RidleyOutcome>,
    picture: Option<String>,
    door_wait: Option<u16>,
    occupants: Vec<ActorName>,
    head: String,
    waited: Option<i64>,
    countdown: Option<String>,
}

fn door_at(phase: Phase, hold: u16) -> StationActor {
    StationActor::Room(RoomActor::Door(door_vectors::restored(
        &door_fixture::reference(),
        door_vectors::DoorRestore {
            variant: DoorVariant::RidleyDoor,
            phase,
            position: point([0, 0]),
            hold: wait(hold),
        },
    )))
}

impl Before {
    fn roster(&self) -> StationActors {
        assert_eq!(self.head, "WarningReady");
        let roster = station_actors(Vec::from([
            StationActor::Head(Box::new(HeadActor::Ridley(returned_ridley()))),
            door_at(Phase::Locked, self.door_wait.unwrap_or(2)),
        ]));
        assert_eq!(actor_names(&roster), self.occupants);
        if let Some(picture) = &self.picture {
            assert_eq!(picture, "Returned");
        }
        if let Some(countdown) = &self.countdown {
            assert_eq!(countdown, "Dormant");
        }
        roster
    }

    fn progress(&self) -> StationProgress {
        StationProgress {
            stage: self.stage,
            ridley: self.outcome.unwrap_or(RidleyOutcome::Undefeated),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Operation {
    Restore,
    Held,
    Runs,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    op: Operation,
    occupants: Vec<ActorName>,
    waited: Option<i64>,
    turns: Vec<u8>,
    head: Option<String>,
    stage: Option<Stage>,
    outcome: Option<RidleyOutcome>,
    picture: Option<String>,
    door_wait: Option<u16>,
    successor: Option<String>,
    art_loads: Option<usize>,
    art: Option<Vec<Art>>,
    heading: Option<String>,
    music_track: Option<String>,
    music_delay: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sequence {
    before: Before,
    steps: Vec<Step>,
    #[serde(default)]
    warning_definitions: Vec<Named>,
    control_successor: Option<String>,
    control_steps: Option<Vec<Step>>,
}

fn start(progress: StationProgress) -> FrameStart {
    FrameStart {
        samus: ROOM_ORIGIN,
        presence: SamusPresence::InTheRoom,
        progress,
        shake_frames_left: 0,
        random: 19,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Output {
    activation: Option<actors::warning::EscapeActivation>,
    turns: Vec<u8>,
    art: Vec<Art>,
    heading: Option<String>,
    music_track: Option<String>,
    music_delay: Option<u16>,
    successor: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    progress: StationProgress,
    output: Output,
}

fn warning_output(
    turns: Vec<u8>,
    successor: Option<String>,
    effects: &actors::warning::WarningEffects<Art>,
) -> Output {
    for update in effects.picture.art {
        if update.tiles.contains(&Art::DoorA) {
            assert_eq!(update.sheet, WarningSheet::Foreground);
        }
    }
    Output {
        turns,
        successor,
        activation: effects.activation,
        art: effects
            .picture
            .art
            .iter()
            .flat_map(|update| update.tiles.iter().copied())
            .collect(),
        heading: effects
            .picture
            .text()
            .next()
            .map(|_| String::from("Written")),
        music_track: effects
            .music
            .as_ref()
            .map(|request| warning::track_name(request).to_owned()),
        music_delay: effects.music.as_ref().map(|request| request.delay.get()),
    }
}

fn observe(
    turn: actors::population::PopulationTurn<'_, Art>,
    successor: Option<String>,
) -> Observation {
    let station = turn.frame.station;
    assert_eq!(station.random, 19);
    let turns = station.turns.iter().map(|t| t.at.ordinal()).collect();
    let output = match turn.head {
        Some(HeadReport::Warning { effects, .. }) => warning_output(turns, successor, &effects),
        other => {
            assert_eq!(other, None);
            Output {
                turns,
                ..Output::default()
            }
        }
    };
    Observation {
        progress: station.progress,
        output,
    }
}

fn replacement_name(
    live: &LiveWarningEncounter<Art>,
    encounter: &WarningEncounter<Art>,
) -> Option<String> {
    live.actors()
        .ridley()
        .map(|_| encounter.successor().to_owned())
}

fn visit(
    live: &mut LiveWarningEncounter<'_, Art>,
    encounter: &WarningEncounter<'_, Art>,
    progress: StationProgress,
    opportunity: Option<WarningTurnMode>,
) -> Result<Observation, actors::population::PopulationRefusal> {
    visit_with_content(
        live,
        (encounter, encounter.definition()),
        progress,
        opportunity,
    )
}

fn visit_with_content(
    live: &mut LiveWarningEncounter<'_, Art>,
    (encounter, content): (&WarningEncounter<'_, Art>, &WarningContent<'_, Art>),
    progress: StationProgress,
    opportunity: Option<WarningTurnMode>,
) -> Result<Observation, actors::population::PopulationRefusal> {
    let inputs = TurnInputs {
        head: support::population::HEAD,
        ridley_content: &ridley_content(&stand_in_content()),
        door_program: &door_fixture::reference(),
        vent_content: &vent_fixture::vent_content(),
        overlay_program: &actors::shaft::overlay::OverlayProgram::new(
            actors::shaft::picture::FigureId(0),
            Frames::ONE,
        ),
        owners: support::population::PALETTE_OWNERS,
        warning: opportunity.map(|mode| WarningVisit {
            mode,
            fade_steps: FadeSteps::NONE,
            language: types::options::Language::English,
            foreground: warning::foreground(),
            content,
        }),
        lights: None,
        camera: ROOM_ORIGIN,
        contact: None,
        view: None,
        drawn: 0,
        rules: Rules::default(),
    };
    let successor = replacement_name(live, encounter);
    let turn = live.advance(
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start(progress)),
        &inputs,
    )?;
    Ok(observe_turn(turn, successor, progress))
}

fn observe_turn(
    turn: Option<actors::population::PopulationTurn<'_, Art>>,
    successor: Option<String>,
    progress: StationProgress,
) -> Observation {
    match turn {
        Some(completed) => observe(completed, successor),
        None => Observation {
            progress,
            output: Output::default(),
        },
    }
}

fn check_refusal(
    live: &mut LiveWarningEncounter<'_, Art>,
    encounter: &WarningEncounter<'_, Art>,
    progress: StationProgress,
) {
    let saved = live.save();
    if saved.waited == Some(1) {
        assert_eq!(
            visit(live, encounter, progress, None),
            Err(actors::population::PopulationRefusal::Warning)
        );
        assert_eq!(live.save(), saved);
    }
}

struct Playback<'a> {
    fallback: &'a WarningContent<'a, Art>,
    live: LiveWarningEncounter<'a, Art>,
    encounter: &'a WarningEncounter<'a, Art>,
    progress: StationProgress,
}

impl Playback<'_> {
    fn play(mut self, before: &Before, steps: &[Step]) -> Output {
        assert_ne!(steps.len(), 0);
        let mut first = None;
        for step in steps {
            let observation = self.run(&step.op);
            step.check_context(&self.live, &observation, before);
            step.check(&self.live, self.encounter, &observation);
            let _ = first.get_or_insert(observation.output);
        }
        first.unwrap()
    }

    fn visit(&mut self, mode: WarningTurnMode) -> Observation {
        visit_with_content(
            &mut self.live,
            (self.encounter, self.fallback),
            self.progress,
            Some(mode),
        )
        .unwrap()
    }

    fn run(&mut self, op: &Operation) -> Observation {
        let saved = self.live.save();
        let progress = self.progress;
        let encounter = self.encounter;
        let observed = match op {
            Operation::Restore => {
                let serialized = toml::to_string(&saved).unwrap();
                self.live = encounter
                    .restore(toml::from_str(&serialized).unwrap())
                    .unwrap();
                assert_eq!(self.live.save(), saved);
                Observation {
                    progress,
                    output: Output::default(),
                }
            }
            Operation::Held => {
                let held = self.visit(WarningTurnMode::Held);
                assert_eq!(self.live.save(), saved);
                held
            }
            Operation::Runs => {
                check_refusal(&mut self.live, encounter, progress);
                self.visit(WarningTurnMode::Playing)
            }
        };
        self.progress = observed.progress;
        observed
    }
}

impl Step {
    fn check_context(
        &self,
        live: &LiveWarningEncounter<Art>,
        observation: &Observation,
        before: &Before,
    ) {
        let output = &observation.output;
        let progress = observation.progress;
        if before.door_wait.is_some() && matches!(self.op, Operation::Runs) {
            assert_eq!(
                self.head.as_deref(),
                live.actors().ridley().map(|_| "WarningReady")
            );
        }
        if before.door_wait.is_some() {
            assert_eq!(self.stage, Some(progress.stage));
            assert_eq!(self.outcome, Some(progress.ridley));
            assert_eq!(
                self.door_wait,
                Some(live.actors().doors().next().unwrap().cursor.hold.get())
            );
            assert_eq!(
                self.picture.as_deref(),
                live.actors().ridley().map(|_| "Returned")
            );
        } else {
            assert_ne!(output.art.len(), 0);
            assert_eq!(self.art.as_ref(), Some(&output.art));
        }
    }

    fn check(
        &self,
        live: &LiveWarningEncounter<Art>,
        encounter: &WarningEncounter<Art>,
        observation: &Observation,
    ) {
        let output = &observation.output;
        assert_eq!(output.activation, None);
        assert_eq!(output.turns, self.turns);
        assert_eq!(output.successor, self.successor);
        if let Some(art) = &self.art {
            assert_eq!(&output.art, art);
        }
        assert_eq!(output.heading, self.heading);
        assert_eq!(output.music_track, self.music_track);
        assert_eq!(output.music_delay, self.music_delay);
        assert_eq!(actor_names(live.actors()), self.occupants);
        assert_eq!(live.save().waited, self.waited);
        self.check_state(live, encounter, observation);
    }

    fn check_state(
        &self,
        live: &LiveWarningEncounter<'_, Art>,
        encounter: &WarningEncounter<'_, Art>,
        observation: &Observation,
    ) {
        let progress = observation.progress;
        if let Some(stage) = self.stage {
            assert_eq!(progress.stage, stage);
        }
        if let Some(outcome) = self.outcome {
            assert_eq!(progress.ridley, outcome);
        }
        if let Some(wait) = self.door_wait {
            assert_eq!(
                live.actors().doors().next().unwrap().cursor.hold.get(),
                wait
            );
        }
        if let Some(head) = &self.head {
            assert_eq!(head, "WarningReady");
            assert_eq!(live.actors().ridley(), Some(&returned_ridley()));
        }
        if let Some(picture) = &self.picture {
            assert_eq!(picture, "Returned");
            assert_eq!(live.actors().last_ridley(), Some(&returned_ridley()));
            assert_eq!(observation.output.art.len(), 0);
        }
        self.check_loads(live, encounter);
    }

    fn check_loads(&self, live: &LiveWarningEncounter<Art>, encounter: &WarningEncounter<Art>) {
        let loads = live
            .actors()
            .warning()
            .and_then(|warning| match warning.phase {
                WarningPhase::SettingArt(n) => Some(n.get()),
                WarningPhase::Heading(_) => Some(encounter.definition().schedule.len()),
                WarningPhase::WarningReady
                | WarningPhase::SubtitleWait { .. }
                | WarningPhase::Typing(_)
                | WarningPhase::EscapeReady
                | WarningPhase::Escape => None,
            });
        assert_eq!(loads, self.art_loads);
        assert_eq!(loads.is_some(), live.actors().warning().is_some());
    }
}

impl Sequence {
    pub(crate) fn check(&self, choices: &Choices, reference: &WarningReference) -> Option<String> {
        with_content(reference, &self.warning_definitions, |common, defs| {
            self.exercise(choices, common, defs);
        });
        None
    }

    fn exercise(
        &self,
        choices: &Choices,
        common: &WarningContent<'_, Art>,
        defs: &[WarningDefinition<'_, Art>],
    ) {
        let actors = self.before.roster();
        let selected =
            WarningEncounter::admit(choices.candidate(), common, defs, |_| true).unwrap();
        assert_eq!(self.before.waited, None);
        let control = WarningEncounter::admit(
            WarningCandidate {
                successor: self.control_successor.as_deref(),
                ..WarningCandidate::default()
            },
            common,
            defs,
            |_| true,
        )
        .unwrap();
        let observed = Playback {
            fallback: common,
            encounter: &selected,
            live: selected.begin(self.before.roster()).unwrap(),
            progress: self.before.progress(),
        }
        .play(&self.before, &self.steps);
        match &self.control_steps {
            Some(steps) => {
                assert_ne!(self.control_successor, None);
                assert_eq!(steps.len(), control.definition().schedule.len());
                assert_eq!(self.steps.len(), selected.definition().schedule.len());
                let other = self.play_control(common, &control, steps);
                assert_ne!(observed.art, other.art);
            }
            None => self.check_timing(&control, actors, &observed),
        }
    }

    fn play_control(
        &self,
        common: &WarningContent<Art>,
        control: &WarningEncounter<Art>,
        steps: &[Step],
    ) -> Output {
        let control_live = control.begin(self.before.roster()).unwrap();
        Playback {
            fallback: common,
            encounter: control,
            live: control_live,
            progress: self.before.progress(),
        }
        .play(&self.before, steps)
    }

    fn check_timing(
        &self,
        control: &WarningEncounter<'_, Art>,
        actors: StationActors,
        observed: &Output,
    ) {
        assert_eq!(self.control_successor, None);
        assert_eq!(self.steps.len(), 1);
        let mut live = control.begin(actors).unwrap();
        let Observation {
            progress,
            output: other,
        } = visit(
            &mut live,
            control,
            self.before.progress(),
            Some(WarningTurnMode::Playing),
        )
        .unwrap();
        assert_eq!(progress, self.before.progress());
        assert_eq!(other.turns, observed.turns);
        assert_eq!(other.activation, None);
        assert_eq!(other.music_track, None);
        assert_eq!(live.waited(), None);
        assert_eq!(
            actor_names(live.actors()),
            [ActorName::Warning, ActorName::Door]
        );
        assert_eq!(other.successor.as_deref(), Some(REFERENCE_WARNING));
        assert_ne!(other.art.len(), 0);
        assert_eq!(observed.art.len(), 0);
        assert_eq!(live.actors().doors().next().unwrap().cursor.hold.get(), 1);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Restore {
    id: String,
    entries: Vec<String>,
    rules: Choices,
    before: Before,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preserved {
    preserve_admitted_rules: Option<String>,
    preserve_resolved_definition: Option<String>,
    preserve_checkpoint: String,
    effects: Vec<String>,
}

impl Preserved {
    fn check(&self, expected: Option<&str>) {
        assert_eq!(self.preserve_admitted_rules.as_deref(), expected);
        assert_eq!(self.preserve_resolved_definition.as_deref(), expected);
        assert_eq!(self.preserve_checkpoint, "Preserved");
        assert_eq!(self.effects.len(), 0);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fault {
    reason: WarningRefusal,
    #[serde(default)]
    rules: Choices,
    #[serde(default)]
    warning_definitions: Vec<Named>,
    unavailable: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Accepted {
    successor: String,
    effects: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rejections {
    id: String,
    entries: Vec<String>,
    admitted: Choices,
    warning_definitions: Vec<Named>,
    before: Before,
    candidate_context: String,
    candidate: Choices,
    accepted: Accepted,
    after: Preserved,
    reject: Vec<Fault>,
}

fn attempt(
    reference: &WarningReference,
    choices: WarningCandidate<'_>,
    definitions: &[Named],
    unavailable: Option<&str>,
) -> Result<String, WarningRefusal> {
    with_content(reference, definitions, |common, defs| {
        WarningEncounter::admit(choices, common, defs, |resource| match resource {
            WarningResource::HeadSlot => unavailable != Some("HeadSlot"),
            WarningResource::Track(track) => Some(track.name()) != unavailable,
        })
        .map(|e| e.successor().to_owned())
    })
}

impl Fault {
    fn check(&self, reference: &WarningReference, base: WarningCandidate<'_>) {
        let patch = self.rules.candidate();
        let candidate = WarningCandidate {
            trigger: patch.trigger.or(base.trigger),
            slot: patch.slot.or(base.slot),
            replacement_timing: patch.replacement_timing.or(base.replacement_timing),
            successor: patch.successor.or(base.successor),
            music: patch.music.or(base.music),
            progress_key: patch.progress_key.or(base.progress_key),
            countdown_seconds: patch.countdown_seconds.or(base.countdown_seconds),
        };
        let definitions = &self.warning_definitions;
        if let Some(first) = definitions.first() {
            let valid = first.valid_control();
            assert_eq!(
                attempt(reference, candidate, std::slice::from_ref(&valid), None).unwrap(),
                valid.name
            );
        }
        if self.unavailable.is_some() {
            let _ = attempt(reference, candidate, definitions, None).unwrap();
        }
        let refusal = attempt(
            reference,
            candidate,
            definitions,
            self.unavailable.as_deref(),
        )
        .unwrap_err();
        assert_eq!(refusal, self.reason);
    }
}

impl Choices {
    fn track(&self) -> Option<&str> {
        match self.music {
            Some(WarningMusic::StationTheme) => Some("station_theme"),
            Some(WarningMusic::Escape) => Some("escape"),
            _ => None,
        }
    }
}

impl Rejections {
    fn check_retained(&self, retained: &WarningEncounter<Art>) {
        assert_eq!(retained.timing(), WarningTiming::NextEligibleTurn);
        assert_eq!(
            Some(retained.successor()),
            self.admitted.successor.as_deref()
        );
        assert_eq!(Some(retained.rules().track().name()), self.admitted.track());
        let activation = retained.rules().activation();
        assert_eq!(
            Some(activation.defeat.boss()),
            self.admitted.candidate().progress_key
        );
        assert_eq!(
            Some(WarningCountdownInput::Whole(
                i64::from(activation.countdown.minutes)
                    .saturating_mul(60)
                    .saturating_add(i64::from(activation.countdown.seconds))
            )),
            self.admitted.candidate().countdown_seconds
        );
    }

    fn check(&self, reference: &WarningReference) {
        check_label(&self.id, &self.entries);
        assert_eq!(self.candidate_context, "FreshPreplay");
        with_content(reference, &self.warning_definitions, |common, defs| {
            self.exercise(reference, common, defs);
        });
    }

    fn exercise(
        &self,
        reference: &WarningReference,
        common: &WarningContent<'_, Art>,
        defs: &[WarningDefinition<'_, Art>],
    ) {
        let retained =
            WarningEncounter::admit(self.admitted.candidate(), common, defs, |_| true).unwrap();
        let live = retained
            .restore(SavedWarningEncounter {
                actors: self.before.roster(),
                waited: self.before.waited,
            })
            .unwrap();
        let saved = live.save();
        let timing = retained.timing();
        let successor = retained.successor();
        let rules = retained.rules();
        let schedule = retained.definition().schedule;
        assert_eq!(self.reject.len(), 16);
        self.check_retained(&retained);
        let base = self.candidate.candidate();
        assert_eq!(
            attempt(reference, base, &[], None).unwrap(),
            self.accepted.successor
        );
        assert_eq!(self.accepted.effects.len(), 0);
        for fault in &self.reject {
            fault.check(reference, base);
            assert_eq!(live.save(), saved);
            assert_eq!(retained.timing(), timing);
            assert_eq!(retained.successor(), successor);
            assert_eq!(retained.rules(), rules);
            assert_eq!(retained.definition().schedule, schedule);
            self.after.check(Some("Preserved"));
        }
        self.resume(&retained, live, saved);
    }

    fn resume(
        &self,
        retained: &WarningEncounter<Art>,
        mut live: LiveWarningEncounter<Art>,
        saved: SavedWarningEncounter,
    ) {
        let Observation {
            progress,
            output: resumed,
        } = visit(
            &mut live,
            retained,
            self.before.progress(),
            Some(WarningTurnMode::Playing),
        )
        .unwrap();
        assert_eq!(
            resumed.art,
            self.warning_definitions
                .iter()
                .find(|d| d.name == retained.successor())
                .unwrap()
                .runs()
                .first()
                .unwrap()
                .clone()
        );
        assert_eq!(resumed.music_track.as_deref(), self.admitted.track());
        assert_eq!(resumed.successor, self.admitted.successor);
        assert_eq!(live.waited(), None);
        assert_eq!(resumed.activation, None);
        assert_eq!(progress, self.before.progress());
        check_escape(&mut live, retained, progress);
        let mut leaving = retained.restore(saved).unwrap();
        leaving.leave();
        assert_eq!(leaving.waited(), None);
        assert_eq!(leaving.actors(), &StationActors::empty());
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    occupant: Option<ActorName>,
    head: Option<String>,
    waited: Option<i64>,
    replacement_timing: Option<WarningTimingChoice>,
    trigger: Option<WarningTrigger>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BadRestore {
    id: String,
    entries: Vec<String>,
    rules: Choices,
    ready: Cut,
    reject: Vec<Cut>,
    after: Preserved,
}

impl BadRestore {
    fn check_cut(&self, cut: &Cut, common: &WarningContent<Art>, defs: &[WarningDefinition<Art>]) {
        let base = self.rules.candidate();
        let candidate = WarningCandidate {
            trigger: cut.trigger.or(base.trigger),
            replacement_timing: cut.replacement_timing.or(base.replacement_timing),
            ..base
        };
        let result = WarningEncounter::admit(candidate, common, defs, |_| true);
        match cut.trigger {
            Some(WarningTrigger::Unsupported) => {
                assert_eq!(result.err(), Some(WarningRefusal::UnsupportedTrigger));
            }
            _ => assert_eq!(
                result
                    .unwrap()
                    .restore(SavedWarningEncounter {
                        actors: self.actors(cut),
                        waited: cut.waited.or(self.ready.waited)
                    })
                    .err(),
                Some(actors::population::PopulationRefusal::Station)
            ),
        }
    }

    fn actors(&self, cut: &Cut) -> StationActors {
        let occupant = cut.occupant.or(self.ready.occupant).unwrap();
        let phase = cut.head.as_ref().or(self.ready.head.as_ref()).unwrap();
        let actor = match (occupant, phase.as_str()) {
            (ActorName::Ridley, "WarningReady") => Some(StationActor::Head(Box::new(
                HeadActor::Ridley(returned_ridley()),
            ))),
            (ActorName::Ridley, "Holding") | (ActorName::Warning, _) => Some(named_actor(occupant)),
            _ => None,
        }
        .unwrap();
        station_actors(Vec::from([actor]))
    }

    fn check(&self, reference: &WarningReference) {
        check_label(&self.id, &self.entries);
        with_content(reference, &[], |common, defs| self.exercise(common, defs));
    }

    fn exercise(&self, common: &WarningContent<'_, Art>, defs: &[WarningDefinition<'_, Art>]) {
        let base = self.rules.candidate();
        let admitted = WarningEncounter::admit(base, common, defs, |_| true).unwrap();
        let live = admitted
            .restore(SavedWarningEncounter {
                actors: self.actors(&self.ready),
                waited: self.ready.waited,
            })
            .unwrap();
        let saved = live.save();
        assert_eq!(
            admitted
                .restore(SavedWarningEncounter {
                    actors: self.actors(&self.ready),
                    waited: None
                })
                .err(),
            Some(actors::population::PopulationRefusal::Station)
        );
        assert_eq!(self.reject.len(), 6);
        assert_eq!(
            self.reject
                .iter()
                .filter(|cut| cut.trigger == Some(WarningTrigger::Unsupported))
                .count(),
            1
        );
        for cut in &self.reject {
            self.check_cut(cut, common, defs);
            assert_eq!(live.save(), saved);
            self.after.check(None);
        }
    }
}

impl Restore {
    fn check(&self, common: &WarningContent<Art>, defs: &[WarningDefinition<Art>]) {
        let encounter =
            WarningEncounter::admit(self.rules.candidate(), common, defs, |_| true).unwrap();
        let live = encounter
            .restore(SavedWarningEncounter {
                actors: self.before.roster(),
                waited: self.before.waited,
            })
            .unwrap();
        let _ = Playback {
            fallback: common,
            encounter: &encounter,
            live,
            progress: self.before.progress(),
        }
        .play(&self.before, &self.steps);
    }
}

pub(crate) fn direct(file: &VectorFile) {
    assert_ne!(file.encounter_restore.len(), 0);
    assert_ne!(file.encounter_rejections.len(), 0);
    assert_ne!(file.encounter_restore_rejections.len(), 0);
    for row in &file.encounter_restore {
        assert_eq!(row.steps.len(), 6);
        check_label(&row.id, &row.entries);
        with_content(&file.warning_reference, &[], |common, defs| {
            row.check(common, defs);
        });
    }
    for row in &file.encounter_rejections {
        row.check(&file.warning_reference);
    }
    for row in &file.encounter_restore_rejections {
        row.check(&file.warning_reference);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorBefore {
    stage: Stage,
    occupants: Vec<ActorName>,
    door_kind: DoorKind,
    door_phase: Phase,
    door_wait: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum DoorMark {
    FromReport,
    ReferenceOnly,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorCase {
    marked: DoorMark,
    outcome: RidleyOutcome,
    door_phase: Phase,
    door_wait: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Progress {
    id: String,
    entries: Vec<String>,
    from: String,
    before: DoorBefore,
    cases: Vec<DoorCase>,
}

fn check_escape(
    live: &mut LiveWarningEncounter<'_, Art>,
    retained: &WarningEncounter<'_, Art>,
    progress: StationProgress,
) {
    let ordinary = Some(WarningTurnMode::Playing);
    let report = (0..512)
        .find_map(|_| advance_escape(live, retained, progress))
        .unwrap();
    let escaped = report.progress;
    let activation = report.output.activation.unwrap();
    assert_eq!(activation, retained.rules().activation());
    assert_eq!(escaped.stage, Stage::Escape);
    assert_eq!(escaped.ridley, RidleyOutcome::Defeated);
    assert_eq!(
        visit(live, retained, escaped, ordinary)
            .unwrap()
            .output
            .activation,
        None
    );
    check_return(retained.rules(), activation.defeat);
}

fn advance_escape(
    live: &mut LiveWarningEncounter<Art>,
    retained: &WarningEncounter<Art>,
    progress: StationProgress,
) -> Option<Observation> {
    let phase = live.actors().warning().unwrap().phase;
    let report = visit(live, retained, progress, Some(WarningTurnMode::Playing)).unwrap();
    assert_eq!(report.output.music_track, None);
    if phase == WarningPhase::EscapeReady {
        Some(report)
    } else {
        assert_eq!(report.output.activation, None);
        assert_eq!(report.progress.stage, Stage::Getaway);
        assert_eq!(report.progress.ridley, RidleyOutcome::Undefeated);
        assert_eq!(report.progress, progress);
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
struct DoorResult {
    outcome: RidleyOutcome,
    phase: Phase,
    wait: u16,
}

fn check_return(rules: WarningRules, reported: CeresDefeat) {
    let before = DoorBefore {
        stage: Stage::Calm,
        occupants: Vec::from([ActorName::Door]),
        door_kind: DoorKind::RidleyDoor,
        door_phase: Phase::Locked,
        door_wait: 1,
    };
    assert_eq!(
        door_read(rules, reported, &before),
        DoorResult {
            outcome: RidleyOutcome::Defeated,
            phase: Phase::Closed,
            wait: 2
        }
    );
    assert_eq!(
        door_read(rules, CeresDefeat::MainBoss, &before),
        DoorResult {
            outcome: RidleyOutcome::Undefeated,
            phase: Phase::Locked,
            wait: 2
        }
    );
}

fn door_progress(rules: WarningRules, marked: CeresDefeat, before: &DoorBefore) -> StationProgress {
    let key = marked.boss();
    rules.progress(
        before.stage,
        &EnumMap::from_fn(|area| types::Set::from_fn(|boss| area == key.area && boss == key.boss)),
    )
}

fn door_population() -> actors::Population {
    actors::Population {
        entries: Vec::from([actors::PopulationEntry {
            family: actors::ActorFamily::RidleyDoor,
            place: ROOM_ORIGIN,
        }]),
        random: shared_random::RandomNumber(19),
    }
}

fn door_read(rules: WarningRules, marked: CeresDefeat, before: &DoorBefore) -> DoorResult {
    let progress = door_progress(rules, marked, before);
    let program = door_fixture::reference();
    let answer = actors::answer_population(
        &door_population(),
        progress,
        &support::population::colour_sets(),
        &program,
    )
    .unwrap();
    let placed = answer.placement;

    assert_eq!(actor_names(&placed.actors), before.occupants);
    assert_eq!(
        placed.actors.doors().next().unwrap().kind(),
        before.door_kind
    );
    assert_eq!(before.door_phase, Phase::Locked);
    let actors = station_actors(Vec::from([door_at(Phase::Locked, before.door_wait)]));
    let turn = actors
        .take_turns_with(
            &start(placed.station),
            DoorRules {
                rules: Rules::default(),
                program: &program,
            },
            |_, _, _| None,
        )
        .unwrap();
    let door = turn.actors.doors().next().unwrap();
    DoorResult {
        outcome: placed.station.ridley,
        phase: door.presentation(&program).unwrap().phase,
        wait: door.cursor.hold.get(),
    }
}

#[test]
fn reported_defeat_reaches_the_locked_door() {
    let file = vector_file();
    assert_ne!(file.encounter_progress.len(), 0);
    for row in &file.encounter_progress {
        check_label(&row.id, &row.entries);
        let source = file.vector.iter().find(|v| v.id == row.from).unwrap();
        let report = observe_warning(source, &file.warning_reference)
            .effects
            .defeat
            .unwrap();
        assert_eq!(row.cases.len(), 2);
        assert_eq!(
            row.cases
                .iter()
                .filter(|case| matches!(case.marked, DoorMark::FromReport))
                .count(),
            1
        );
        for case in &row.cases {
            let marked = match case.marked {
                DoorMark::FromReport => report,
                DoorMark::ReferenceOnly => CeresDefeat::MainBoss,
            };
            let observed = door_read(source.rules.choices().rules(), marked, &row.before);
            assert_eq!(
                observed,
                DoorResult {
                    outcome: case.outcome,
                    phase: case.door_phase,
                    wait: case.door_wait
                }
            );
        }
    }
}

#[test]
fn admission_checks_each_run() {
    with_content(&vector_file().warning_reference, &[], |common, defs| {
        let sprite = WarningArtUpdate {
            sheet: WarningSheet::Sprites,
            first_tile: 0,
            tiles: &[Art::SpriteA],
        };
        let foreground = WarningArtUpdate {
            sheet: WarningSheet::Foreground,
            first_tile: 0,
            tiles: &[Art::BackgroundA],
        };
        check_runs(sprite, foreground, |schedule| {
            let content = WarningContent {
                schedule,
                ..*common
            };
            WarningEncounter::admit(WarningCandidate::default(), &content, defs, |_| true).err()
        });
    });
}

fn check_runs(
    sprite: WarningArtUpdate<Art>,
    foreground: WarningArtUpdate<Art>,
    check: impl Fn(&[&[WarningArtUpdate<Art>]]) -> Option<WarningRefusal>,
) {
    let join: &[WarningArtUpdate<Art>] = &[sprite, foreground];
    let prefix: &[WarningArtUpdate<Art>] = &[sprite];
    let suffix: &[WarningArtUpdate<Art>] = &[foreground];
    let empty = WarningArtUpdate {
        tiles: &[],
        ..sprite
    };
    assert_eq!(check(&[join]), None);
    assert_eq!(check(&[prefix, join, suffix]), None);
    let blank = WarningArtUpdate {
        tiles: &[],
        ..foreground
    };
    let missing: &[&[WarningArtUpdate<Art>]] = &[];
    for schedule in [
        missing,
        &[&[]],
        &[prefix],
        &[suffix],
        &[prefix, suffix],
        &[join, &[]],
        &[&[foreground, sprite]],
        &[join, join],
        &[join, prefix],
        &[&[sprite, sprite], join],
        &[join, &[foreground, foreground]],
        &[&[sprite, foreground, sprite]],
        &[&[sprite, sprite, foreground]],
        &[&[empty, foreground]],
        &[join, &[blank]],
    ] {
        assert_eq!(check(schedule), Some(WarningRefusal::IncompatibleArt));
    }
}

#[test]
fn existing_warning_must_fit_selected_art() {
    with_content(&vector_file().warning_reference, &[], |common, defs| {
        let actors = after_first_run(common);
        let saved = SavedWarningEncounter {
            actors: actors.clone(),
            waited: None,
        };
        let long =
            WarningEncounter::admit(WarningCandidate::default(), common, defs, |_| true).unwrap();
        assert_eq!(long.begin(actors.clone()).unwrap().save(), saved);
        assert_eq!(long.restore(saved.clone()).unwrap().save(), saved);
        let join = common.schedule.iter().find(|run| run.len() == 2).unwrap();
        let short = WarningContent {
            schedule: &[*join],
            ..*common
        };
        let definition = WarningDefinition {
            name: "Short",
            family: WarningSuccessorFamily::Warning,
            immediate_successor: None,
            content: &short,
        };
        let candidate = WarningCandidate {
            successor: Some("Short"),
            ..WarningCandidate::default()
        };
        let selected = WarningEncounter::admit(candidate, common, &[definition], |_| true).unwrap();
        assert_eq!(
            selected.begin(actors).err(),
            Some(actors::population::PopulationRefusal::Warning)
        );
        assert_eq!(
            selected.restore(saved).err(),
            Some(actors::population::PopulationRefusal::Warning)
        );
    });
}

fn after_first_run(common: &WarningContent<Art>) -> StationActors {
    let state = WarningState {
        phase: WarningPhase::SettingArt(
            actors::warning::state::WarningArtProgress::new(1, common.schedule.len()).unwrap(),
        ),
        ..WarningState::ready()
    };
    station_actors(Vec::from([StationActor::Head(Box::new(
        HeadActor::Warning {
            state,
            last: returned_ridley(),
        },
    ))]))
}
