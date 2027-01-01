use super::*;
use actors::population::participation::{
    Bypass, Configuration, ContactPopulation, ContactTurn, DoorContactReceipt,
    DoorParticipationPolicy, DoorParticipationRefusal, DoorReceiver, DoorState, Occupancy, Refusal,
    Response, VisitContext, Window,
};
use collision::{
    ActorUpdates, ContactFacts, ContactTime, DoorContact, Interactions, ProcessingMembership,
    ProtectionFrames,
};
use projectiles::{ShotConsumption, ShotSlot, ShotState};
use types::weapons::FiringDirection;
use types::{Hitbox, Pair};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Shape {
    Box,
    Passable,
    WithoutFigure,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DisplayState {
    Passable,
    WithoutFigure,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Family {
    Overlay,
    RidleyDoor,
    GetawayWall,
    ShaftDoor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Extension {
    MultipleBoxes,
    UnknownResponse,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Outcome {
    Offered,
    Excluded,
    InvalidDoor,
    UnsupportedContact,
    Restored,
    DoorParticipationMismatch,
    UnsupportedDoorParticipation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Operation {
    Hold,
    Held,
    Save,
    Restore,
    Run,
    RefuseCandidate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Selection {
    Selected,
    Excluded,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum HeadName {
    Warning,
    Ridley,
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Label {
    Head(HeadName),
    Door(DoorKind),
}
type XY = [u16; 2];
#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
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
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Answer {
    Shot(u8),
    Miss(String),
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Visit {
    slot: u8,
    occurrence: usize,
    protection: u16,
    shape: Shape,
    answer: Answer,
}
#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Conditions {
    updates: ActorUpdates,
    interactions: Interactions,
    samus: ContactTime,
    enemies: ContactTime,
    membership: ProcessingMembership,
}
struct Stimuli<'a> {
    rules: DoorRules<'a>,
    shots: projectiles::State,
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Counts {
    One(u16),
    Both(XY),
}
impl Counts {
    fn at(&self, i: usize) -> u16 {
        match self {
            Self::One(value) => *value,
            Self::Both(pair) => *pair.get(i).unwrap(),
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
#[derive(Debug, PartialEq, Eq, Deserialize)]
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
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    camera: Option<XY>,
    samus: Option<XY>,
    before: Option<Before>,
    #[serde(default)]
    stimuli: Vec<Vec<Body>>,
    receipt_conditions: Option<Conditions>,
    #[serde(default)]
    expected_boxes: Vec<Body>,
    #[serde(default)]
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
    #[serde(default)]
    trials: Vec<Row>,
    slot: Option<usize>,
    door: Option<Seed>,
    stimulus: Option<Stimulus>,
    family: Option<DoorKind>,
    phase: Option<Phase>,
    wait: Option<u16>,
    #[serde(default)]
    occupant_trials: Vec<Identity>,
    protection: Option<Counts>,
    after: Option<AfterDoor>,
    visits: Option<Vec<Visit>>,
    resulting_shape: Option<DisplayState>,
    half_sizes: Option<[XY; 2]>,
}
#[derive(Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    cut: Option<u16>,
    visits: Option<Vec<Visit>>,
    advanced: Option<Vec<u8>>,
    wait: Option<Counts>,
    pool: Option<String>,
    centre: Option<XY>,
    participation: Option<Selection>,
    camera: Option<XY>,
    half_width: Option<u16>,
    policy: Option<DoorParticipationPolicy>,
    #[serde(default)]
    bypass: Bypass,
    #[serde(default)]
    occupant: Occupancy,
    later_camera: Option<XY>,
    centres: Option<[XY; 2]>,
    half_sizes: Option<[XY; 2]>,
    #[serde(default)]
    expected_boxes: Vec<Body>,
    second_visit_shot: Option<ShotConsumption>,
    protection_after: Option<u16>,
    work: Option<Operation>,
    actor_updates: Option<ActorUpdates>,
    shape: Option<DisplayState>,
    samus_time: Option<ContactTime>,
    enemy_time: Option<ContactTime>,
    interactions: Option<Interactions>,
    protection: Option<u16>,
    wait_after: Option<u16>,
    slot: Option<usize>,
    population: Option<String>,
    family: Option<Family>,
    result: Option<Outcome>,
    phase: Option<Phase>,
    saved_door: Option<String>,
    movement: Option<String>,
    extension: Option<Extension>,
    visibility: Option<Visibility>,
    op: Option<Operation>,
    snapshot: Option<String>,
    state: Option<Saved>,
    staged_visits: Option<Vec<Visit>>,
    requested_policy: Option<String>,
}
fn policy(s: Option<&str>) -> Option<DoorParticipationPolicy> {
    match s {
        None | Some("Omitted") => None,
        Some(choice) => Some(DoorParticipationPolicy::admit(Some(choice)).unwrap()),
    }
}
fn camera([x, y]: XY) -> types::Position {
    Pair {
        x: types::px(Wrapping(x)),
        y: types::px(Wrapping(y)),
    }
}
fn permissions(t: &Row) -> ContactFacts {
    ContactFacts {
        actor_updates: t.actor_updates.unwrap_or(ActorUpdates::Enabled),
        interactions: t.interactions.unwrap_or(Interactions::Enabled),
        samus_time: t.samus_time.unwrap_or(ContactTime::Running),
        enemies_time: t.enemy_time.unwrap_or(ContactTime::Running),
    }
}
fn pool(bodies: &[Body]) -> projectiles::State {
    match bodies.first() {
        None => projectiles::State::newly_created(),
        Some(shot) => {
            assert_eq!(bodies.len(), 1);
            shot.shots()
        }
    }
}
impl Case {
    fn seed(&self, t: &Row, i: usize) -> Seed {
        let target = i == self.slot.unwrap_or(1);
        let base = Seed {
            family: self.family,
            centre: match t.centres.or(self.centres) {
                Some(pair) => *pair.get(i).unwrap(),
                None => *[[300, 100], [200, 100]].get(i).unwrap(),
            },
            facing: match self.facing {
                Some(pair) => *pair.get(i).unwrap(),
                None => *[Side::Right, Side::Left].get(i).unwrap(),
            },
            phase: self.phase.unwrap_or(Phase::Closed),
            wait: match &self.before_wait {
                Some(counts) => counts.at(i),
                None => self.wait.unwrap_or(2),
            },
            protection: self.protection.as_ref().map(|p| p.at(i)),
            half_sizes: t.half_sizes.or(self.half_sizes).map(|r| *r.get(i).unwrap()),
        };
        if target { self.target(t, &base) } else { base }
    }
    fn target(&self, t: &Row, base: &Seed) -> Seed {
        let phase = match t.shape {
            Some(DisplayState::Passable) => Phase::Open,
            Some(DisplayState::WithoutFigure) => Phase::Placed,
            None => t.phase.unwrap_or(base.phase),
        };
        let family = match t.family {
            Some(Family::ShaftDoor) => Some(DoorKind::ShaftDoor),
            Some(Family::RidleyDoor) => Some(DoorKind::RidleyDoor),
            Some(Family::GetawayWall) => Some(DoorKind::GetawayWall),
            None => base.family,
            Some(Family::Overlay) => {
                assert_eq!(t.population.as_deref(), Some("OverlayOnly"));
                None
            }
        };
        let seed = Seed {
            phase,
            family,
            protection: t.protection.or(base.protection),
            ..*base
        };
        match &self.before {
            Some(Before::Opening {
                phase: label,
                step,
                wait,
            }) => {
                assert_eq!(label, "Opening");
                Seed {
                    phase: Phase::Opening(quarter(Some(*step))),
                    wait: *wait,
                    ..seed
                }
            }
            _ => seed,
        }
    }
    fn initial<'a>(
        &self,
        t: &Row,
        rules: DoorRules<'a>,
        choice: Option<DoorParticipationPolicy>,
    ) -> Result<ContactPopulation<'a>, Refusal> {
        if t.population.as_deref() == Some("OverlayOnly") {
            assert_eq!(t.family, Some(Family::Overlay));
            ContactPopulation::new(
                station_actors(Vec::from([named_actor(ActorName::Overlay)])),
                choice,
                rules,
                |_, radius| Configuration {
                    state: DoorState::placed(radius),
                    response: Response::UnsupportedFamily,
                },
            )
        } else {
            self.doors(t, rules, choice)
        }
    }
    fn doors<'a>(
        &self,
        t: &Row,
        rules: DoorRules<'a>,
        choice: Option<DoorParticipationPolicy>,
    ) -> Result<ContactPopulation<'a>, Refusal> {
        let defaults = [self.seed(t, 0), self.seed(t, 1)];
        let seeds = match (&self.before, &self.door) {
            (Some(Before::Pair(pair)), _) => pair.as_slice(),
            (_, Some(single)) => std::slice::from_ref(single),
            _ => &defaults,
        };
        let target = t.slot.or(self.slot).unwrap_or(1);
        let roster = seeds
            .iter()
            .enumerate()
            .map(|(i, s)| {
                s.actor(
                    rules.program,
                    t.saved_door.as_deref().filter(|_| i == target),
                )
            })
            .collect();
        ContactPopulation::new(station_actors(roster), choice, rules, |at, radius| {
            let s = seeds.get(at.index()).unwrap();
            let response = match t.extension.filter(|_| at.index() == target) {
                Some(Extension::MultipleBoxes) => Response::MultipleBoxes,
                Some(Extension::UnknownResponse) => Response::UnknownResponse,
                None => Response::SingleBox,
            };
            Configuration {
                state: DoorState {
                    radius: s.half_sizes.map(point).unwrap_or(radius),
                    protection: ProtectionFrames(s.protection.unwrap_or_default()),
                },
                response,
            }
        })
    }
    fn shots(&self, trial: &Row, index: usize) -> projectiles::State {
        let bodies = self
            .stimuli
            .get(index)
            .or_else(|| self.following_stimulus.as_ref().filter(|_| index > 0));
        match bodies {
            Some(shots) => pool(shots),
            None if trial.pool.as_deref() == Some("Empty") => pool(&[]),
            None => self.default_pool(),
        }
    }
    fn default_pool(&self) -> projectiles::State {
        match &self.stimulus {
            Some(Stimulus::Shot(b)) => b.shots(),
            Some(Stimulus::Pool(bodies)) => pool(bodies),
            None => match self.beam {
                Some(body) => body.shots(),
                None => Body {
                    slot: 0,
                    centre: [200, 100],
                    half_sizes: [2, 2],
                }
                .shots(),
            },
        }
    }
    fn compare(&self, t: &Row, actual: &[DoorContactReceipt], rows: &[Visit]) {
        assert_eq!(actual.len(), rows.len());
        let boxes = if t.expected_boxes.is_empty() {
            &self.expected_boxes
        } else {
            &t.expected_boxes
        };
        for (index, v) in actual.iter().enumerate() {
            let row = rows.get(index).unwrap();
            assert_eq!(v.shape, expected_shape(row.shape, row.slot, boxes));
            assert_eq!(v.slot.ordinal(), row.slot);
            assert_eq!(v.occurrence(), row.occurrence);
            assert_eq!(v.conditions, self.conditions(t, row.protection));
            assert_eq!(
                v.consumed,
                match &row.answer {
                    Answer::Shot(shot) => Some(shot_slot(*shot)),
                    Answer::Miss(m) => {
                        assert_eq!(m, "Miss");
                        None
                    }
                }
            );
        }
    }
    fn conditions(&self, t: &Row, protection: u16) -> collision::ContactConditions {
        let base = match self.receipt_conditions {
            Some(c) => c,
            None => Conditions {
                updates: ActorUpdates::Enabled,
                interactions: Interactions::Enabled,
                samus: ContactTime::Running,
                enemies: ContactTime::Running,
                membership: ProcessingMembership::Present,
            },
        };
        collision::ContactConditions {
            actor_updates: t.actor_updates.unwrap_or(base.updates),
            interactions: t.interactions.unwrap_or(base.interactions),
            samus_time: t.samus_time.unwrap_or(base.samus),
            enemies_time: t.enemy_time.unwrap_or(base.enemies),
            processing_membership: base.membership,
            protection_remaining: ProtectionFrames(protection),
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
    fn check_result(&self, t: &Row, result: &ContactTurn<'_>) {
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
        if t.op == Some(Operation::RefuseCandidate) {
            let expected = t.staged_visits.as_ref().unwrap();
            self.compare(t, &result.visits, expected);
            self.compare(t, &[], t.visits.as_ref().unwrap());
        } else {
            assert_eq!(t.staged_visits, None);
            self.compare(
                t,
                &result.visits,
                self.visits.as_ref().or(t.visits.as_ref()).unwrap(),
            );
            Self::check_offer(t, result);
        }
    }
    fn check_offer(t: &Row, result: &ContactTurn<'_>) {
        if let Some(expected) = t.result {
            assert_eq!(
                expected,
                if result.visits.is_empty() {
                    Outcome::Excluded
                } else {
                    Outcome::Offered
                }
            );
        }
        if let Some(expected) = &t.movement {
            assert_eq!(expected, "Blocks");
            let centre = point([200, 100]);
            assert_eq!(
                result
                    .frame
                    .blocking
                    .iter()
                    .map(|b| b.centre)
                    .find(|c| *c == centre),
                Some(centre)
            );
        }
    }
    fn after_step(&self, state: &ContactPopulation<'_>, rules: DoorRules<'_>) {
        if let Some(after) = &self.after {
            let door = state.actors().doors().nth(self.slot.unwrap()).unwrap();
            assert_eq!(door.cursor.hold.get(), after.wait);
            assert_eq!(door.presentation(rules.program).unwrap().phase, after.phase);
            assert_eq!(self.resulting_shape, Some(DisplayState::Passable));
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
        match self.initial(initial, rules, choice) {
            Ok(state) => self.run(rows, state, rules),
            Err(reason) => {
                assert_eq!(
                    initial.result,
                    match reason {
                        Refusal::InvalidDoor => Some(Outcome::InvalidDoor),
                        Refusal::UnsupportedContact => Some(Outcome::UnsupportedContact),
                        Refusal::Actor(_) => None,
                    }
                );
                let _ = initial.result.unwrap();
                assert_eq!(initial.visits.as_ref().unwrap().len(), 0);
            }
        }
    }
    fn run(&self, rows: &[&Row], state: ContactPopulation<'_>, rules: DoorRules<'_>) {
        let initial = rows.first().unwrap();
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
        let mut trial = RunningTrial {
            state,
            snapshots: std::collections::BTreeMap::new(),
        };
        let mut carried_view = None;
        for (index, t) in rows.iter().enumerate() {
            t.check_entering(index, carried_view);
            carried_view = t.later_camera;

            let input = Stimuli {
                rules,
                shots: self.shots(initial, index),
            };
            match t.op.or(t.work).unwrap_or(Operation::Run) {
                Operation::Hold | Operation::Held => t.held(&trial.state),
                Operation::Save => trial.save(t),
                Operation::Restore => trial.restore(t),
                Operation::Run | Operation::RefuseCandidate => trial.step(self, t, input),
            }
            t.check_state(&trial.state, self.slot.unwrap_or(1));
        }
    }
    pub(crate) fn check(&self, station: &[StationVector]) {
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
        if let Some(row) = self.following.as_ref().filter(|_| self.reference.is_none()) {
            self.sequence(&empty, &[row], choice);
        }
        for identity in &self.occupant_trials {
            identity.check(station);
        }
    }

    fn trial(&self, trial: &Row, choice: Option<DoorParticipationPolicy>) {
        match trial.participation {
            Some(expected) => {
                let window = Window {
                    centre: point(trial.centre.unwrap()),
                    camera: point(trial.camera.unwrap_or_default()),
                    width: Wrapping(trial.half_width.unwrap_or(8)),
                };
                let selected = trial
                    .policy
                    .unwrap_or(DoorParticipationPolicy::ViewportOnly)
                    .is_selected(trial.occupant, trial.bypass, window);
                assert_eq!(
                    expected,
                    if selected {
                        Selection::Selected
                    } else {
                        Selection::Excluded
                    }
                );
            }
            None => self.sequence(trial, &[trial], trial.policy.or(choice)),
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
            .map(|record| record.state.protection.0)
            .collect::<Vec<_>>();
        if let Some(s) = &self.state {
            assert_eq!(waits, s.wait);
            assert_eq!(counts, s.protection);
            assert_eq!(state.policy(), s.policy);
        }
        if let Some(p) = self.protection_after {
            assert_eq!(*counts.get(target).unwrap(), p);
        }
        if let Some(w) = self.wait_after {
            assert_eq!(*waits.get(target).unwrap(), w);
        }
        if let Some(w) = &self.wait {
            assert_eq!(waits, (0..waits.len()).map(|i| w.at(i)).collect::<Vec<_>>());
        }
    }
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedActor {
    slot: u8,
    label: Label,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    seed: String,
    prepared: Vec<NamedActor>,
    visited: Vec<NamedActor>,
    after: Vec<NamedActor>,
    visits: Vec<Visit>,
}
fn name(actor: &StationActor) -> Label {
    match actor {
        StationActor::Room(RoomActor::Door(door)) => Some(Label::Door(door.kind())),
        StationActor::Head(head) => match head.as_ref() {
            HeadActor::Warning { .. } => Some(Label::Head(HeadName::Warning)),
            HeadActor::Ridley(_) => Some(Label::Head(HeadName::Ridley)),
            HeadActor::Lights | HeadActor::Overlay(_) => None,
        },
        StationActor::Room(_) => None,
    }
    .expect("a selected door, warning or Ridley")
}
impl Identity {
    fn check(&self, station: &[StationVector]) {
        let seed = station.iter().find(|s| s.id == self.seed).unwrap();
        let rules = DoorRules {
            rules: Rules::default(),
            program: &door_fixture::reference(),
        };
        let pop = ContactPopulation::new(seed.actors(), None, rules, |_, radius| Configuration {
            state: DoorState::placed(radius),
            response: Response::SingleBox,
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
                .map(|o| NamedActor {
                    slot: o.slot.ordinal(),
                    label: name(o.occupant)
                })
                .collect::<Vec<NamedActor>>()
        );
        let start = seed.start();
        let result = prepared
            .visit(
                VisitContext {
                    start: &start,
                    permissions: permissions(&Row::default()),
                },
                &mut projectiles::State::newly_created(),
                |at, actor, random, _| Ok(seed.own_turn(&start, TurnOffer { at, actor, random })),
            )
            .unwrap();
        self.check_turn(&result);
    }
    fn check_turn(&self, result: &ContactTurn<'_>) {
        let visited = result
            .frame
            .turns
            .iter()
            .map(|turn| NamedActor {
                slot: turn.at.ordinal(),
                label: action_name(&turn.action),
            })
            .collect::<Vec<NamedActor>>();
        assert_eq!(visited, self.visited);
        assert_eq!(
            self.after,
            result
                .population
                .actors()
                .occupied()
                .map(|o| NamedActor {
                    slot: o.slot.ordinal(),
                    label: name(o.occupant)
                })
                .collect::<Vec<NamedActor>>()
        );
        assert_eq!(self.visits.len(), 0);
        assert_eq!(result.visits.len(), 0);
    }
}

impl Seed {
    fn actor(&self, program: &DoorProgram, saved: Option<&str>) -> StationActor {
        let kind = self.family.unwrap_or(DoorKind::Door);
        let facing = match kind {
            DoorKind::RidleyDoor => Side::Right,
            DoorKind::Door | DoorKind::ShaftDoor | DoorKind::GetawayWall => self.facing,
        };
        let door = door_vectors::restored(
            program,
            door_vectors::DoorRestore {
                variant: door_variant(kind, facing),
                position: point(self.centre),
                phase: self.phase,
                hold: wait(self.wait),
            },
        );
        if saved == Some("InvalidCursor") {
            let cursor = types::program::Cursor {
                at: types::program::At::On(types::program::StepIndex(usize::MAX)),
                ..door.cursor
            };
            StationActor::Room(RoomActor::Door(actors::door::CeresDoor { cursor, ..door }))
        } else {
            StationActor::Room(RoomActor::Door(door))
        }
    }
}
fn expected_shape(shape: Shape, at: u8, boxes: &[Body]) -> DoorContact {
    match shape {
        Shape::Box => {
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
        Shape::Passable => DoorContact::Passable,
        Shape::WithoutFigure => DoorContact::WithoutFigure,
    }
}
fn consumption(state: &ShotState) -> Option<ShotConsumption> {
    match state {
        ShotState::Flying { consumed, .. } => Some(*consumed),
        ShotState::Free { .. } | ShotState::Impact { .. } => None,
    }
}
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
        assert_eq!(
            state
                .prepare(None, self.bypass)
                .unwrap()
                .map(|p| p.occupants().count()),
            None
        );
        assert_eq!(self.visits.as_ref().unwrap().len(), 0);
    }
}
struct RunningTrial<'a> {
    state: ContactPopulation<'a>,
    snapshots: std::collections::BTreeMap<String, ContactPopulation<'a>>,
}
impl RunningTrial<'_> {
    fn step(&mut self, case: &Case, t: &Row, Stimuli { rules, shots }: Stimuli<'_>) {
        let view = t.camera.or(case.camera).unwrap_or_default();
        let selection = self
            .state
            .prepare(Some(camera(view)), t.bypass)
            .unwrap()
            .unwrap();
        if let Some(name) = &t.pool {
            assert_eq!(name, "Empty");
            assert_eq!(shots.count.active_shots(), 0);
        }
        let mut receive = RecordingPool {
            shots,
            shots_at_receiver_entry: Vec::new(),
        };
        let result = selection
            .visit(
                VisitContext {
                    start: &case.start(),
                    permissions: permissions(t),
                },
                &mut receive,
                |at, actor, _, _| Ok(vector_turn(at, actor, &OwnTurnRow::default(), || 0)),
            )
            .unwrap();
        receive.check(t, &result);
        case.check_result(t, &result);
        if t.op != Some(Operation::RefuseCandidate) {
            self.state = result.population;
            case.after_step(&self.state, rules);
        }
    }
    fn save(&mut self, row: &Row) {
        assert_eq!(
            self.snapshots
                .insert(row.snapshot.clone().unwrap(), self.state.clone()),
            None
        );
    }
    fn restore(&mut self, row: &Row) {
        let requested = match row.requested_policy.as_deref() {
            Some("Omitted") => None,
            other => other,
        };
        let entering = self.state.clone();
        let saved = self.snapshots.get(row.snapshot.as_ref().unwrap()).unwrap();
        let answer = self.state.restore(saved, requested);
        assert_eq!(&self.state, if answer.is_ok() { saved } else { &entering });
        let outcome = match answer {
            Ok(()) => Outcome::Restored,
            Err(DoorParticipationRefusal::DoorParticipationMismatch) => {
                Outcome::DoorParticipationMismatch
            }
            Err(DoorParticipationRefusal::UnsupportedDoorParticipation) => {
                Outcome::UnsupportedDoorParticipation
            }
        };
        assert_eq!(row.result, Some(outcome));
    }
}

struct RecordingPool {
    shots: projectiles::State,
    shots_at_receiver_entry: Vec<ShotState>,
}
impl RecordingPool {
    fn check(&self, t: &Row, result: &ContactTurn<'_>) {
        assert_eq!(self.shots_at_receiver_entry.len(), result.visits.len());
        for visit in &result.visits {
            check_blocking(visit, &result.frame.blocking);
        }
        if let Some(expected_consumption) = &t.second_visit_shot {
            assert_eq!(
                Some(*expected_consumption),
                consumption(self.shots_at_receiver_entry.get(1).unwrap())
            );
        }
    }
}
impl DoorReceiver for RecordingPool {
    fn contact(
        &mut self,
        conditions: collision::ContactConditions,
        shape: DoorContact,
    ) -> Option<ShotSlot> {
        self.shots_at_receiver_entry
            .push(self.shots.slots[ShotSlot::Slot0].clone());
        self.shots.contact(conditions, shape)
    }
}
fn check_blocking(receipt: &DoorContactReceipt, blocking: &[Hitbox]) {
    if let DoorContact::Box(figure) = receipt.shape {
        assert_eq!(blocking.iter().find(|b| **b == figure), Some(&figure));
    }
}

fn action_name(action: &ActorAction) -> Label {
    match action {
        ActorAction::Door { run, .. } => Some(Label::Door(run.door.kind())),
        ActorAction::Ridley { .. } => Some(Label::Head(HeadName::Ridley)),
        ActorAction::Warning { .. } => Some(Label::Head(HeadName::Warning)),
        ActorAction::Overlay { .. } | ActorAction::Vent(_) => None,
    }
    .expect("a selected door, warning or Ridley")
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Evidence {
    Ordered,
    Viewport,
    Window,
    Entering,
    Identity,
    Next,
    Held,
    Spent,
    Opening,
    Validation,
    Restore,
}
pub(crate) fn coverage(vectors: &[Vector]) {
    let cases = vectors
        .iter()
        .filter_map(|v| v.door_visits.as_ref().map(|case| case.evidence(&v.entries)))
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 11);
    assert_eq!(
        cases
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        11
    );
}
impl Case {
    fn evidence(&self, entries: &[String]) -> Evidence {
        let kind = match &self.before {
            Some(Before::Pair(_)) => Evidence::Ordered,
            Some(Before::Opening { .. }) => Evidence::Opening,
            None if self.door.is_some() => Evidence::Entering,
            None if self.half_sizes.is_some() => Evidence::Restore,
            None if self.centres.is_some() => Evidence::Viewport,
            None if self.family.is_some() => Evidence::Identity,
            None if self.slot.is_none() => Evidence::Window,
            None if self.before_wait.is_some() => Evidence::Spent,
            None if self.protection.is_none() => Evidence::Validation,
            None if self.following.is_some() => Evidence::Held,
            None => Evidence::Next,
        };
        match kind {
            Evidence::Ordered | Evidence::Identity | Evidence::Restore => {
                assert_eq!(entries, ["DoorParticipation", "DoorContactVisit"]);
            }
            Evidence::Viewport | Evidence::Window | Evidence::Entering => {
                assert_eq!(entries, ["DoorParticipation"]);
            }
            Evidence::Next
            | Evidence::Held
            | Evidence::Spent
            | Evidence::Opening
            | Evidence::Validation => assert_eq!(entries, ["DoorContactVisit"]),
        }
        for (index, trial) in self.trials.iter().enumerate() {
            trial.distinct(&self.trials, index, &kind);
        }
        self.require(&kind);
        kind
    }
    fn require(&self, kind: &Evidence) {
        match kind {
            Evidence::Ordered => self.ordered(),
            Evidence::Restore => self.restore_steps(),
            Evidence::Viewport => self.viewport(),
            Evidence::Identity => self.identities(),
            Evidence::Entering => self.entering(),
            Evidence::Opening => {
                assert_eq!(self.visits.as_ref().unwrap().len(), 1);
                let _ = self.after.as_ref().unwrap();
            }
            Evidence::Next => Self::protected(&self.steps, 2),
            Evidence::Held => {
                Self::protected(&self.trials, 4);
                let _ = self.following.as_ref().unwrap().protection_after.unwrap();
            }
            Evidence::Spent => self.spent(),
            Evidence::Window => self.windows(),
            Evidence::Validation => self.validation(),
        }
    }
    fn ordered(&self) {
        assert_eq!(self.steps.len(), 5);
        assert_eq!(self.stimuli.len(), 5);
        assert_eq!(self.expected_boxes.len(), 2);
        for row in &self.steps {
            let _ = row.cut.unwrap();
            row.advancement();
            assert_eq!(row.visits.as_ref().unwrap().len(), 2);
        }
    }
    fn restore_steps(&self) {
        assert_eq!(self.expected_boxes.len(), 2);
        assert_eq!(
            self.steps.iter().map(|r| r.op.unwrap()).collect::<Vec<_>>(),
            [
                Operation::Hold,
                Operation::Save,
                Operation::RefuseCandidate,
                Operation::Run,
                Operation::Save,
                Operation::Restore,
                Operation::Restore,
                Operation::Restore,
                Operation::Restore,
                Operation::Run
            ]
        );
        for row in &self.steps {
            let _ = row.state.as_ref().unwrap();
            row.restore_evidence();
        }
    }
    fn viewport(&self) {
        assert_eq!(self.expected_boxes.len(), 2);
        let _ = self.following_stimulus.as_ref().unwrap();
        for row in [&self.reference, &self.adjusted, &self.following] {
            row.as_ref().unwrap().advancement();
        }
    }
    fn identities(&self) {
        assert_eq!(self.occupant_trials.len(), 3);
        assert_eq!(
            self.occupant_trials
                .iter()
                .map(|r| &r.seed)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3
        );
        assert_eq!(self.trials.len(), 3);
        for row in &self.trials {
            assert_eq!(row.expected_boxes.len(), row.visits.as_ref().unwrap().len());
        }
        let last = self.trials.last().unwrap();
        assert_eq!(last.second_visit_shot, Some(ShotConsumption::Consumed));
        let contacts = last.visits.as_ref().unwrap();
        assert_eq!(contacts.len(), 2);
        for contact in contacts {
            assert_eq!(contact.answer, Answer::Shot(0));
        }
    }
    fn entering(&self) {
        assert_eq!(self.expected_boxes.len(), 1);
        assert_eq!(self.steps.len(), 2);
        for row in &self.steps {
            let _ = row.camera.unwrap();
            let _ = row.later_camera.unwrap();
            row.advancement();
        }
    }
    fn protected(rows: &[Row], count: usize) {
        assert_eq!(rows.len(), count);
        for row in rows {
            let _ = row.protection_after.unwrap();
        }
    }
    fn spent(&self) {
        Self::protected(&self.trials, 10);
        for row in &self.trials {
            let _ = row.wait_after.unwrap();
            let _ = row.protection.unwrap();
        }
    }
    fn windows(&self) {
        assert_eq!(self.trials.len(), 19);
        for row in &self.trials {
            let _ = row.participation.as_ref().unwrap();
        }
    }
    fn validation(&self) {
        assert_eq!(self.trials.len(), 10);
        for row in &self.trials {
            let _ = row.result.as_ref().unwrap();
        }
    }
}
impl Row {
    fn distinct(&self, rows: &[Self], index: usize, kind: &Evidence) {
        assert_eq!(rows.iter().take(index).find(|row| *row == self), None);
        if *kind != Evidence::Window {
            assert_eq!(self.participation, None);
        }
    }
    fn advancement(&self) {
        let _ = self.advanced.as_ref().unwrap();
        let _ = self.wait.as_ref().unwrap();
    }
    fn restore_evidence(&self) {
        match self.op {
            Some(Operation::RefuseCandidate) => {
                assert_eq!(self.staged_visits.as_ref().unwrap().len(), 2);
            }
            Some(Operation::Restore) => {
                let _ = self.requested_policy.as_ref().unwrap();
            }
            _ => {}
        }
    }
}
