use super::*;
use collision::{ActorUpdates, ContactTime, Interactions};
use play::{ContactFacts, PopulationVisit, PreparedPopulation};

use types::Parts;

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
    state: String,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Sample {
    shot: u8,
    state: String,
    count: u16,
    shot_x: Option<u32>,
    hold: Option<u16>,
    cooldown: u16,
    pending: AimPublication,
}
fn sample(shots: &projectiles::State, aim: Option<FiringDirection>) -> Sample {
    let zero = &shots.slots[ShotSlot::Slot0];
    let state = match zero {
        ShotState::Free { .. } => "Free".into(),
        ShotState::Impact { .. } => panic!(),
        ShotState::Flying { consumed, .. } => format!("{consumed:?}"),
    };
    Sample {
        shot: 0,
        state,
        count: shots.count.active_shots(),
        shot_x: zero.body().map(|b| b.position.x.0),
        hold: zero.body().map(|b| b.remaining_hold.counter_word()),
        cooldown: shots.cooldown.frames(),
        pending: aim
            .map(AimPublication::Heading)
            .unwrap_or(AimPublication::Absent(Absent::Absent)),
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
    expected_geometry: Option<String>,
    player_contact_clock: Option<ContactTime>,
    population_contact_clock: Option<ContactTime>,
    expected_player_clock: Option<ContactTime>,
    expected_population_clock: Option<ContactTime>,
    contact_receipts: Option<Vec<Receipt>>,
    expected_receipts: Option<Vec<Receipt>>,
    receiver: Option<String>,
    movement_reply: Option<String>,
    outcome: Option<String>,
    cause: Option<String>,
    candidate: Option<String>,
    visits: Option<Vec<String>>,
    selection_view_x: Option<u16>,
    shot_x: Option<u32>,
    staged: Option<String>,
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
pub(super) struct Case {
    id: String,
    entries: Vec<String>,
    source: VectorSource,
    pending: Option<FiringDirection>,
    actor_updates: ActorUpdates,
    interactions: Interactions,
    population: Admission,
    player: Admission,
    contact_geometry: String,
    entering_view_x: u16,
    later_view_x: u16,
    mode: WeaponMode,
    cannon_clock: String,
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
type Candidate = play::RunningWeaponCandidates<(), Vec<Receipt>, Vec<Payload>, ()>;
impl Case {
    fn offer(&self) -> Option<WeaponOffer> {
        self.mode.offer(match self.cannon_clock.as_str() {
            "Running" | "None" => CannonClock::Running,
            "Stopped" => CannonClock::Stopped,
            _ => panic!(),
        })
    }

    fn receive(
        &self,
        t: &Trial,
        entering: &RunningWeapons,
        v: &mut PopulationVisit<'_, (Position, PopulationOffer)>,
    ) -> Result<PopulationReceipt<Vec<Receipt>, Vec<Payload>>, &'static str> {
        let expected = if t.visits.is_some() {
            t
        } else {
            self.expected.as_ref().unwrap()
        };
        let geometry = match self.contact_geometry.as_str() {
            "Available" => ContactGeometry::Available,
            "Withheld" => ContactGeometry::Withheld,
            _ => panic!(),
        };
        let movement = t.movement_reply.is_some();
        assert_eq!(v.offer, v.selection.1);
        assert_eq!(v.offer.view.presence, PlayerPresence::Ordinary(geometry));
        if let Some(g) = &t.expected_geometry {
            assert_eq!(&format!("{geometry:?}"), g);
        }
        assert_eq!(
            v.facts,
            ContactFacts {
                actor_updates: t.expected_updates.unwrap_or(self.actor_updates),
                interactions: t.expected_interactions.unwrap_or(self.interactions),
                samus_time: t
                    .expected_player_clock
                    .or(self.player_contact_clock)
                    .unwrap(),
                enemies_time: t
                    .expected_population_clock
                    .or(self.population_contact_clock)
                    .unwrap()
            }
        );
        let observed = sample(v.shots, v.pending_aim);
        if let Some(x) = expected.selection_view_x {
            assert_eq!(v.selection.0.x.pixel().0, x);
        }
        if let Some(x) = expected.shot_x {
            assert_eq!(observed.shot_x.unwrap() >> 16, x);
        }
        if self.offer().is_none() {
            assert_eq!(v.shots, &entering.shots);
            assert_eq!(v.pending_aim, entering.pending_aim);
        }
        if t.receiver.as_deref() == Some("Population") {
            return Err("PopulationReceiver");
        }
        let (reports, payload, marks, before, after) = if movement {
            (
                self.staged_receipts.as_ref().unwrap(),
                self.staged_payload.clone().unwrap(),
                &self.receiver_marks,
                &self.expected_at_visit,
                &self.expected_after_mark,
            )
        } else {
            (
                t.contact_receipts
                    .as_ref()
                    .unwrap_or(&self.contact_receipts),
                vec![],
                &t.receiver_marks,
                &t.expected_at_visit,
                &t.expected_after_mark,
            )
        };
        if let Some(s) = before {
            assert_eq!(&observed, s);
        }
        for &index in marks.iter().flatten() {
            v.shots.consume(
                ShotSlot::DESCENDING
                    .into_iter()
                    .rev()
                    .nth(index.into())
                    .unwrap(),
            );
        }
        if let Some(s) = after {
            assert_eq!(&sample(v.shots, v.pending_aim), s);
        }
        Ok(PopulationReceipt {
            owner: OwnerCandidate {
                candidate: reports.clone(),
                deferred: payload,
            },
            encounter: PopulationEncounter::QUIET,
            sounds: sound::PopulationSoundOffers::default(),
        })
    }
    fn accepted(
        &self,
        t: &Trial,
        (setup, entering): (&WeaponBefore, &RunningWeapons),
        w: &RunningWeapons,
    ) {
        if let Some(s) = t
            .expected_on_accept
            .as_ref()
            .or(self.expected_on_accept.as_ref())
        {
            assert_eq!(&sample(&w.shots, w.pending_aim), s);

            let offer = match &t.next_offer {
                Some(o) => o.mode.offer(o.cannon_clock),
                None => self.offer(),
            };
            let update = WeaponVisit::new(
                w,
                offer,
                || setup.input.input(),
                |input, shots| setup.update(input, shots),
            );
            let held = RunningCut {
                population: scheduled_weapon_population(Admission::Held, unexpected_population),
                player: scheduled_player(Admission::Held, |_, _| Ok::<_, Infallible>(())),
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
            assert_eq!(
                Some(&sample(&next.shots, next.pending_aim)),
                t.expected_next_update
                    .as_ref()
                    .or(self.expected_next_update.as_ref())
            );
        } else if self.offer().is_none() {
            assert_eq!(w, entering);
        }
    }
    fn returned(
        &self,
        t: &Trial,
        result: Result<Candidate, RunningWeaponRefusal<&str, &str, &str>>,
        staged: Option<()>,
    ) -> Option<Candidate> {
        let expected = if t.visits.is_some() {
            t
        } else {
            self.expected.as_ref().unwrap()
        };
        let (outcome, cause) = match &result {
            Ok(_) => ("Accepted", "None"),
            Err(RunningWeaponRefusal::Weapons(e)) => ("WeaponRefusal", *e),
            Err(RunningWeaponRefusal::Running(RunningRefusal::Population(e))) => {
                ("PopulationRefusal", *e)
            }
            Err(RunningWeaponRefusal::Running(RunningRefusal::Player(e))) => {
                ("MovementRefusal", *e)
            }
            _ => panic!(),
        };
        assert_eq!(expected.outcome.as_deref(), Some(outcome));
        if let Some(e) = &expected.cause {
            assert_eq!(e, cause);
        }
        assert_eq!(
            expected.candidate.as_deref(),
            Some(if result.is_ok() { "Present" } else { "Absent" })
        );
        if let Some(s) = &t.staged {
            assert_eq!(
                s,
                if staged.is_some() {
                    "Present"
                } else {
                    "Absent"
                }
            );
        }
        let candidate = result.ok();
        let owner = candidate
            .as_ref()
            .and_then(|c| c.running.population.as_ref());
        assert_eq!(
            owner.map(|o| o.candidate.as_slice()).unwrap_or_default(),
            t.returned_receipts
                .as_ref()
                .or(t.expected_receipts.as_ref())
                .unwrap_or(&self.expected_receipts)
        );
        assert_eq!(
            owner.map(|o| o.deferred.as_slice()).unwrap_or_default(),
            t.returned_deferred.as_deref().unwrap_or_default()
        );
        candidate
    }
    fn attempt(
        &self,
        setup: &WeaponBefore,
        entering: &RunningWeapons,
        t: &Trial,
    ) -> Option<Candidate> {
        let expected = if t.visits.is_some() {
            t
        } else {
            self.expected.as_ref().unwrap()
        };

        let (trace, log) = channel();
        let (stage, staged) = channel();
        let (advance, later) = channel();
        let facts = ContactFacts {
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
        };
        let geometry = match self.contact_geometry.as_str() {
            "Available" => ContactGeometry::Available,
            "Withheld" => ContactGeometry::Withheld,
            _ => panic!(),
        };
        let owner = PreparedPopulation {
            prepare: |offer: PopulationOffer, view: Position, (): &mut ()| {
                trace.send("PreparePopulation").unwrap();
                assert_eq!(offer.view.start, start());
                Ok((view, offer))
            },
            visit: |mut v: PopulationVisit<'_, (Position, PopulationOffer)>, (): &mut ()| {
                trace.send("Population").unwrap();

                assert_eq!(
                    later.try_recv().ok(),
                    self.offer().map(|_| self.later_view_x)
                );
                let reply = self.receive(t, entering, &mut v)?;
                stage.send(()).unwrap();
                Ok(reply)
            },
        };
        let cut = RunningCut {
            population: scheduled(self.population, owner),
            player: scheduled(
                self.player,
                |_: &PopulationEncounter, _: &mut sound::EffectBatch| {
                    trace.send("Movement").unwrap();

                    t.movement()
                },
            ),
            start: start(),
            contact_geometry: geometry,
        };
        let visit = WeaponVisit::new(
            entering,
            self.offer(),
            || setup.input.input(),
            |input, shots| {
                trace.send("Weapons").unwrap();

                advance.send(self.later_view_x).unwrap();
                t.weapon()?;
                setup.update(input, shots).unwrap();
                Ok(())
            },
        );
        let result = cut.run_prepared(
            visit,
            (
                (),
                play::Preparation {
                    camera: Pair {
                        x: types::px(Wrapping(self.entering_view_x)),
                        y: types::px(Wrapping(0)),
                    },
                    facts,
                },
            ),
            &mut weapon_schedule_sound(&shaft_bank()),
        );
        assert_eq!(
            log.try_iter().collect::<Vec<_>>(),
            *expected.visits.as_ref().unwrap(),
            "{}",
            self.id
        );

        let candidate = self.returned(t, result, staged.try_recv().ok());
        if let Some(c) = &candidate {
            self.accepted(t, (setup, entering), &c.weapons);
        }
        candidate
    }
}

impl Trial {
    fn movement(&self) -> Result<(), &'static str> {
        if self.movement_reply.as_deref() == Some("Refused") {
            Err("MovementReceiver")
        } else {
            Ok(())
        }
    }
    fn weapon(&self) -> Result<(), &'static str> {
        if self.receiver.as_deref() == Some("Weapons") {
            Err("WeaponReceiver")
        } else {
            Ok(())
        }
    }
}
#[test]
fn prepared_order() {
    let file = vectors();
    for case in file.running_contact_order {
        check_case(&case, &file.weapon_setup.before);
    }
}
fn check_case(case: &Case, setup: &WeaponBefore) {
    assert_eq!(case.source, VectorSource::Constructed);
    assert_eq!(case.entries, ["RunningPopulation"]);
    let entering = RunningWeapons {
        shots: setup.state.state(),
        pending_aim: case.pending,
    };
    let saved = entering.clone();
    let quiet = Trial::default();
    if case.expected.is_some() && case.clock_cases.is_empty() {
        let _ = case.attempt(setup, &entering, &quiet).unwrap();
    }
    for t in case
        .carried_hit
        .iter()
        .chain(&case.permission_cases)
        .chain(&case.clock_cases)
        .chain(&case.refusal_cases)
        .chain(&case.staged_cases)
    {
        let result = case.attempt(setup, &entering, t);
        assert_eq!(entering, saved);
        if result.is_none() {
            let accepted = case
                .staged_cases
                .iter()
                .find(|r| r.movement_reply.as_deref() == Some("Accepted"))
                .unwrap();
            assert_eq!(
                case.attempt(setup, &entering, accepted),
                case.attempt(setup, &saved, accepted)
            );
        }
    }
}

fn unexpected_population(
    _: PopulationOffer,
    _: &RunningWeapons,
    _: &mut PopulationSample,
) -> Result<PopulationReceipt<CarriedPopulation, NoDeferredDraws>, Infallible> {
    panic!("held population received a visit")
}
