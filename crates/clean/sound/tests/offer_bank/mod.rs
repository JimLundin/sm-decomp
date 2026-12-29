use serde::Deserialize;
use serde::de::DeserializeOwned;
use sound::{EffectBank, EffectBankRow};
use std::collections::BTreeMap;
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BankFixture {
    name: String,
    rows: NonEmpty<EffectBankRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SenderVectors<T> {
    bank: NonEmpty<BankFixture>,
    vector: NonEmpty<T>,
}

pub(crate) fn decode<T: DeserializeOwned>(text: &str) -> Result<SenderVectors<T>, toml::de::Error> {
    toml::from_str(text)
}

pub(crate) struct BankVectors<T> {
    pub(crate) banks: BTreeMap<String, Vec<EffectBankRow>>,
    pub(crate) vectors: NonEmpty<T>,
}

pub(crate) fn banks<T: DeserializeOwned>(raw: &str) -> BankVectors<T> {
    let SenderVectors { bank, vector } = decode(raw).expect("known sound vector keys");
    let banks = bank.into_iter().fold(BTreeMap::new(), with_fixture);
    BankVectors {
        banks,
        vectors: vector,
    }
}

fn with_fixture(
    mut banks: BTreeMap<String, Vec<EffectBankRow>>,
    fixture: BankFixture,
) -> BTreeMap<String, Vec<EffectBankRow>> {
    let rows = fixture.rows.into_iter().collect();
    assert_eq!(
        banks.insert(fixture.name, rows),
        None,
        "duplicate sound bank"
    );
    banks
}

pub(crate) fn opening_rows() -> Vec<EffectBankRow> {
    let raw = vector_file::companion("audio-sender").expect("opening sound bank fixture");
    let BankVectors { mut banks, vectors } = banks::<serde::de::IgnoredAny>(&raw);
    drop(vectors);
    banks.remove("opening").expect("opening bank")
}

pub(crate) fn opening_bank() -> EffectBank {
    EffectBank::new(&Vec::from_iter(opening_rows())).expect("admitted opening bank")
}
