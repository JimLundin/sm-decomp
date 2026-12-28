use std::collections::{BTreeMap, BTreeSet};

use actors::slots::{Family, Placement, Slots, TurnOrder, Turned};
use serde::Deserialize;

const SPEC: &str = include_str!("../../../../docs/behaviours/enemy/actor-slots.md");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
enum Entry {
    PlaceInASlot,
    SlotsTakeTurns,
    ReplaceRoomOccupants,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Take {
    Lowest,
    Highest,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Visit {
    Ascending,
    Descending,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    entries: Vec<Entry>,
    capacity: u8,
    take: Take,
    visit: Visit,
    before: Option<Occupancy>,
    pass: vector_file::NonEmpty<Pass>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pass {
    room: Option<Vec<OccupantName>>,
    #[serde(default)]
    arrivals: Vec<OccupantName>,
    #[serde(default)]
    work: SlotPass,
    #[serde(default)]
    turns: BTreeMap<OccupantName, Scripted>,
    visits: Vec<OccupantName>,
    after: Occupancy,
}

#[derive(Default, PartialEq, Eq, Deserialize)]
enum SlotPass {
    #[default]
    Runs,
    Held,
}

#[derive(Default, PartialEq, Eq, Deserialize)]
enum OccupantDisposition {
    #[default]
    Stays,
    Leaves,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scripted {
    #[serde(default)]
    occupant: OccupantDisposition,
    becomes: Option<OccupantName>,
    #[serde(default)]
    arrivals: Vec<OccupantName>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
struct OccupantName(String);

impl OccupantName {
    fn new(name: String) -> Option<Self> {
        if name.is_empty() {
            None
        } else {
            Some(Self(name))
        }
    }
}

impl TryFrom<String> for OccupantName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name).ok_or("an occupant name cannot be empty")
    }
}

#[derive(Deserialize)]
#[serde(from = "Vec<String>")]
struct Occupancy(Vec<Option<OccupantName>>);

impl From<Vec<String>> for Occupancy {
    fn from(names: Vec<String>) -> Self {
        Self(names.into_iter().map(OccupantName::new).collect())
    }
}

impl Vector {
    const fn family(&self) -> Family {
        Family {
            placement: match self.take {
                Take::Lowest => Placement::LowestFree,
                Take::Highest => Placement::HighestFree,
            },
            turns: match self.visit {
                Visit::Ascending => TurnOrder::Ascending,
                Visit::Descending => TurnOrder::Descending,
            },
        }
    }

    fn run(&self) -> Result<(), String> {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        match self.capacity {
            2 => self.run_with::<2>(),
            3 => self.run_with::<3>(),
            4 => self.run_with::<4>(),
            other => Err(format!("{}: no runner for capacity {other}", self.id)),
        }
    }

    fn pool<const N: usize>(&self) -> Result<Slots<OccupantName, N>, String> {
        let Some(before) = &self.before else {
            return Ok(Slots::new(self.family()));
        };
        let places = before
            .0
            .clone()
            .try_into()
            .map_err(|_| format!("{}: before holds other than {N} slots", self.id))?;
        Ok(Slots::restored(self.family(), places))
    }

    fn run_with<const N: usize>(&self) -> Result<(), String> {
        let mut pool = self.pool::<N>()?;
        if self.before.is_none() {
            assert_eq!(
                pool.places().iter().flatten().next(),
                None,
                "{}: a new pool starts empty",
                self.id
            );
        }
        for (number, pass) in self.pass.iter().enumerate() {
            let visits = pass.run(&mut pool);
            let at = format!("{} pass {number}", self.id);
            assert_eq!(visits, pass.visits, "{at} visits");
            assert_eq!(
                pool.places().as_slice(),
                pass.after.0.as_slice(),
                "{at} after"
            );
        }
        Ok(())
    }
}

impl Pass {
    fn run<const N: usize>(&self, pool: &mut Slots<OccupantName, N>) -> Vec<OccupantName> {
        if let Some(room) = &self.room {
            pool.replace(room.iter().cloned());
        }
        pool.place(self.arrivals.iter().cloned());
        if self.work == SlotPass::Held {
            assert_eq!(self.arrivals.len(), 0, "a held pass has no arrivals");
            Vec::new()
        } else {
            self.take_turns(pool)
        }
    }

    fn take_turns<const N: usize>(&self, pool: &mut Slots<OccupantName, N>) -> Vec<OccupantName> {
        let mut visits = Vec::new();
        pool.take_turns(|_, occupant| {
            let script = self.turns.get(&occupant);
            visits.push(occupant.clone());
            scripted_turn(occupant, script)
        });
        visits
    }
}

fn scripted_turn(
    occupant: OccupantName,
    script: Option<&Scripted>,
) -> Turned<OccupantName, Vec<OccupantName>> {
    let Some(program) = script else {
        return Turned {
            stays: Some(occupant),
            arrivals: Vec::new(),
        };
    };
    assert!(program.occupant != OccupantDisposition::Leaves || program.becomes.is_none());
    let stays = if program.occupant == OccupantDisposition::Leaves {
        None
    } else {
        Some(program.becomes.clone().unwrap_or(occupant))
    };
    Turned {
        stays,
        arrivals: program.arrivals.clone(),
    }
}

#[test]
fn every_vector_runs_through_the_store() -> Result<(), Box<dyn std::error::Error>> {
    let suite: Suite = toml::from_str(&vector_file::read("actor-slots")?)?;
    let mut ids = BTreeSet::new();
    for vector in &suite.vector {
        assert!(
            ids.insert(vector.id.as_str()),
            "duplicate vector {}",
            vector.id
        );
    }
    let required = SPEC
        .split('[')
        .skip(1)
        .filter_map(|part| part.split_once(']'))
        .flat_map(|(reference, _)| reference.split(','))
        .map(str::trim)
        .filter(|id| id.starts_with("C-slot-"));
    for id in required {
        assert_ne!(ids.get(id), None, "missing required vector {id}");
    }
    for vector in &suite.vector {
        vector.run()?;
    }
    Ok(())
}

#[test]
fn vector_schema_rejects_unknown_keys() {
    assert_ne!(
        toml::from_str::<Suite>("vector = []\nunknown = 1").err(),
        None,
        "unexpected suite key accepted"
    );
}

#[test]
fn occupied_slots_are_listed_in_ascending_order() {
    let family = Family {
        placement: Placement::HighestFree,
        turns: TurnOrder::Descending,
    };
    let mut pool = Slots::<&str, 3>::new(family);
    pool.place(["top", "middle"]);
    let mut listed = pool.occupied();
    let first = listed.next();
    assert_eq!(first.map(|(slot, _)| slot.ordinal()), Some(1));
    assert_eq!(first.map(|(_, name)| *name), Some("middle"));

    let second = listed.next();
    assert_eq!(second.map(|(slot, _)| slot.ordinal()), Some(2));
    assert_eq!(second.map(|(_, name)| *name), Some("top"));

    assert_eq!(listed.count(), 0);
}
