use super::*;
use actors::population::participation::*;
use collision::{
    ActorUpdates, ContactTime, DoorContact, Interactions, ProcessingMembership, ProtectionFrames,
};
use projectiles::{ShotConsumption, ShotSlot, ShotState};
use types::weapons::FiringDirection;
use types::{Hitbox, Pair};

type XY = [u16; 2];
#[derive(Deserialize, Copy, Clone)]
#[serde(deny_unknown_fields)]
struct Body {
    slot: u8,
    centre: XY,
    half_sizes: XY,
}
impl Body {
    fn shots(self) -> projectiles::State {
        use projectiles::{
            BeamSpeed, ClipId, FixedPosition, PowerClipId, ShotBody, ShotKind, WrappingTimer,
        };
        let mut state = projectiles::State::newly_created();
        let [x, y] = self.centre.map(|n| FixedPosition(u32::from(n) << 16));
        let [w, h] = self
            .half_sizes
            .map(|n| projectiles::Radius(n.try_into().unwrap()));
        let heading = FiringDirection::Right;
        let body = ShotBody {
            kind: ShotKind::Beam,
            position: Pair { x, y },
            heading,
            speed: Pair {
                x: BeamSpeed(0),
                y: BeamSpeed(0),
            },
            radius: Pair { x: w, y: h },
            damage: projectiles::Damage::new(1).unwrap(),
            trail: WrappingTimer(1),
            clip: ClipId::PowerBeam(PowerClipId::Flight(heading)),
            next_frame: projectiles::ClipFrame::new(0, 1).unwrap(),
            remaining_hold: WrappingTimer(1),
            picture: None,
            trail_appearance: None,
        };
        state.hold_shot(
            shot_slot(self.slot),
            ShotState::Flying {
                body,
                consumed: ShotConsumption::Available,
            },
            collision::ShotCount(1),
        );
        state
    }
}
fn shot_slot(index: u8) -> ShotSlot {
    ShotSlot::DESCENDING
        .into_iter()
        .rev()
        .nth(index.into())
        .unwrap()
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Stimulus {
    Shot(Body),
    Pool(Vec<Body>),
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Answer {
    Shot(u8),
    Miss(String),
}
type Visit = (u8, usize, u16, String, Answer);
type Conditions = (
    ActorUpdates,
    Interactions,
    ContactTime,
    ContactTime,
    ProcessingMembership,
);
#[derive(Deserialize)]
#[serde(untagged)]
enum Counts {
    One(u16),
    Both(XY),
}
impl Counts {
    fn at(&self, i: usize) -> u16 {
        match self {
            Self::One(value) => *value,
            Self::Both(pair) => pair[i],
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    family: Option<DoorKind>,
    centre: XY,
    facing: Side,
    phase: Phase,
    wait: u16,
    protection: Option<u16>,
    half_sizes: Option<XY>,
}
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Before {
    Pair([Seed; 2]),
    Opening { phase: String, step: u8, wait: u16 },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    protection: XY,
    wait: XY,
    policy: DoorParticipationPolicy,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AfterDoor {
    phase: Phase,
    wait: u16,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Case {
    camera: Option<XY>,
    samus: Option<XY>,
    before: Option<Before>,
    stimuli: Vec<Vec<Body>>,
    receipt_conditions: Option<Conditions>,
    expected_boxes: Vec<Body>,
    steps: Vec<Row>,
    policy: Option<String>,
    centres: Option<[XY; 2]>,
    facing: Option<[Side; 2]>,
    before_wait: Option<Counts>,
    beam: Option<Body>,
    following_stimulus: Option<Vec<Body>>,
    reference: Option<Row>,
    adjusted: Option<Row>,
    following: Option<Row>,
    trials: Vec<Row>,
    slot: Option<usize>,
    door: Option<Seed>,
    stimulus: Option<Stimulus>,
    family: Option<DoorKind>,
    phase: Option<Phase>,
    wait: Option<u16>,
    occupant_trials: Vec<Identity>,
    protection: Option<Counts>,
    after: Option<AfterDoor>,
    visits: Option<Vec<Visit>>,
    resulting_shape: Option<String>,
    half_sizes: Option<[XY; 2]>,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Row {
    cut: Option<u16>,
    visits: Vec<Visit>,
    advanced: Option<Vec<u8>>,
    wait: Option<Counts>,
    pool: Option<String>,
    centre: Option<XY>,
    participation: Option<String>,
    camera: Option<XY>,
    half_width: Option<u16>,
    policy: Option<DoorParticipationPolicy>,
    bypass: Bypass,
    occupant: Occupancy,
    later_camera: Option<XY>,
    centres: Option<[XY; 2]>,
    half_sizes: Option<[XY; 2]>,
    expected_boxes: Vec<Body>,
    shot_at_second_visit: Option<String>,
    protection_after: Option<u16>,
    work: Option<String>,
    actor_updates: Option<ActorUpdates>,
    shape: Option<String>,
    samus_time: Option<ContactTime>,
    enemy_time: Option<ContactTime>,
    interactions: Option<Interactions>,
    protection: Option<u16>,
    wait_after: Option<u16>,
    slot: Option<usize>,
    population: Option<String>,
    family: Option<String>,
    result: Option<String>,
    phase: Option<Phase>,
    saved_door: Option<String>,
    movement: Option<String>,
    extension: Option<String>,
    visibility: Option<Visibility>,
    op: Option<String>,
    snapshot: Option<String>,
    state: Option<Saved>,
    staged_visits: Option<Vec<Visit>>,
    requested_policy: Option<String>,
}
fn policy(s: Option<&str>) -> Option<DoorParticipationPolicy> {
    match s {
        Some("ViewportOnly") => Some(DoorParticipationPolicy::ViewportOnly),
        Some("ProcessOffScreen") => Some(DoorParticipationPolicy::ProcessOffScreen),
        None | Some("Omitted") => None,
        _ => panic!(),
    }
}
fn camera([x, y]: XY) -> types::Position {
    Pair {
        x: types::px(Wrapping(x)),
        y: types::px(Wrapping(y)),
    }
}
fn permissions(t: &Row) -> Permissions {
    Permissions {
        actor_updates: t.actor_updates.unwrap_or(ActorUpdates::Enabled),
        interactions: t.interactions.unwrap_or(Interactions::Enabled),
        samus_time: t.samus_time.unwrap_or(ContactTime::Running),
        enemies_time: t.enemy_time.unwrap_or(ContactTime::Running),
    }
}
fn pool(bodies: &[Body]) -> projectiles::State {
    match bodies {
        [] => projectiles::State::newly_created(),
        [shot] => shot.shots(),
        _ => panic!(),
    }
}
impl Case {
    fn seed(&self, t: &Row, i: usize) -> Seed {
        let target = i == self.slot.unwrap_or(1);
        let mut seed = Seed {
            family: self.family,
            centre: t
                .centres
                .or(self.centres)
                .unwrap_or([[300, 100], [200, 100]])[i],
            facing: self.facing.unwrap_or([Side::Right, Side::Left])[i],
            phase: self.phase.unwrap_or(Phase::Closed),
            wait: self.wait.unwrap_or(2),
            protection: None,
            half_sizes: t.half_sizes.or(self.half_sizes).map(|r| r[i]),
        };
        if let Some(counts) = &self.before_wait {
            seed.wait = counts.at(i);
        }
        if let Some(counts) = &self.protection {
            seed.protection = Some(counts.at(i));
        }
        if !target {
            return seed;
        }
        seed.protection = t.protection.or(seed.protection);
        seed.phase = match t.shape.as_deref() {
            Some("Passable") => Phase::Open,
            Some("WithoutFigure") => Phase::Placed,
            None => t.phase.unwrap_or(seed.phase),
            _ => panic!(),
        };
        seed.family = match t.family.as_deref() {
            Some("ShaftDoor") => Some(DoorKind::ShaftDoor),
            Some("RidleyDoor") => Some(DoorKind::RidleyDoor),
            Some("GetawayWall") => Some(DoorKind::GetawayWall),
            None => seed.family,
            _ => panic!(),
        };
        if let Some(Before::Opening { phase, step, wait }) = &self.before {
            assert_eq!(phase, "Opening");
            seed.phase = Phase::Opening(quarter(Some(*step)));
            seed.wait = *wait;
        }
        seed
    }
    fn initial<'a>(
        &self,
        t: &Row,
        rules: DoorRules<'a>,
        choice: Option<DoorParticipationPolicy>,
    ) -> Result<ContactPopulation<'a>, Refusal> {
        if t.population.as_deref() == Some("OverlayOnly") {
            assert_eq!(t.family.as_deref(), Some("Overlay"));
            return ContactPopulation::new(
                station_actors(vec![named_actor(ActorName::Overlay)]),
                choice,
                rules,
                |_, _| panic!(),
            );
        }
        let defaults = [self.seed(t, 0), self.seed(t, 1)];
        let seeds = match (&self.before, &self.door) {
            (Some(Before::Pair(pair)), _) => pair.as_slice(),
            (_, Some(single)) => std::slice::from_ref(single),
            _ => &defaults,
        };
        let target = t.slot.or(self.slot).unwrap_or(1);
        let mut roster = Vec::new();
        for (i, s) in seeds.iter().enumerate() {
            roster.push(s.actor(
                rules.program,
                t.saved_door.as_deref().filter(|_| i == target),
            ));
        }
        ContactPopulation::new(station_actors(roster), choice, rules, |at, radius| {
            let s = &seeds[at.index()];
            let response = match (at.index() == target, t.extension.as_deref()) {
                (true, Some("MultipleBoxes")) => Response::MultipleBoxes,
                (true, Some("UnknownResponse")) => Response::UnknownResponse,
                _ => Response::SingleBox,
            };
            (
                DoorState {
                    radius: s.half_sizes.map(point).unwrap_or(radius),
                    protection: ProtectionFrames(s.protection.unwrap_or_default()),
                },
                response,
            )
        })
    }
    fn shots(&self, trial: &Row, index: usize) -> projectiles::State {
        if trial.pool.as_deref() == Some("Empty") {
            return pool(&[]);
        }
        if let Some(shots) = self.stimuli.get(index) {
            return pool(shots);
        }
        if index > 0
            && let Some(shots) = &self.following_stimulus
        {
            return pool(shots);
        }
        match &self.stimulus {
            Some(Stimulus::Shot(b)) => b.shots(),
            Some(Stimulus::Pool(bodies)) => pool(bodies),
            None => self
                .beam
                .unwrap_or(Body {
                    slot: 0,
                    centre: [200, 100],
                    half_sizes: [2, 2],
                })
                .shots(),
        }
    }
    fn compare(&self, t: &Row, actual: &[DoorContactReceipt], rows: &[Visit]) {
        assert_eq!(actual.len(), rows.len());
        let boxes = if t.expected_boxes.is_empty() {
            &self.expected_boxes
        } else {
            &t.expected_boxes
        };
        let (updates, interactions, samus, enemies, membership) =
            self.receipt_conditions.unwrap_or((
                ActorUpdates::Enabled,
                Interactions::Enabled,
                ContactTime::Running,
                ContactTime::Running,
                ProcessingMembership::Present,
            ));
        for (v, (at, n, p, shape, hit)) in actual.iter().zip(rows) {
            let expected = expected_shape(shape, *at, boxes);
            assert_eq!(v.shape, expected);
            assert_eq!((v.slot.ordinal(), v.occurrence()), (*at, *n));
            assert_eq!(
                v.conditions,
                collision::ContactConditions {
                    actor_updates: t.actor_updates.unwrap_or(updates),
                    interactions: t.interactions.unwrap_or(interactions),
                    samus_time: t.samus_time.unwrap_or(samus),
                    enemies_time: t.enemy_time.unwrap_or(enemies),
                    processing_membership: membership,
                    protection_remaining: ProtectionFrames(*p)
                }
            );
            assert_eq!(
                v.consumed,
                match hit {
                    Answer::Shot(index) => Some(shot_slot(*index)),
                    Answer::Miss(m) => {
                        assert_eq!(m, "Miss");
                        None
                    }
                }
            );
        }
    }
    fn start(&self) -> FrameStart {
        FrameStart {
            samus: point(self.samus.unwrap_or_default()),
            presence: SamusPresence::InTheRoom,
            progress: StationProgress {
                stage: Stage::Calm,
                ridley: RidleyOutcome::Undefeated,
            },
            shake_frames_left: 0,
            random: 0,
        }
    }
    fn step(
        &self,
        state: &mut ContactPopulation<'_>,
        t: &Row,
        context: (DoorRules<'_>, projectiles::State),
    ) {
        let (rules, shots) = context;
        let view = t.camera.or(self.camera).unwrap_or_default();
        let selection = state
            .prepare(Some(camera(view)), t.bypass)
            .unwrap()
            .unwrap();
        if let Some(name) = &t.pool {
            assert_eq!(name, "Empty");
            assert!(shots.count.is_empty());
        }
        let mut receive = RecordingPool {
            shots,
            seen: Vec::new(),
        };
        let result = selection
            .visit(
                (&self.start(), permissions(t)),
                &mut receive,
                |at, actor, _, _| Ok(vector_turn(at, actor, &OwnTurnRow::default(), || 0)),
            )
            .unwrap();
        assert_eq!(receive.seen.len(), result.visits.len());
        for visit in &result.visits {
            check_blocking(visit, &result.frame.blocking);
        }
        if let Some(name) = &t.shot_at_second_visit {
            assert_eq!(name, &consumption(&receive.seen[1]));
        }
        if let Some(advanced) = &t.advanced {
            assert_eq!(
                &result
                    .frame
                    .turns
                    .iter()
                    .map(|turn| turn.at.ordinal())
                    .collect::<Vec<_>>(),
                advanced
            );
        }
        if let Some(expected) = &t.staged_visits {
            self.compare(t, &result.visits, expected);
            self.compare(t, &[], &t.visits);
            return;
        }
        self.compare(
            t,
            &result.visits,
            self.visits.as_deref().unwrap_or(&t.visits),
        );
        if let Some(expected) = &t.result {
            assert_eq!(
                expected,
                if result.visits.is_empty() {
                    "Excluded"
                } else {
                    "Offered"
                }
            );
        }
        if let Some(expected) = &t.movement {
            assert_eq!(expected, "Blocks");
            assert!(
                result
                    .frame
                    .blocking
                    .iter()
                    .any(|b| b.centre == point([200, 100]))
            );
        }
        *state = result.population;
        if let Some(after) = &self.after {
            let door = state.actors().doors().nth(self.slot.unwrap()).unwrap();
            assert_eq!(door.cursor.hold.get(), after.wait);
            assert_eq!(door.presentation(rules.program).unwrap().phase, after.phase);
            assert_eq!(self.resulting_shape.as_deref(), Some("Passable"));
            assert_eq!(
                door.shot_contact(&rules.rules, rules.program),
                Some(DoorContact::Passable)
            );
        }
    }
    fn sequence(&self, initial: &Row, rows: &[&Row], choice: Option<DoorParticipationPolicy>) {
        let rules = DoorRules {
            rules: Rules::default(),
            program: &door_fixture::reference(),
        };
        let mut state = match self.initial(initial, rules, choice) {
            Ok(population) => population,
            Err(reason) => {
                assert_eq!(initial.result.as_ref().unwrap(), &format!("{reason:?}"));
                assert!(initial.visits.is_empty());
                return;
            }
        };
        if let Some(visibility) = initial.visibility {
            assert_eq!(
                state
                    .actors()
                    .doors()
                    .nth(self.slot.unwrap())
                    .unwrap()
                    .presentation(rules.program)
                    .unwrap()
                    .visibility,
                visibility
            );
        }
        let mut snapshots = std::collections::BTreeMap::new();
        let mut carried_view = None;
        for (index, t) in rows.iter().enumerate() {
            t.check_entering(index, carried_view);
            carried_view = t.later_camera;

            let stimulus = (rules, self.shots(initial, index));
            match t.op.as_deref().or(t.work.as_deref()) {
                Some("Hold" | "Held") => t.held(&state),
                Some("Save") => t.save(&mut snapshots, &state),
                Some("Restore") => t.restore(&snapshots, &mut state),
                Some("Run" | "RefuseCandidate") | None => self.step(&mut state, t, stimulus),
                _ => panic!(),
            }
            t.check_state(&state, self.slot.unwrap_or(1));
        }
    }
    pub(super) fn check(&self, station: &[StationVector]) {
        let empty = Row::default();
        let choice = if self.slot == Some(1) && self.policy.is_none() {
            Some(DoorParticipationPolicy::ViewportOnly)
        } else {
            policy(self.policy.as_deref())
        };
        if let Some(reference) = &self.reference {
            self.sequence(&empty, &[reference], None);
            self.sequence(
                &empty,
                &[
                    self.adjusted.as_ref().unwrap(),
                    self.following.as_ref().unwrap(),
                ],
                choice,
            );
        }
        if !self.steps.is_empty() {
            self.sequence(&empty, &self.steps.iter().collect::<Vec<_>>(), choice);
        }
        if self.visits.is_some() {
            self.sequence(&empty, &[&empty], choice);
        }
        for trial in &self.trials {
            self.trial(trial, choice);
        }
        if self.reference.is_none()
            && let Some(row) = &self.following
        {
            self.sequence(&empty, &[row], choice);
        }
        for identity in &self.occupant_trials {
            identity.check(station);
        }
    }

    fn trial(&self, trial: &Row, choice: Option<DoorParticipationPolicy>) {
        if let Some(expected) = &trial.participation {
            let window = Window {
                centre: point(trial.centre.unwrap()),
                camera: point(trial.camera.unwrap_or_default()),
                width: Wrapping(trial.half_width.unwrap_or(8)),
            };
            let selected = trial
                .policy
                .unwrap_or(DoorParticipationPolicy::ViewportOnly)
                .selects(trial.occupant, trial.bypass, window);
            assert_eq!(expected, if selected { "Selected" } else { "Excluded" });
        } else {
            self.sequence(trial, &[trial], trial.policy.or(choice));
        }
    }
}
impl Row {
    fn check_state(&self, state: &ContactPopulation<'_>, target: usize) {
        let waits = state
            .actors()
            .doors()
            .map(|d| d.cursor.hold.get())
            .collect::<Vec<_>>();
        let counts = state
            .states()
            .map(|(_, s)| s.protection.0)
            .collect::<Vec<_>>();
        if let Some(s) = &self.state {
            assert_eq!(waits, s.wait);
            assert_eq!(counts, s.protection);
            assert_eq!(state.policy(), s.policy);
        }
        if let Some(p) = self.protection_after {
            assert_eq!(counts[target], p);
        }
        if let Some(w) = self.wait_after {
            assert_eq!(waits[target], w);
        }
        if let Some(w) = &self.wait {
            assert_eq!(waits, (0..waits.len()).map(|i| w.at(i)).collect::<Vec<_>>());
        }
    }
}
type Names = Vec<(u8, String)>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    seed: String,
    prepared: Names,
    visited: Names,
    after: Names,
    visits: Vec<Visit>,
}
fn name(actor: &StationActor) -> String {
    match actor {
        StationActor::Room(RoomActor::Door(d)) => format!("{:?}", d.kind()),
        StationActor::Head(h) => match h.as_ref() {
            HeadActor::Warning { .. } => "Warning".into(),
            HeadActor::Ridley(_) => "Ridley".into(),
            HeadActor::Lights | HeadActor::Overlay(_) => panic!(),
        },
        StationActor::Room(_) => panic!(),
    }
}
impl Identity {
    fn check(&self, station: &[StationVector]) {
        let seed = station.iter().find(|s| s.id == self.seed).unwrap();
        let rules = DoorRules {
            rules: Rules::default(),
            program: &door_fixture::reference(),
        };
        let pop = ContactPopulation::new(seed.actors(), None, rules, |_, radius| {
            (DoorState::placed(radius), Response::SingleBox)
        })
        .unwrap();
        let prepared = pop
            .prepare(Some(camera([0, 0])), Bypass::None)
            .unwrap()
            .unwrap();
        assert_eq!(
            self.prepared,
            prepared
                .occupants()
                .map(|o| (o.slot.ordinal(), name(o.occupant)))
                .collect::<Names>()
        );
        let start = seed.start();
        let result = prepared
            .visit(
                (&start, permissions(&Row::default())),
                &mut projectiles::State::newly_created(),
                |at, actor, random, _| Ok(seed.own_turn(&start, TurnOffer { at, actor, random })),
            )
            .unwrap();
        let visited = result
            .frame
            .turns
            .iter()
            .map(|turn| {
                let label = match &turn.action {
                    ActorAction::Door { run, .. } => format!("{:?}", run.door.kind()),
                    ActorAction::Ridley { .. } => "Ridley".into(),
                    ActorAction::Warning { .. } => "Warning".into(),
                    ActorAction::Overlay { .. } | ActorAction::Vent(_) => panic!(),
                };
                (turn.at.ordinal(), label)
            })
            .collect::<Names>();
        assert_eq!(visited, self.visited);
        assert_eq!(
            self.after,
            result
                .population
                .actors()
                .occupied()
                .map(|o| (o.slot.ordinal(), name(o.occupant)))
                .collect::<Names>()
        );
        assert_eq!(result.visits.len(), self.visits.len());
    }
}

impl Seed {
    fn actor(&self, program: &DoorProgram, saved: Option<&str>) -> StationActor {
        let kind = self.family.unwrap_or(DoorKind::Door);
        let facing = match kind {
            DoorKind::RidleyDoor => Side::Right,
            DoorKind::Door | DoorKind::ShaftDoor | DoorKind::GetawayWall => self.facing,
        };
        let mut door = door_vectors::restored(
            program,
            door_vectors::DoorRestore {
                variant: door_variant(kind, facing),
                position: point(self.centre),
                phase: self.phase,
                hold: wait(self.wait),
            },
        );
        if saved == Some("InvalidCursor") {
            door.cursor.at = types::program::At::On(types::program::StepIndex(usize::MAX));
        }
        StationActor::Room(RoomActor::Door(door))
    }
}
fn expected_shape(shape: &str, at: u8, boxes: &[Body]) -> DoorContact {
    match shape {
        "Box" => {
            let b = if boxes.is_empty() {
                Body {
                    slot: 1,
                    centre: [200, 100],
                    half_sizes: [8, 32],
                }
            } else {
                *boxes.iter().find(|b| b.slot == at).unwrap()
            };
            assert_eq!(at, b.slot);
            DoorContact::Box(Hitbox {
                centre: point(b.centre),
                radius: point(b.half_sizes),
            })
        }
        "Passable" => DoorContact::Passable,
        "WithoutFigure" => DoorContact::WithoutFigure,
        _ => panic!(),
    }
}
fn consumption(state: &ShotState) -> String {
    let ShotState::Flying { consumed, .. } = state else {
        panic!()
    };
    format!("{consumed:?}")
}
type Snapshots<'a> = std::collections::BTreeMap<String, ContactPopulation<'a>>;
impl Row {
    fn check_entering(&self, index: usize, carried_view: Option<XY>) {
        if let Some(cut) = self.cut {
            assert_eq!(usize::from(cut), 157usize.checked_add(index).unwrap());
        }
        if let Some(view) = carried_view {
            assert_eq!(self.camera, Some(view));
        }
    }
    fn held(&self, state: &ContactPopulation<'_>) {
        assert!(state.prepare(None, self.bypass).unwrap().is_none());
        assert!(self.visits.is_empty());
    }
    fn save<'a>(&self, snapshots: &mut Snapshots<'a>, state: &ContactPopulation<'a>) {
        assert!(
            snapshots
                .insert(self.snapshot.clone().unwrap(), state.clone())
                .is_none()
        );
    }
    fn restore<'a>(&self, snapshots: &Snapshots<'a>, state: &mut ContactPopulation<'a>) {
        let requested = match self.requested_policy.as_deref() {
            Some("Omitted") => None,
            other => other,
        };
        let entering = state.clone();
        let saved = &snapshots[self.snapshot.as_ref().unwrap()];
        let answer = state.restore(saved, requested);
        assert_eq!(state, if answer.is_ok() { saved } else { &entering });
        let label = match answer {
            Ok(()) => "Restored".to_owned(),
            Err(reason) => format!("{reason:?}"),
        };
        assert_eq!(self.result.as_ref().unwrap(), &label);
    }
}

struct RecordingPool {
    shots: projectiles::State,
    seen: Vec<ShotState>,
}
impl DoorReceiver for RecordingPool {
    fn contact(
        &mut self,
        conditions: collision::ContactConditions,
        shape: DoorContact,
    ) -> Option<ShotSlot> {
        self.seen.push(self.shots.slots[ShotSlot::Slot0].clone());
        self.shots.contact(conditions, shape)
    }
}
fn check_blocking(receipt: &DoorContactReceipt, blocking: &[Hitbox]) {
    if let DoorContact::Box(figure) = receipt.shape {
        assert!(blocking.contains(&figure));
    }
}
