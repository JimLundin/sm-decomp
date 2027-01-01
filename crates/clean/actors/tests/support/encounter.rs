use super::*;
use actors::population::{
    HeadReport, ScopedFrameStart, TurnInputs, WarningVisit, encounter::*,
    supplementary::SupplementaryActors,
};
use actors::warning::{
    WarningRules,
    picture::{PositionedGlyph, WarningContent},
    state::WarningPhase,
};
use support::warning::{self, Art};
use types::{Area, BossKind};

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum SecondsRow {
    Whole(i64),
    Fractional(f64),
}

impl SecondsRow {
    fn input(self) -> CountdownInput {
        match self {
            Self::Whole(value) => CountdownInput::Whole(value),
            Self::Fractional(value) => {
                assert!(value.is_finite());
                CountdownInput::Fractional
            }
        }
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Choices {
    trigger: Option<String>,
    slot: Option<u8>,
    replacement_timing: Option<String>,
    successor: Option<String>,
    music: Option<String>,
    countdown_seconds: Option<SecondsRow>,
    progress_key: Option<(Area, BossKind)>,
}

impl Choices {
    fn candidate(&self) -> Candidate<'_> {
        Candidate {
            trigger: self.trigger.as_deref(),
            slot: self.slot,
            replacement_timing: self.replacement_timing.as_deref(),
            successor: self.successor.as_deref(),
            music: self.music.as_deref(),
            countdown_seconds: self.countdown_seconds.map(SecondsRow::input),
            progress_key: self.progress_key,
        }
    }
    pub(super) fn rules(&self) -> WarningRules {
        self.candidate().warning_rules().unwrap()
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
    family: String,
    immediate_successor: Option<String>,
    sprite_batches: Vec<Art>,
    foreground_batches: Vec<Art>,
}

impl Named {
    fn valid_control(&self) -> Self {
        let mut valid = self.clone();
        valid.family = "Warning".into();
        valid.immediate_successor = None;
        if valid.sprite_batches.is_empty() {
            valid.sprite_batches.push(Art::SpriteA);
        }
        if valid.foreground_batches.is_empty() {
            valid.foreground_batches.push(Art::BackgroundA);
        }
        valid
    }

    fn runs(&self) -> Vec<Vec<Art>> {
        actors::warning::schedule::warning_schedule(&self.sprite_batches, &self.foreground_batches)
            .map(|run| run.copied().collect())
            .collect()
    }
}

fn with_content<R>(
    reference: &WarningReference,
    rows: &[Named],
    check: impl FnOnce(&WarningContent<'_, Art>, &[Definition<'_, Art>]) -> R,
) -> R {
    let common = Named {
        name: REFERENCE_WARNING.into(),
        family: "Warning".into(),
        immediate_successor: None,
        sprite_batches: vec![Art::SpriteA; 7],
        foreground_batches: vec![Art::BackgroundA; 8],
    };
    let batches = std::iter::once(&common)
        .chain(rows)
        .map(Named::runs)
        .collect::<Vec<_>>();
    let pictures = batches
        .iter()
        .map(|runs| {
            runs.iter()
                .map(|row| warning::art_run(row))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let schedules = pictures
        .iter()
        .map(|runs| runs.iter().map(Vec::as_slice).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let heading = [PositionedGlyph {
        cell: Pair { x: 11, y: 6 },
        glyph: warning::look(0),
    }];
    let lettering = warning::english_cells(&reference.text);
    let glow = warning::glow();
    let contents = schedules
        .iter()
        .map(|schedule| WarningContent {
            schedule,
            heading: &heading,
            english: &lettering.english,
            subtitle: None,
            glow: &glow,
        })
        .collect::<Vec<_>>();
    let (first, extra) = contents.split_first().unwrap();
    let definitions = rows
        .iter()
        .zip(extra)
        .map(|(row, content)| Definition {
            name: &row.name,
            family: &row.family,
            immediate_successor: row.immediate_successor.as_deref(),
            content,
        })
        .collect::<Vec<_>>();
    check(first, &definitions)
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
        let roster = station_actors(vec![
            StationActor::Head(Box::new(HeadActor::Ridley(returned_ridley()))),
            door_at(Phase::Locked, self.door_wait.unwrap_or(2)),
        ]);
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
struct Step {
    op: String,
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
pub(super) struct Sequence {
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

fn track_name(request: &MusicRequest) -> &str {
    let MusicChange::Track(track) = &request.change else {
        panic!()
    };
    track.name()
}

fn visit(
    live: &mut LiveEncounter<'_, Art>,
    encounter: &Encounter<'_, Art>,
    progress: &mut StationProgress,
    opportunity: Option<WarningTurnMode>,
) -> Result<Output, actors::population::PopulationRefusal> {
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
            content: encounter.definition(),
        }),
        lights: None,
        camera: ROOM_ORIGIN,
        contact: None,
        view: None,
        drawn: 0,
        rules: Rules::default(),
    };
    let replacing = live.actors().ridley().is_some();
    let Some(turn) = live.advance(
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start(*progress)),
        &inputs,
    )?
    else {
        return Ok(Output::default());
    };
    let station = turn.frame.station;
    *progress = station.progress;
    assert_eq!(station.random, 19);
    let mut output = Output {
        turns: station.turns.iter().map(|t| t.at.ordinal()).collect(),
        ..Output::default()
    };
    if let Some(HeadReport::Warning { effects, .. }) = turn.head {
        if replacing {
            output.successor = Some(encounter.successor().into());
        }
        output.activation = effects.activation;
        output.art = effects
            .picture
            .art
            .iter()
            .flat_map(|update| update.tiles.iter().copied())
            .collect();
        if effects.picture.text().next().is_some() {
            output.heading = Some("Written".into());
        }
        if let Some(request) = effects.music {
            output.music_track = Some(track_name(&request).into());
            output.music_delay = Some(request.delay.get());
        }
    } else {
        assert!(turn.head.is_none());
    }
    Ok(output)
}

fn check_refusal(
    live: &mut LiveEncounter<'_, Art>,
    encounter: &Encounter<'_, Art>,
    progress: &mut StationProgress,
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

fn play(
    encounter: &Encounter<'_, Art>,
    before: &Before,
    actors: StationActors,
    steps: &[Step],
) -> Output {
    let mut live = if before.waited.is_some() {
        encounter
            .restore(SavedEncounter {
                actors,
                waited: before.waited,
            })
            .unwrap()
    } else {
        encounter.begin(actors)
    };
    let mut progress = before.progress();
    let mut first = None;
    for step in steps {
        let saved = live.save();
        let output = match step.op.as_str() {
            "Restore" => {
                let serialized = toml::to_string(&saved).unwrap();
                live = encounter
                    .restore(toml::from_str(&serialized).unwrap())
                    .unwrap();
                assert_eq!(live.save(), saved);
                Output::default()
            }
            "Held" => {
                let held = visit(
                    &mut live,
                    encounter,
                    &mut progress,
                    Some(WarningTurnMode::Held),
                )
                .unwrap();
                assert_eq!(live.save(), saved);
                held
            }
            "Runs" => {
                check_refusal(&mut live, encounter, &mut progress);
                visit(
                    &mut live,
                    encounter,
                    &mut progress,
                    Some(WarningTurnMode::Playing),
                )
                .unwrap()
            }
            _ => panic!(),
        };
        assert_eq!(output.activation, None);
        assert_eq!(output.turns, step.turns);
        assert_eq!(output.successor, step.successor);
        if let Some(art) = &step.art {
            assert_eq!(&output.art, art);
        }
        assert_eq!(output.heading, step.heading);
        assert_eq!(output.music_track, step.music_track);
        assert_eq!(output.music_delay, step.music_delay);
        assert_eq!(actor_names(live.actors()), step.occupants);
        assert_eq!(live.save().waited, step.waited);
        if let Some(stage) = step.stage {
            assert_eq!(progress.stage, stage);
        }
        if let Some(outcome) = step.outcome {
            assert_eq!(progress.ridley, outcome);
        }
        if let Some(wait) = step.door_wait {
            assert_eq!(
                live.actors().doors().next().unwrap().cursor.hold.get(),
                wait
            );
        }
        if let Some(head) = &step.head {
            assert_eq!(head, "WarningReady");
            assert_eq!(live.actors().ridley(), Some(&returned_ridley()));
        }
        if let Some(picture) = &step.picture {
            assert_eq!(picture, "Returned");
            assert_eq!(live.actors().last_ridley(), Some(&returned_ridley()));
            assert_eq!(output.art.len(), 0);
        }
        if let Some(loads) = step.art_loads {
            let actual = match live.actors().warning().unwrap().phase {
                WarningPhase::SettingArt(n) => n.get(),
                WarningPhase::Heading(_) => encounter.definition().schedule.len(),
                WarningPhase::WarningReady
                | WarningPhase::SubtitleWait { .. }
                | WarningPhase::Typing(_)
                | WarningPhase::EscapeReady
                | WarningPhase::Escape => panic!(),
            };
            assert_eq!(actual, loads);
        }
        let _ = first.get_or_insert(output);
    }
    first.unwrap()
}

impl Sequence {
    pub(super) fn check(&self, choices: &Choices, reference: &WarningReference) {
        with_content(reference, &self.warning_definitions, |common, defs| {
            self.exercise(choices, common, defs);
        });
    }
    fn exercise(
        &self,
        choices: &Choices,
        common: &WarningContent<'_, Art>,
        defs: &[Definition<'_, Art>],
    ) {
        let actors = self.before.roster();
        let selected = Encounter::admit(choices.candidate(), common, defs, |_| true).unwrap();
        assert_eq!(self.before.waited, None);
        let control = Encounter::admit(
            Candidate {
                successor: self.control_successor.as_deref(),
                ..Candidate::default()
            },
            common,
            defs,
            |_| true,
        )
        .unwrap();
        if let Some(steps) = &self.control_steps {
            let other = play(&control, &self.before, actors.clone(), steps);
            let observed = play(&selected, &self.before, actors, &self.steps);
            assert_ne!(observed.art, other.art);
        } else {
            let mut live = control.begin(actors.clone());
            let mut progress = self.before.progress();
            let other = visit(
                &mut live,
                &control,
                &mut progress,
                Some(WarningTurnMode::Playing),
            )
            .unwrap();
            let observed = play(&selected, &self.before, actors, &self.steps);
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Restore {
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
    reason: String,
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
pub(super) struct Rejections {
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
    choices: Candidate<'_>,
    definitions: &[Named],
    unavailable: Option<&str>,
) -> Result<String, Refusal> {
    with_content(reference, definitions, |common, defs| {
        Encounter::admit(choices, common, defs, |resource| match resource {
            Resource::HeadSlot => unavailable != Some("HeadSlot"),
            Resource::Track(track) => Some(track.name()) != unavailable,
        })
        .map(|e| e.successor().to_owned())
    })
}

impl Fault {
    fn check(&self, reference: &WarningReference, base: Candidate<'_>) {
        let patch = self.rules.candidate();
        let candidate = Candidate {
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
        assert_eq!(format!("{refusal:?}"), self.reason);
    }
}

impl Rejections {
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
        defs: &[Definition<'_, Art>],
    ) {
        let retained = Encounter::admit(self.admitted.candidate(), common, defs, |_| true).unwrap();
        let mut live = retained
            .restore(SavedEncounter {
                actors: self.before.roster(),
                waited: self.before.waited,
            })
            .unwrap();
        let saved = live.save();
        let before = (
            retained.timing(),
            retained.successor(),
            retained.rules(),
            retained.definition().schedule,
        );
        assert_eq!(retained.timing(), Timing::NextEligibleTurn);
        assert_eq!(
            Some(retained.successor()),
            self.admitted.successor.as_deref()
        );
        assert_eq!(
            Some(retained.rules().track().name()),
            self.admitted.music.as_deref()
        );
        let activation = retained.rules().activation();
        assert_eq!(
            Some((activation.defeat.boss().area, activation.defeat.boss().boss)),
            self.admitted.progress_key
        );
        assert_eq!(
            Some(CountdownInput::Whole(
                i64::from(activation.countdown.minutes)
                    .saturating_mul(60)
                    .saturating_add(i64::from(activation.countdown.seconds))
            )),
            self.admitted.candidate().countdown_seconds
        );
        let base = self.candidate.candidate();
        assert_eq!(
            attempt(reference, base, &[], None).unwrap(),
            self.accepted.successor
        );
        assert_eq!(self.accepted.effects.len(), 0);
        for fault in &self.reject {
            fault.check(reference, base);
            assert_eq!(live.save(), saved);
            assert_eq!(
                (
                    retained.timing(),
                    retained.successor(),
                    retained.rules(),
                    retained.definition().schedule
                ),
                before
            );
            self.after.check(Some("Preserved"));
        }
        let mut progress = self.before.progress();
        let resumed = visit(
            &mut live,
            &retained,
            &mut progress,
            Some(WarningTurnMode::Playing),
        )
        .unwrap();
        assert_eq!(
            resumed.art,
            self.warning_definitions
                .iter()
                .find(|d| d.name == retained.successor())
                .unwrap()
                .runs()[0]
        );
        assert_eq!(resumed.music_track, self.admitted.music);
        assert_eq!(resumed.successor, self.admitted.successor);
        assert_eq!(live.waited(), None);
        assert_eq!(resumed.activation, None);
        assert_eq!(progress, self.before.progress());
        check_escape(&mut live, &retained, progress);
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
    replacement_timing: Option<String>,
    trigger: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BadRestore {
    id: String,
    entries: Vec<String>,
    rules: Choices,
    ready: Cut,
    reject: Vec<Cut>,
    after: Preserved,
}

impl BadRestore {
    fn actors(&self, cut: &Cut) -> StationActors {
        let occupant = cut.occupant.or(self.ready.occupant).unwrap();
        let phase = cut.head.as_ref().or(self.ready.head.as_ref()).unwrap();
        let actor = match (occupant, phase.as_str()) {
            (ActorName::Ridley, "WarningReady") => {
                StationActor::Head(Box::new(HeadActor::Ridley(returned_ridley())))
            }
            (ActorName::Ridley, "Holding") | (ActorName::Warning, _) => named_actor(occupant),
            _ => panic!(),
        };
        station_actors(vec![actor])
    }
    fn check(&self, reference: &WarningReference) {
        check_label(&self.id, &self.entries);
        with_content(reference, &[], |common, defs| self.exercise(common, defs));
    }
    fn exercise(&self, common: &WarningContent<'_, Art>, defs: &[Definition<'_, Art>]) {
        let base = self.rules.candidate();
        let admitted = Encounter::admit(base, common, defs, |_| true).unwrap();
        let live = admitted
            .restore(SavedEncounter {
                actors: self.actors(&self.ready),
                waited: self.ready.waited,
            })
            .unwrap();
        let saved = live.save();
        for cut in &self.reject {
            let candidate = Candidate {
                trigger: cut.trigger.as_deref().or(base.trigger),
                replacement_timing: cut
                    .replacement_timing
                    .as_deref()
                    .or(base.replacement_timing),
                ..base
            };
            match Encounter::admit(candidate, common, defs, |_| true) {
                Ok(e) => assert!(
                    e.restore(SavedEncounter {
                        actors: self.actors(cut),
                        waited: cut.waited.or(self.ready.waited)
                    })
                    .is_err()
                ),
                Err(reason) => assert_eq!(reason, Refusal::UnsupportedTrigger),
            }
            assert_eq!(live.save(), saved);
            self.after.check(None);
        }
    }
}
pub(super) fn direct(file: &VectorFile) {
    for row in &file.encounter_restore {
        check_label(&row.id, &row.entries);
        with_content(&file.warning_reference, &[], |common, defs| {
            let e = Encounter::admit(row.rules.candidate(), common, defs, |_| true).unwrap();
            let _ = play(&e, &row.before, row.before.roster(), &row.steps);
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
    door_phase: String,
    door_wait: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorCase {
    marked: String,
    outcome: RidleyOutcome,
    door_phase: String,
    door_wait: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Progress {
    id: String,
    entries: Vec<String>,
    from: String,
    before: DoorBefore,
    cases: Vec<DoorCase>,
}

fn check_escape(
    live: &mut LiveEncounter<'_, Art>,
    retained: &Encounter<'_, Art>,
    mut progress: StationProgress,
) {
    let ordinary = Some(WarningTurnMode::Playing);
    for _ in 0..512 {
        let phase = live.actors().warning().unwrap().phase;
        let report = visit(live, retained, &mut progress, ordinary).unwrap();
        assert_eq!(report.music_track, None);
        if phase != WarningPhase::EscapeReady {
            assert_eq!(report.activation, None);
            assert_eq!(progress.stage, Stage::Getaway);
            assert_eq!(progress.ridley, RidleyOutcome::Undefeated);
            continue;
        }
        let activation = report.activation.unwrap();
        assert_eq!(activation, retained.rules().activation());
        assert_eq!(progress.stage, Stage::Escape);
        assert_eq!(progress.ridley, RidleyOutcome::Defeated);
        assert_eq!(
            visit(live, retained, &mut progress, ordinary)
                .unwrap()
                .activation,
            None
        );
        check_return(retained.rules(), activation.defeat);
        return;
    }
    panic!("the admitted English program did not reach escape");
}

fn check_return(rules: WarningRules, reported: CeresDefeat) {
    let before = DoorBefore {
        stage: Stage::Calm,
        occupants: vec![ActorName::Door],
        door_kind: DoorKind::RidleyDoor,
        door_phase: "Locked".into(),
        door_wait: 1,
    };
    for (marked, outcome, phase) in [
        (reported, RidleyOutcome::Defeated, "Closed"),
        (CeresDefeat::MainBoss, RidleyOutcome::Undefeated, "Locked"),
    ] {
        let observed = door_read(rules, marked, &before);
        assert_eq!(observed, (outcome, phase.to_owned(), 2));
    }
}

fn door_read(
    rules: WarningRules,
    marked: CeresDefeat,
    before: &DoorBefore,
) -> (RidleyOutcome, String, u16) {
    let key = marked.boss();
    let progress = rules.progress(
        before.stage,
        &EnumMap::from_fn(|area| types::Set::from_fn(|boss| area == key.area && boss == key.boss)),
    );
    let program = door_fixture::reference();
    let answer = actors::answer_population(
        &actors::Population {
            entries: vec![actors::PopulationEntry {
                family: actors::ActorFamily::RidleyDoor,
                place: ROOM_ORIGIN,
            }],
            random: shared_random::RandomNumber(19),
        },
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
    assert_eq!(before.door_phase, "Locked");
    let actors = station_actors(vec![door_at(Phase::Locked, before.door_wait)]);
    let turn = actors
        .take_turns_with(
            &start(placed.station),
            DoorRules {
                rules: Rules::default(),
                program: &program,
            },
            |_, _, _| panic!(),
        )
        .unwrap();
    let door = turn.actors.doors().next().unwrap();
    (
        placed.station.ridley,
        format!("{:?}", door.presentation(&program).unwrap().phase),
        door.cursor.hold.get(),
    )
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
        for case in &row.cases {
            let marked = match case.marked.as_str() {
                "FromReport" => report,
                "ReferenceOnly" => CeresDefeat::MainBoss,
                _ => panic!(),
            };
            let observed = door_read(source.rules.choices.rules(), marked, &row.before);
            assert_eq!(
                observed,
                (case.outcome, case.door_phase.clone(), case.door_wait)
            );
        }
    }
}
