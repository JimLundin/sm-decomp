#![cfg(test)]

use core::num;
use std::collections::{BTreeMap, BTreeSet};

use effects::quake::{
    ActorShake, Effects, Offset, Opportunity, Outcome, QuakeDuration, QuakeKind, QuakePhase,
    QuakeSize, Shake, ShakeOrder, State, Time, drawn_offset, start_or_stop, step,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
    admission: Vec<Admission>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    remaining: u16,
    phase: u16,
    kind: Option<QuakeKind>,
}

impl Record {
    fn state(self) -> Result<State, String> {
        let shake = match (num::NonZeroU16::new(self.remaining), self.kind) {
            (Some(remaining), Some(kind)) => Ok(Some(Shake { kind, remaining })),
            (None, None) => Ok(None),
            (Some(_), None) | (None, Some(_)) => Err(format!(
                "a kind is present exactly while frames are left: {self:?}"
            )),
        }?;
        Ok(State {
            phase: QuakePhase(self.phase),
            shake,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "order", deny_unknown_fields)]
enum OrderRecord {
    Start { kind: QuakeKind, frames: u16 },
    Stop(vector_file::EmptyTable),
}

impl OrderRecord {
    const fn shake_order(self) -> ShakeOrder {
        match self {
            Self::Start { kind, frames } => ShakeOrder::Start {
                kind,
                frames: QuakeDuration(frames),
            },
            Self::Stop(_) => ShakeOrder::Stop,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum OpportunityRecord {
    Absent,
    Unestablished,
}

impl OpportunityRecord {
    const fn opportunity(record: Option<Self>) -> Opportunity {
        match record {
            None => Opportunity::Ordinary,
            Some(Self::Absent) => Opportunity::Absent,
            Some(Self::Unestablished) => Opportunity::Unestablished,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum TimeRecord {
    Held,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectsRecord {
    front: Offset,
    back: Offset,
    actor_shake: ActorShake,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    continues: Option<String>,
    before: Record,
    #[serde(default)]
    orders: Vec<OrderRecord>,
    opportunity: Option<OpportunityRecord>,
    time: Option<TimeRecord>,
    drawn: Option<Offset>,
    effects: Option<EffectsRecord>,
    after: Record,
}

impl Vector {
    const fn time(&self) -> Time {
        match self.time {
            None => Time::Running,
            Some(TimeRecord::Held) => Time::Held,
        }
    }

    const fn expected_outcome(&self) -> Outcome {
        let Some(effects) = self.effects else {
            return Outcome::NoOpportunity;
        };
        Outcome::Updated(Effects {
            front: effects.front,
            back: effects.back,
            actor_shake: effects.actor_shake,
        })
    }

    fn run(&self, state: &mut State) {
        let id = &self.id;
        let before = self.before.state().expect("the before record is a state");
        assert_eq!(state, &before, "{id}: before");
        for &order in &self.orders {
            start_or_stop(state, order.shake_order());
        }
        if let Some(drawn) = self.drawn {
            assert_eq!(drawn_offset(*state, self.time()), drawn, "{id}: drawn");
        }
        let outcome = step(
            state,
            OpportunityRecord::opportunity(self.opportunity),
            self.time(),
        );
        assert_eq!(outcome, self.expected_outcome(), "{id}: effects");
        let after = self.after.state().expect("the after record is a state");
        assert_eq!(state, &after, "{id}: after");
    }
}

#[derive(Deserialize)]
enum AdmissionOutcome {
    Unsupported,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Admission {
    id: String,
    opportunity: OpportunityRecord,
    before: Record,
    outcome: AdmissionOutcome,
    after: Record,
}

fn restore(state: State) -> State {
    let text = toml::to_string(&state).expect("a quake state saves");
    toml::from_str(&text).expect("a saved quake state reads")
}

fn check_admission(admission: &Admission) {
    let id = &admission.id;
    let mut state = restore(
        admission
            .before
            .state()
            .expect("the before record is a state"),
    );
    let expected = match admission.outcome {
        AdmissionOutcome::Unsupported => Outcome::Unsupported,
    };
    let opportunity = OpportunityRecord::opportunity(Some(admission.opportunity));
    assert_eq!(
        step(&mut state, opportunity, Time::Running),
        expected,
        "{id}: admission"
    );
    let after = admission
        .after
        .state()
        .expect("the after record is a state");
    assert_eq!(state, after, "{id}: after");
}

fn starting_state(vector: &Vector, completed: &BTreeMap<String, State>) -> State {
    let Some(previous) = &vector.continues else {
        return restore(vector.before.state().expect("the before record is a state"));
    };
    let found = completed.get(previous).copied();
    assert_ne!(found, None, "{}", unknown_previous(vector, previous));
    let prior = found.unwrap();
    let mut uninterrupted = prior;
    vector.run(&mut uninterrupted);
    restore(prior)
}

fn unknown_previous(vector: &Vector, previous: &str) -> String {
    format!(
        "{}: unknown or not yet completed vector {previous}",
        vector.id
    )
}

fn completed_vector(
    mut completed: BTreeMap<String, State>,
    vector: &Vector,
) -> BTreeMap<String, State> {
    let mut state = starting_state(vector, &completed);
    vector.run(&mut state);
    assert_eq!(
        completed.insert(vector.id.clone(), state),
        None,
        "duplicate id {}",
        vector.id
    );
    assert_ne!(vector.entries.len(), 0, "{}: missing entries", vector.id);
    completed
}

const ENTRIES: [&str; 5] = [
    "QuietQuakePhase",
    "ShakeStarts",
    "ShakeCountsDown",
    "ShakenLayers",
    "ShakenActors",
];

#[test]
fn world_quake_vectors() {
    let text = vector_file::read("world-quake").expect("the quake vectors read");
    let vectors: Vectors = toml::from_str(&text).expect("the quake vectors parse");
    let _ = vectors
        .vector
        .iter()
        .fold(BTreeMap::new(), completed_vector);
    for admission in &vectors.admission {
        check_admission(admission);
    }
    for entry in ENTRIES {
        let sources: BTreeSet<Source> = vectors
            .vector
            .iter()
            .filter(|vector| vector.entries.iter().any(|named| named == entry))
            .map(|vector| vector.source)
            .collect();
        let both = BTreeSet::from([Source::Recorded, Source::Constructed]);
        assert_eq!(sources, both, "{entry}: evidence");
    }
}

#[test]
fn sizes_are_one_to_three_pixels() {
    assert_eq!(QuakeSize::new(0), None);
    assert_eq!(QuakeSize::new(1).map(QuakeSize::pixels), Some(1));
    assert_eq!(QuakeSize::new(3).map(QuakeSize::pixels), Some(3));
    assert_eq!(QuakeSize::new(4), None);
}
