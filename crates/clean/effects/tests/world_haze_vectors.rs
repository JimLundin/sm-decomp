use std::{collections::BTreeMap, error::Error};

use effects::haze::{
    BandIntent, DisplayIntent, HazeBands, HazeChange, HazeColour, HazeFade, HazeLevel, HazePeak,
    HazeState, HazeStep, ThirdBackground, ordinary_opportunity,
};
use render::Colour;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<Entry>,
    before: Snapshot,
    after: Snapshot,
    output: Output,
    continues: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize)]
enum Entry {
    #[serde(rename = "HazeBrightens")]
    Brightens,
    #[serde(rename = "HazeSettles")]
    Settles,
    #[serde(rename = "HazeHolds")]
    Holds,
}

impl From<Entry> for HazeChange {
    fn from(entry: Entry) -> Self {
        match entry {
            Entry::Brightens => Self::BrightEdgeGrew,
            Entry::Settles => Self::ReachedSteady,
            Entry::Holds => Self::StayedSteady,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FadeName {
    Brightening,
    Steady,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    colour: HazeColour,
    fade: FadeName,
    bands: HazeBands,
    peak: Option<HazePeak>,
}

impl TryFrom<Snapshot> for HazeState {
    type Error = &'static str;

    fn try_from(snapshot: Snapshot) -> Result<Self, Self::Error> {
        let fade = match (snapshot.fade, snapshot.peak) {
            (FadeName::Brightening, Some(peak)) => HazeFade::Brightening(peak),
            (FadeName::Steady, None) => HazeFade::Steady,
            (FadeName::Brightening, None) => return Err("brightening requires a peak"),
            (FadeName::Steady, Some(_)) => return Err("steady must not carry a peak"),
        };
        Ok(Self {
            colour: snapshot.colour,
            fade,
            bands: snapshot.bands,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum BandsEffect {
    Replace,
    Retain,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum BackdropName {
    Black,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum ThirdBackgroundRecord {
    Included,
    Excluded,
}

types::stored_choice!(ThirdBackgroundRecord, false => Included, true => Excluded);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    bands: BandsEffect,
    backdrop: BackdropName,
    excludes_third_background: ThirdBackgroundRecord,
}

impl Output {
    fn check(&self, actual: DisplayIntent, id: &str) {
        let bands = match self.bands {
            BandsEffect::Replace => BandIntent::Prepare,
            BandsEffect::Retain => BandIntent::Retain,
        };
        let backdrop = match self.backdrop {
            BackdropName::Black => Colour::BLACK,
        };
        assert_eq!(actual.bands, bands, "{id}: output.bands");
        assert_eq!(actual.backdrop, backdrop, "{id}: output.backdrop");
        assert_eq!(
            actual.third_background == ThirdBackground::Excluded,
            bool::from(self.excludes_third_background),
            "{id}: output.excludes_third_background"
        );
    }
}

fn restored(state: HazeState) -> Result<HazeState, Box<dyn Error>> {
    Ok(toml::from_str(&toml::to_string(&state)?)?)
}

fn run_vector(
    vector: Vector,
    completed: &mut BTreeMap<String, HazeState>,
) -> Result<(), Box<dyn Error>> {
    let Vector {
        id,
        source,
        entries,
        before,
        after,
        output,
        continues,
    } = vector;
    let before = HazeState::try_from(before)?;
    let expected = HazeState::try_from(after)?;
    let step = ordinary_opportunity(before);
    assert_eq!(step.state, expected, "{id} ({source:?}): after");
    output.check(step.display, &id);
    let expected_changes: Vec<_> = entries.into_iter().map(HazeChange::from).collect();
    assert_eq!(expected_changes, [step.change], "{id}: haze change");
    check_restore(before, step, &id)?;

    if let Some(previous_id) = continues {
        let previous = *completed
            .get(&previous_id)
            .ok_or_else(|| format!("{id}: continuation from missing result {previous_id}"))?;
        assert_eq!(previous, before, "{id}: carried state from {previous_id}");
        assert_eq!(ordinary_opportunity(previous), step, "{id}: continuation");
        check_restore(previous, step, &id)?;
    }
    assert_eq!(restored(step.state)?, step.state, "{id}: save result");
    assert!(
        completed.insert(id.clone(), step.state).is_none(),
        "duplicate vector {id}"
    );
    Ok(())
}

fn check_restore(before: HazeState, step: HazeStep, id: &str) -> Result<(), Box<dyn Error>> {
    let fresh = restored(before)?;
    assert_eq!(fresh, before, "{id}: restore state");
    assert_eq!(
        ordinary_opportunity(fresh),
        step,
        "{id}: restored opportunity"
    );
    Ok(())
}

#[test]
fn world_haze_vectors() -> Result<(), Box<dyn Error>> {
    let vectors: Vectors = toml::from_str(&vector_file::read("world-haze")?)?;
    let mut completed = BTreeMap::new();
    for vector in vectors.vector {
        run_vector(vector, &mut completed)?;
    }
    Ok(())
}

#[test]
fn peak_and_band_ranges() {
    assert!(HazePeak::new(0).is_some());
    let settled = HazePeak::new(16).unwrap();
    assert_eq!(settled.level_to_prepare(), None);
    assert!(HazePeak::new(17).is_none());
    let dark = HazeLevel::new(0).unwrap();
    assert_eq!(dark.dimmed(), dark);
    let brightest = HazeLevel::new(15).unwrap();
    assert_eq!(brightest.following_peak(), settled);
    assert!(HazeLevel::new(16).is_none());
}
