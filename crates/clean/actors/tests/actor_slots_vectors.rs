use std::collections::BTreeMap;

use actors::slots::{Family, Placement, Slots, TurnOrder, Turned};
use serde::Deserialize;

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
    #[serde(default)]
    before: Option<Vec<String>>,
    pass: Vec<Pass>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pass {
    #[serde(default)]
    room: Option<Vec<String>>,
    #[serde(default)]
    arrivals: Vec<String>,
    #[serde(default)]
    work: SlotPass,
    #[serde(default)]
    turns: BTreeMap<String, Scripted>,
    visits: Vec<String>,
    after: Vec<String>,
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
    #[serde(default)]
    becomes: Option<String>,
    #[serde(default)]
    arrivals: Vec<String>,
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
        assert!(!self.entries.is_empty(), "{}: cites no entry", self.id);
        match self.capacity {
            2 => self.run_with::<2>(),
            3 => self.run_with::<3>(),
            4 => self.run_with::<4>(),
            other => Err(format!("{}: no runner for capacity {other}", self.id)),
        }
    }

    fn pool<const N: usize>(&self) -> Result<Slots<String, N>, String> {
        let Some(before) = &self.before else {
            return Ok(Slots::new(self.family()));
        };
        let places: [Option<String>; N] = before
            .iter()
            .map(|name| Some(name.clone()).filter(|text| !text.is_empty()))
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| format!("{}: before holds other than {N} slots", self.id))?;
        Ok(Slots::restored(self.family(), places))
    }

    fn run_with<const N: usize>(&self) -> Result<(), String> {
        let mut pool = self.pool::<N>()?;
        if self.before.is_none() {
            assert!(
                pool.places().iter().all(Option::is_none),
                "{}: a new pool starts empty",
                self.id
            );
        }
        for (number, pass) in self.pass.iter().enumerate() {
            let visits = pass.run(&mut pool);
            let at = format!("{} pass {number}", self.id);
            assert_eq!(visits, pass.visits, "{at} visits");
            assert_eq!(occupancy(&pool), pass.after, "{at} after");
        }
        Ok(())
    }
}

impl Pass {
    fn run<const N: usize>(&self, pool: &mut Slots<String, N>) -> Vec<String> {
        if let Some(room) = &self.room {
            pool.replace(room.iter().cloned());
        }
        pool.place(self.arrivals.iter().cloned());
        let mut visits = Vec::new();
        if self.work == SlotPass::Held {
            assert!(self.arrivals.is_empty(), "a held pass has no arrivals");
            return visits;
        }
        pool.take_turns(|_, occupant| {
            let script = self.turns.get(&occupant);
            visits.push(occupant.clone());
            scripted_turn(occupant, script)
        });
        visits
    }
}

fn scripted_turn(occupant: String, script: Option<&Scripted>) -> Turned<String, Vec<String>> {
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

fn occupancy<const N: usize>(pool: &Slots<String, N>) -> Vec<String> {
    pool.places()
        .iter()
        .map(|place| place.clone().unwrap_or_default())
        .collect()
}

#[test]
fn every_vector_runs_through_the_store() -> Result<(), Box<dyn std::error::Error>> {
    let suite: Suite = toml::from_str(&vector_file::read("actor-slots")?)?;
    assert_eq!(suite.vector.len(), 10);
    for vector in &suite.vector {
        vector.run()?;
    }
    Ok(())
}

#[test]
fn vector_schema_rejects_unknown_keys() {
    assert!(toml::from_str::<Suite>("vector = []\nunknown = 1").is_err());
}

#[test]
fn occupied_slots_are_listed_in_ascending_order() {
    let family = Family {
        placement: Placement::HighestFree,
        turns: TurnOrder::Descending,
    };
    let mut pool = Slots::<&str, 3>::new(family);
    pool.place(["top", "middle"]);
    let listed: Vec<_> = pool
        .occupied()
        .map(|(slot, name)| (slot.ordinal(), *name))
        .collect();
    assert_eq!(listed, [(1, "middle"), (2, "top")]);
}
