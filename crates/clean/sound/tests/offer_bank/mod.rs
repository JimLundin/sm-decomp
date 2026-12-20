use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error as NameError, StrDeserializer};
use sound::{CueId, EffectBank, EffectBankRow, EffectOccasion, SoundGroup};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BankFixture {
    name: String,
    rows: Vec<BankRow>,
}

#[derive(Deserialize)]
pub struct BankRow(pub CueId, String, pub EffectOccasion, pub u8);

impl From<&BankRow> for EffectBankRow {
    fn from(row: &BankRow) -> Self {
        let BankRow(cue, queue, occasion, allowance) = row;
        let queue = if queue.is_empty() {
            None
        } else {
            Some(SoundGroup::deserialize(StrDeserializer::<NameError>::new(queue)).expect(queue))
        };
        Self {
            cue: *cue,
            queue,
            occasion: *occasion,
            allowance: *allowance,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SenderVectors<T> {
    bank: Vec<BankFixture>,
    vector: Vec<T>,
}

pub fn decode<T: DeserializeOwned>(text: &str) -> Result<SenderVectors<T>, toml::de::Error> {
    toml::from_str(text)
}

pub fn banks<T: DeserializeOwned>(raw: &str) -> (BTreeMap<String, Vec<EffectBankRow>>, Vec<T>) {
    let SenderVectors { bank, vector } = decode(raw).expect("known sound vector keys");
    let mut banks = BTreeMap::new();
    for fixture in bank {
        let rows = fixture.rows.iter().map(EffectBankRow::from).collect();
        assert_eq!(
            banks.insert(fixture.name, rows),
            None,
            "duplicate sound bank"
        );
    }
    (banks, vector)
}

pub fn opening_rows() -> Vec<EffectBankRow> {
    let raw = vector_file::companion("audio-sender").expect("opening sound bank fixture");
    let (mut banks, _) = banks::<serde::de::IgnoredAny>(&raw);
    banks.remove("opening").expect("opening bank")
}

pub fn opening_bank() -> EffectBank {
    EffectBank::new(opening_rows()).expect("admitted opening bank")
}
