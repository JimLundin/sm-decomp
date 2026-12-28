#![cfg(test)]

use serde::Deserialize;

mod vent_fixture;

mod interactions {
    pub(crate) mod composition;
    pub(crate) mod shaft;
}

use interactions::{composition, shaft};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<shaft::Vector>,
    shaft_picture: Vec<composition::Vector>,
}

#[derive(Deserialize)]
enum Entry {
    ShaftActorDraw,
    ActorShake,
    EffectSlots,
    EffectClip,
    PictureWindow,
    ShaftPictureOrder,
    ShaftPictureOpportunity,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum Source {
    #[serde(rename = "constructed")]
    Constructed,
}

fn run(vector: &shaft::Vector) -> &[Entry] {
    shaft::run(vector);
    &vector.entries
}

#[test]
fn every_vector_runs() -> Result<(), Box<dyn std::error::Error>> {
    let suite: Suite = toml::from_str(&vector_file::read("enemy-interactions")?)?;
    assert_eq!(suite.vector.len(), 34);
    for vector in &suite.vector {
        let _ = run(vector);
    }
    assert_eq!(suite.shaft_picture.len(), 14);
    for vector in &suite.shaft_picture {
        vector.run();
    }
    Ok(())
}

#[test]
fn vector_schema_rejects_unknown_keys() {
    assert_ne!(
        toml::from_str::<Suite>("vector = []\nshaft_picture = []\nunknown = true").err(),
        None,
        "unexpected suite key accepted"
    );
}
