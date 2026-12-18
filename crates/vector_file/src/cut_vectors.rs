//! The envelope shared by vector files whose vectors are one cut or a sequence of cuts.
//!
//! Each vector names itself and its source, may carry a domain's starting state, and then either
//! states one cut in its own keys or lists its cuts under `cut`. Every part decodes strictly, so a
//! key that neither the envelope, the domain's start nor its cut knows fails the test.

use serde::Deserialize;
use serde::de::DeserializeOwned;

const ENVELOPE_KEYS: [&str; 5] = ["id", "source", "entries", "row", "frame"];
const SEQUENCE_KEY: &str = "cut";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    row: Option<String>,
    frame: Option<u32>,
}

/// One vector: its id, the domain's starting state and the cuts it runs in order.
pub struct CutVector<Start, Cut> {
    pub id: String,
    pub start: Start,
    pub cuts: Vec<Cut>,
}

fn take(vector: &mut toml::Table, keys: &[&str]) -> toml::Table {
    keys.iter()
        .filter_map(|&key| vector.remove_entry(key))
        .collect()
}

fn decode<T: DeserializeOwned>(table: toml::Table, part: &str, id: &str) -> Result<T, String> {
    toml::Value::Table(table)
        .try_into()
        .map_err(|error| format!("{id}: {part}: {error}"))
}

fn cut_vector<Start: DeserializeOwned, Cut: DeserializeOwned>(
    mut vector: toml::Table,
    start_keys: &[&str],
) -> Result<CutVector<Start, Cut>, String> {
    let envelope: Envelope = decode(take(&mut vector, &ENVELOPE_KEYS), "envelope", "a vector")?;
    let id = envelope.id;
    if matches!(envelope.source, Source::Recorded)
        && (envelope.row.is_none() || envelope.frame.is_none())
    {
        return Err(format!("{id}: a recorded vector names its row and frame"));
    }
    let start = decode(take(&mut vector, start_keys), "start", &id)?;
    let sequence: Vec<Cut> = vector
        .remove(SEQUENCE_KEY)
        .map(|cuts| {
            cuts.try_into()
                .map_err(|error| format!("{id}: cuts: {error}"))
        })
        .transpose()?
        .unwrap_or_default();
    if vector.is_empty() == sequence.is_empty() {
        return Err(format!("{id}: a vector is one cut or a sequence of cuts"));
    }
    let cuts = if vector.is_empty() {
        sequence
    } else {
        vec![decode(vector, "cut", &id)?]
    };
    Ok(CutVector { id, start, cuts })
}

/// Decodes vectors from TOML, taking `start_keys` from each vector as its starting state.
pub fn parse<Start: DeserializeOwned, Cut: DeserializeOwned>(
    text: &str,
    start_keys: &[&str],
) -> Result<Vec<CutVector<Start, Cut>>, String> {
    let file: File = toml::from_str(text).map_err(|error| error.to_string())?;
    file.vector
        .into_iter()
        .map(|vector| cut_vector(vector, start_keys))
        .collect()
}
