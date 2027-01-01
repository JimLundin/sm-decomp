use super::*;
use collision::ContactFacts;
use collision::{ActorUpdates, ContactTime, Interactions};
use play::{PopulationVisit, PreparedPopulation};

use types::Parts;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ShotSample {
    Available,
    Consumed,
    Free,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ClockSetting {
    Running,
    Stopped,
    None,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Receiver {
    Population,
    Weapons,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Reply {
    Accepted,
    Refused,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Outcome {
    Accepted,
    WeaponRefusal,
    PopulationRefusal,
    MovementRefusal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Cause {
    None,
    WeaponReceiver,
    PopulationReceiver,
    MovementReceiver,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Presence {
    Present,
    Absent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Visit {
    PreparePopulation,
    Weapons,
    Population,
    Movement,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Receipt {
    occurrence: usize,
    slot: u8,
    contact: String,
    shot: Option<u8>,
}
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Payload {
    shot: u8,
    state: ShotConsumption,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Sample {
    shot: u8,
    state: ShotSample,
    count: u16,
    shot_x: Option<u32>,
    hold: Option<u16>,
    cooldown: u16,
    pending: AimPublication,
}
fn sample(shots: &projectiles::State, aim: Option<FiringDirection>) -> Sample {
    let zero = &shots.slots[ShotSlot::Slot0];
    let state = match zero {
        ShotState::Free { .. } => Some(ShotSample::Free),
        ShotState::Impact { .. } => None,
        ShotState::Flying {
            consumed: ShotConsumption::Consumed,
            ..
        } => Some(ShotSample::Consumed),
        ShotState::Flying {
            consumed: ShotConsumption::Available,
            ..
        } => Some(ShotSample::Available),
    }
    .expect("a flying or free shot");
    Sample {
        shot: 0,
        state,
        count: shots.count.active_shots(),
        shot_x: zero.body().map(|b| b.position.x.0),
        hold: zero.body().map(|b| b.remaining_hold.counter_word()),
        cooldown: shots.cooldown.frames(),
        pending: match aim {
            Some(heading) => AimPublication::Heading(heading),
            None => AimPublication::Absent(Absent::Absent),
        },
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    mode: WeaponMode,
    cannon_clock: CannonClock,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Trial {
    actor_updates: Option<ActorUpdates>,
    interactions: Option<Interactions>,
    expected_updates: Option<ActorUpdates>,
    expected_interactions: Option<Interactions>,
    expected_geometry: Option<ContactGeometry>,
    player_contact_clock: Option<ContactTime>,
    population_contact_clock: Option<ContactTime>,
    expected_player_clock: Option<ContactTime>,
    expected_population_clock: Option<ContactTime>,
    contact_receipts: Option<Vec<Receipt>>,
    expected_receipts: Option<Vec<Receipt>>,
    receiver: Option<Receiver>,
    movement_reply: Option<Reply>,
    outcome: Option<Outcome>,
    cause: Option<Cause>,
    candidate: Option<Presence>,
    visits: Option<Vec<Visit>>,
    selection_view_x: Option<u16>,
    shot_x: Option<u32>,
    staged: Option<Presence>,
    returned_receipts: Option<Vec<Receipt>>,
    returned_deferred: Option<Vec<Payload>>,
    receiver_marks: Option<Vec<u8>>,
    expected_at_visit: Option<Sample>,
    expected_after_mark: Option<Sample>,
    expected_on_accept: Option<Sample>,
    next_offer: Option<Offer>,
    expected_next_update: Option<Sample>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    id: String,
    entries: Vec<String>,
    source: VectorSource,
    pending: Option<FiringDirection>,
    actor_updates: ActorUpdates,
    interactions: Interactions,
    population: Admission,
    player: Admission,
    contact_geometry: ContactGeometry,
    entering_view_x: u16,
    later_view_x: u16,
    mode: WeaponMode,
    cannon_clock: ClockSetting,
    player_contact_clock: Option<ContactTime>,
    population_contact_clock: Option<ContactTime>,
    expected: Option<Trial>,
    contact_receipts: Vec<Receipt>,
    expected_receipts: Vec<Receipt>,
    carried_hit: Option<Trial>,
    #[serde(default)]
    permission_cases: Vec<Trial>,
    #[serde(default)]
    clock_cases: Vec<Trial>,
    #[serde(default)]
    refusal_cases: Vec<Trial>,
    #[serde(default)]
    staged_cases: Vec<Trial>,
    staged_receipts: Option<Vec<Receipt>>,
    staged_payload: Option<Vec<Payload>>,
    receiver_marks: Option<Vec<u8>>,
    expected_at_visit: Option<Sample>,
    expected_after_mark: Option<Sample>,
    expected_on_accept: Option<Sample>,
    expected_next_update: Option<Sample>,
}
#[derive(Debug, PartialEq, Eq)]
struct Candidate {
    weapons: RunningWeapons,
    population: Option<OwnerCandidate<Vec<Receipt>, Vec<Payload>>>,
    encounter: PopulationEncounter,
    player: Option<Movement>,
}
#[derive(Debug, PartialEq, Eq)]
struct Movement;
#[derive(Debug)]
struct WeaponReceiver;
#[derive(Debug)]
struct PopulationReceiver;
#[derive(Debug)]
struct MovementReceiver;
struct Selection {
    view: Position,
    offer: PopulationOffer,
}
#[derive(Clone, Copy)]
struct Stage;
struct WeaponInputView<'a> {
    setup: &'a WeaponBefore,
    entering: &'a RunningWeapons,
}

struct Attempt<'a> {
    case: &'a Case,
    trial: &'a Trial,
    entering: &'a RunningWeapons,
    trace: &'a Sender<Visit>,
    stage: Sender<Stage>,
    later: std::sync::mpsc::Receiver<u16>,
}
struct Mark<'a> {
    marks: &'a [u8],
    before: &'a Sample,
    after: &'a Sample,
    accepted: &'a Sample,
    next: &'a Sample,
    offer: Option<WeaponOffer>,
}
impl Case {
    fn offer(&self) -> Option<WeaponOffer> {
        self.mode.offer(match self.cannon_clock {
            ClockSetting::Running | ClockSetting::None => CannonClock::Running,
            ClockSetting::Stopped => CannonClock::Stopped,
        })
    }
    fn preparation(&self, t: &Trial) -> play::Preparation {
        play::Preparation {
            camera: Pair {
                x: types::px(Wrapping(self.entering_view_x)),
                y: types::px(Wrapping(0)),
            },
            facts: ContactFacts {
                actor_updates: t.actor_updates.unwrap_or(self.actor_updates),
                interactions: t.interactions.unwrap_or(self.interactions),
                samus_time: t
                    .player_contact_clock
                    .or(self.player_contact_clock)
                    .unwrap(),
                enemies_time: t
                    .population_contact_clock
                    .or(self.population_contact_clock)
                    .unwrap(),
            },
        }
    }
    fn attempt(
        &self,
        setup: &WeaponBefore,
        entering: &RunningWeapons,
        t: &Trial,
    ) -> Option<Candidate> {
        let (trace, log) = channel();
        let (stage, staged) = channel();
        let (advance, later) = channel();
        let inputs = Attempt {
            case: self,
            trial: t,
            entering,
            trace: &trace,
            stage,
            later,
        };
        let result = inputs.execute(setup, &advance);
        let expected = self.expected.as_ref().unwrap_or(t);
        assert_eq!(
            log.try_iter().collect::<Vec<_>>(),
            *expected.visits.as_ref().unwrap(),
            "{}",
            self.id
        );
        let candidate = expected.returned(result, staged.try_recv().ok());
        self.check_streams(t, candidate.as_ref());
        if let Some(c) = &candidate {
            self.accepted(t, WeaponInputView { setup, entering }, &c.weapons);
        }
        candidate
    }
    fn check_streams(&self, t: &Trial, candidate: Option<&Candidate>) {
        let owner = candidate.and_then(|c| c.population.as_ref());
        let receipts = if t.movement_reply.is_some() {
            t.returned_receipts.as_ref().unwrap()
        } else {
            t.expected_receipts
                .as_ref()
                .unwrap_or(&self.expected_receipts)
        };
        assert_eq!(
            owner.map(|o| o.candidate.as_slice()).unwrap_or_default(),
            receipts
        );
        assert_eq!(
            owner.map(|o| o.deferred.as_slice()).unwrap_or_default(),
            t.returned_deferred.as_deref().unwrap_or_default()
        );
    }
    fn movement_mark(&self) -> Mark<'_> {
        Mark {
            marks: self.receiver_marks.as_ref().unwrap(),
            before: self.expected_at_visit.as_ref().unwrap(),
            after: self.expected_after_mark.as_ref().unwrap(),
            accepted: self.expected_on_accept.as_ref().unwrap(),
            next: self.expected_next_update.as_ref().unwrap(),
            offer: self.offer(),
        }
    }
    fn accepted(
        &self,
        t: &Trial,
        WeaponInputView { setup, entering }: WeaponInputView<'_>,
        w: &RunningWeapons,
    ) {
        let expected_mark = match t.movement_reply {
            Some(_) => Some(self.movement_mark()),
            None => t.carried_mark(),
        };
        match expected_mark {
            Some(mark) => mark.check(setup, w),
            None if self.offer().is_none() => assert_eq!(w, entering),
            None => {}
        }
    }
}
impl Mark<'_> {
    fn apply(&self, v: &mut PopulationVisit<'_, Selection>) {
        assert_eq!(self.marks, [0]);
        assert_eq!(&sample(v.shots, v.pending_aim), self.before);
        for &index in self.marks {
            v.shots.consume(
                ShotSlot::DESCENDING
                    .into_iter()
                    .rev()
                    .nth(index.into())
                    .unwrap(),
            );
        }
        assert_eq!(&sample(v.shots, v.pending_aim), self.after);
    }
    fn check(&self, setup: &WeaponBefore, w: &RunningWeapons) {
        assert_eq!(&sample(&w.shots, w.pending_aim), self.accepted);
        let update = WeaponVisit::new(
            w,
            self.offer,
            || setup.input.input(),
            |input, shots| setup.update_unprepared(input, shots),
        );
        let held = RunningCut {
            population: scheduled(Admission::Held, unexpected_population),
            player: scheduled_player(Admission::Held, |_, _| Ok::<_, Infallible>(Movement)),
            start: start(),
            contact_geometry: ContactGeometry::Available,
        };
        let next = held
            .run_with_weapons::<_, _, _, _, _, _, _, RunningWeaponRefusal<_, _, _>, _, _>(
                update,
                PopulationSample::Held,
                &mut weapon_schedule_sound(&shaft_bank()),
            )
            .unwrap()
            .weapons;
        assert_eq!(&sample(&next.shots, next.pending_aim), self.next);
    }
}
fn prepare(
    offer: PopulationOffer,
    view: Position,
    a: &mut Attempt<'_>,
) -> Result<Selection, PopulationReceiver> {
    a.trace
        .send(Visit::PreparePopulation)
        .map_err(|_| PopulationReceiver)?;
    assert_eq!(offer.view.start, start());
    Ok(Selection { view, offer })
}
fn receive(
    mut v: PopulationVisit<'_, Selection>,
    a: &mut Attempt<'_>,
) -> Result<PopulationReceipt<Vec<Receipt>, Vec<Payload>>, PopulationReceiver> {
    a.trace.send(Visit::Population).unwrap();
    assert_eq!(
        a.later.try_recv().ok(),
        a.case.offer().map(|_| a.case.later_view_x)
    );
    a.observe(&v);
    let t = a.trial;
    let case = a.case;
    if t.receiver == Some(Receiver::Population) {
        Err(PopulationReceiver)
    } else {
        let expected_mark = match t.movement_reply {
            Some(_) => Some(case.movement_mark()),
            None => t.carried_mark(),
        };
        if let Some(mark) = expected_mark {
            mark.apply(&mut v);
        }
        let owner = case.owner(t);
        a.stage.send(Stage).unwrap();
        Ok(PopulationReceipt {
            owner,
            encounter: PopulationEncounter::QUIET,
            sounds: sound::PopulationSoundOffers::default(),
        })
    }
}
impl Case {
    fn owner(&self, t: &Trial) -> OwnerCandidate<Vec<Receipt>, Vec<Payload>> {
        if t.movement_reply.is_some() {
            OwnerCandidate {
                candidate: self.staged_receipts.clone().unwrap(),
                deferred: self.staged_payload.clone().unwrap(),
            }
        } else {
            OwnerCandidate {
                candidate: t
                    .contact_receipts
                    .as_ref()
                    .unwrap_or(&self.contact_receipts)
                    .clone(),
                deferred: Vec::new(),
            }
        }
    }
}
impl<'a> Attempt<'a> {
    fn receiver(&self, setup: &'a WeaponBefore, advance: &'a Sender<u16>) -> PreparedWeapon<'a> {
        PreparedWeapon {
            setup,
            advance,
            trace: self.trace,
            trial: self.trial,
            case: self.case,
        }
    }
    fn execute(
        self,
        setup: &'a WeaponBefore,
        advance: &'a Sender<u16>,
    ) -> Result<Candidate, RunningWeaponRefusal<WeaponReceiver, PopulationReceiver, MovementReceiver>>
    {
        let case = self.case;
        let trace = self.trace;
        let t = self.trial;
        let receiver = self.receiver(setup, advance);
        let cut = RunningCut {
            population: scheduled(
                case.population,
                PreparedPopulation {
                    prepare,
                    visit: receive,
                },
            ),
            player: scheduled_player(case.player, |_, _| t.visit_movement(trace)),
            start: start(),
            contact_geometry: case.contact_geometry,
        };
        let visit = WeaponVisit::new(
            self.entering,
            case.offer(),
            || setup.input.input(),
            move |input, shots| receiver.update(input, shots),
        );
        cut.run_prepared(
            visit,
            play::PreparationInput {
                inputs: self,
                preparation: case.preparation(t),
            },
            &mut weapon_schedule_sound(&shaft_bank()),
        )
    }

    fn observe(&self, v: &PopulationVisit<'_, Selection>) {
        let t = self.trial;
        let case = self.case;
        let expected = case.expected.as_ref().unwrap_or(t);
        assert_eq!(v.offer, v.selection.offer);
        assert_eq!(
            v.offer.view.presence,
            PlayerPresence::Ordinary(case.contact_geometry)
        );
        if let Some(g) = &t.expected_geometry {
            assert_eq!(&case.contact_geometry, g);
        }
        assert_eq!(
            v.facts,
            ContactFacts {
                actor_updates: t.expected_updates.unwrap_or(case.actor_updates),
                interactions: t.expected_interactions.unwrap_or(case.interactions),
                samus_time: t
                    .expected_player_clock
                    .or(case.player_contact_clock)
                    .unwrap(),
                enemies_time: t
                    .expected_population_clock
                    .or(case.population_contact_clock)
                    .unwrap()
            }
        );
        self.observe_shots(v, expected);
    }
    fn observe_shots(&self, v: &PopulationVisit<'_, Selection>, expected: &Trial) {
        let case = self.case;
        if self.trial.movement_reply.is_none() {
            assert_eq!(
                v.selection.view.x.pixel().0,
                expected.selection_view_x.unwrap()
            );
            assert_eq!(
                sample(v.shots, v.pending_aim).shot_x.unwrap() >> 16,
                expected.shot_x.unwrap()
            );
        }
        if case.offer().is_none() {
            assert_eq!(v.shots, &self.entering.shots);
            assert_eq!(v.pending_aim, self.entering.pending_aim);
        }
    }
}
impl Trial {
    fn visit_movement(&self, trace: &Sender<Visit>) -> Result<Movement, MovementReceiver> {
        trace.send(Visit::Movement).unwrap();
        self.movement()
    }
    fn carried_mark(&self) -> Option<Mark<'_>> {
        let marks = self.receiver_marks.as_ref()?;
        let next = self.next_offer.as_ref().unwrap();
        Some(Mark {
            marks,
            before: self.expected_at_visit.as_ref().unwrap(),
            after: self.expected_after_mark.as_ref().unwrap(),
            accepted: self.expected_on_accept.as_ref().unwrap(),
            next: self.expected_next_update.as_ref().unwrap(),
            offer: next.mode.offer(next.cannon_clock),
        })
    }

    fn movement(&self) -> Result<Movement, MovementReceiver> {
        if self.movement_reply == Some(Reply::Refused) {
            Err(MovementReceiver)
        } else {
            Ok(Movement)
        }
    }
    fn weapon(&self) -> Result<(), WeaponReceiver> {
        if self.receiver == Some(Receiver::Weapons) {
            Err(WeaponReceiver)
        } else {
            Ok(())
        }
    }
    fn returned(
        &self,
        result: Result<
            Candidate,
            RunningWeaponRefusal<WeaponReceiver, PopulationReceiver, MovementReceiver>,
        >,
        stage: Option<Stage>,
    ) -> Option<Candidate> {
        if self.movement_reply.is_some() {
            assert_eq!(
                self.staged,
                Some(if stage.is_some() {
                    Presence::Present
                } else {
                    Presence::Absent
                })
            );
        }
        assert_eq!(
            self.candidate,
            Some(if result.is_ok() {
                Presence::Present
            } else {
                Presence::Absent
            })
        );
        match result {
            Ok(c) => {
                self.outcome(Outcome::Accepted, Cause::None);
                Some(c)
            }
            Err(reason) => {
                self.refused(&reason);
                None
            }
        }
    }
    fn refused(
        &self,
        reason: &RunningWeaponRefusal<WeaponReceiver, PopulationReceiver, MovementReceiver>,
    ) {
        match reason {
            RunningWeaponRefusal::Weapons(WeaponReceiver) => {
                self.outcome(Outcome::WeaponRefusal, Cause::WeaponReceiver);
            }
            RunningWeaponRefusal::Running(RunningRefusal::Population(PopulationReceiver)) => {
                self.outcome(Outcome::PopulationRefusal, Cause::PopulationReceiver);
            }
            RunningWeaponRefusal::Running(RunningRefusal::Player(MovementReceiver)) => {
                self.outcome(Outcome::MovementRefusal, Cause::MovementReceiver);
            }
            RunningWeaponRefusal::Running(RunningRefusal::Sound(error)) => {
                assert_eq!(Some(error), None, "unexpected sound refusal");
            }
        }
    }
    fn outcome(&self, outcome: Outcome, cause: Cause) {
        assert_eq!(self.outcome, Some(outcome));
        if self.receiver.is_some() || self.movement_reply.is_some() {
            assert_eq!(self.cause, Some(cause));
        }
    }
}
impl From<play::RunningWeaponCandidates<Attempt<'_>, Vec<Receipt>, Vec<Payload>, Movement>>
    for Candidate
{
    fn from(
        c: play::RunningWeaponCandidates<Attempt<'_>, Vec<Receipt>, Vec<Payload>, Movement>,
    ) -> Self {
        Self {
            weapons: c.weapons,
            population: c.running.population,
            encounter: c.running.encounter,
            player: c.running.player,
        }
    }
}
#[test]
fn prepared_order() {
    let file = vectors();
    assert_eq!(file.running_contact_order.len(), 5);
    let routes = file
        .running_contact_order
        .iter()
        .map(|case| case.check(&file.weapon_setup.before))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(routes.len(), 5);
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Route {
    Selection,
    Pad,
    Permissions,
    Clocks,
    Refusals,
}
impl Case {
    fn check(&self, setup: &WeaponBefore) -> Route {
        assert_eq!(self.source, VectorSource::Constructed);
        assert_eq!(self.entries, ["RunningPopulation"]);
        let entering = RunningWeapons {
            shots: setup.state.state(),
            pending_aim: self.pending,
        };
        let saved = entering.clone();
        let route = self.route();
        if self.expected.is_some() && self.clock_cases.is_empty() {
            let _ = self.attempt(setup, &entering, &Trial::default()).unwrap();
            assert_eq!(entering, saved);
        }
        for t in self
            .carried_hit
            .iter()
            .chain(&self.permission_cases)
            .chain(&self.clock_cases)
            .chain(&self.refusal_cases)
            .chain(&self.staged_cases)
        {
            self.check_trial(
                WeaponInputView {
                    setup,
                    entering: &entering,
                },
                &saved,
                t,
            );
        }
        route
    }
    fn check_trial(
        &self,
        WeaponInputView { setup, entering }: WeaponInputView<'_>,
        saved: &RunningWeapons,
        t: &Trial,
    ) {
        let result = self.attempt(setup, entering, t);
        assert_eq!(entering, saved);
        if result.is_none() {
            self.retry(setup, entering, saved);
        }
    }
    fn retry(&self, setup: &WeaponBefore, entering: &RunningWeapons, saved: &RunningWeapons) {
        let accepted = self
            .staged_cases
            .iter()
            .find(|r| r.movement_reply == Some(Reply::Accepted))
            .unwrap();
        let retry = self.attempt(setup, entering, accepted).unwrap();
        assert_eq!(retry, self.attempt(setup, saved, accepted).unwrap());
        assert_eq!(entering, saved);
    }
    fn route(&self) -> Route {
        match self.mode {
            WeaponMode::None => self.pad(),
            WeaponMode::WithCannon if self.pending.is_some() => self.refusals(),
            WeaponMode::WithCannon => {
                let _ = self.expected.as_ref().unwrap();
                Route::Selection
            }
            WeaponMode::ShotsOnly => match self.cannon_clock {
                ClockSetting::Stopped => self.clocks(),
                ClockSetting::Running | ClockSetting::None => self.permissions(),
            },
        }
    }
    fn pad(&self) -> Route {
        let hit = self.carried_hit.as_ref().unwrap();
        assert_eq!(hit.receiver_marks.as_deref(), Some([0].as_slice()));
        assert_eq!(hit.expected_receipts.as_ref().unwrap().len(), 1);
        assert_eq!(hit.contact_receipts.as_ref().unwrap().len(), 1);
        Route::Pad
    }
    fn refusals(&self) -> Route {
        assert_eq!(
            self.refusal_cases
                .iter()
                .map(|t| t.receiver.unwrap())
                .collect::<Vec<_>>(),
            [Receiver::Weapons, Receiver::Population]
        );
        assert_eq!(
            self.staged_cases
                .iter()
                .map(|t| t.movement_reply.unwrap())
                .collect::<Vec<_>>(),
            [Reply::Refused, Reply::Accepted]
        );
        for t in &self.staged_cases {
            let _ = t.returned_receipts.as_ref().unwrap();
            let _ = t.returned_deferred.as_ref().unwrap();
        }
        assert_eq!(self.staged_payload.as_ref().unwrap().len(), 1);
        assert_eq!(self.staged_receipts.as_ref().unwrap().len(), 2);
        Route::Refusals
    }
    fn clocks(&self) -> Route {
        use ContactTime::{Running, Stopped};
        assert_eq!(
            self.clock_cases
                .iter()
                .map(|t| t.player_contact_clock.unwrap())
                .collect::<Vec<_>>(),
            [Stopped, Running]
        );
        assert_eq!(
            self.clock_cases
                .iter()
                .map(|t| t.population_contact_clock.unwrap())
                .collect::<Vec<_>>(),
            [Running, Stopped]
        );
        for t in &self.clock_cases {
            let _ = t.expected_player_clock.unwrap();
            let _ = t.expected_population_clock.unwrap();
        }
        Route::Clocks
    }
    fn permissions(&self) -> Route {
        assert_eq!(
            self.permission_cases
                .iter()
                .map(|t| t.actor_updates.unwrap())
                .collect::<Vec<_>>(),
            [
                ActorUpdates::Enabled,
                ActorUpdates::Enabled,
                ActorUpdates::Disabled
            ]
        );
        assert_eq!(
            self.permission_cases
                .iter()
                .map(|t| t.interactions.unwrap())
                .collect::<Vec<_>>(),
            [
                Interactions::Enabled,
                Interactions::Disabled,
                Interactions::Enabled
            ]
        );
        for t in &self.permission_cases {
            let _ = t.expected_updates.unwrap();
            let _ = t.expected_interactions.unwrap();
            let _ = t.expected_geometry.as_ref().unwrap();
        }
        let disabled = self.permission_cases.last().unwrap();
        assert_eq!(disabled.contact_receipts.as_ref().unwrap().len(), 0);
        assert_eq!(disabled.expected_receipts.as_ref().unwrap().len(), 0);
        Route::Permissions
    }
}
fn unexpected_population(
    _: PopulationOffer,
    _: &RunningWeapons,
    _: &mut PopulationSample,
) -> Result<PopulationReceipt<CarriedPopulation, NoDeferredDraws>, PopulationReceiver> {
    Err(PopulationReceiver)
}
struct PreparedWeapon<'a> {
    setup: &'a WeaponBefore,
    trace: &'a Sender<Visit>,
    advance: &'a Sender<u16>,
    case: &'a Case,
    trial: &'a Trial,
}
impl PreparedWeapon<'_> {
    fn update(
        &self,
        input: UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<Vec<projectiles::Event>, WeaponReceiver> {
        self.trace.send(Visit::Weapons).unwrap();
        self.advance.send(self.case.later_view_x).unwrap();
        self.trial.weapon()?;
        Ok(self.setup.update(input, shots).unwrap())
    }
}
