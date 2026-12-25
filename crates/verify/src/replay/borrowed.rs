pub(crate) mod escape;

use super::index::{Borrowed, Case, InputProvider, Responsibility, Start};
use super::intro_sources::{Join, Room};
use game::production::played::intro_rooms::Start as Scene;
use serde::Deserialize;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

#[derive(Clone, Default, Deserialize)]
#[serde(from = "BTreeMap<String, Operation>")]
pub(crate) struct Operations {
    by_name: Arc<BTreeMap<String, Operation>>,
}

impl From<BTreeMap<String, Operation>> for Operations {
    fn from(operations: BTreeMap<String, Operation>) -> Self {
        Self {
            by_name: Arc::new(operations),
        }
    }
}

#[cfg(test)]
impl serde::Serialize for Operations {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.by_name.as_ref().serialize(serializer)
    }
}

impl fmt::Debug for Operations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.by_name.keys()).finish()
    }
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Operation {
    readers: Vec<InputProvider>,
    #[serde(default)]
    selection: Selection,
    dependency: String,
    provider: Provider,
    fields: Vec<String>,
    phase: String,
}

#[derive(Default, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "kebab-case")]
enum Selection {
    #[default]
    All,
    Movement,
    Escape(Vec<escape::Origin>),
    NativeOffer,
    ConstructedOffer,
    IntroRoom(#[serde(with = "Room")] Scene),
}

impl Selection {
    fn applies(&self, case: &Case, origin: Option<escape::Origin>) -> bool {
        match self {
            Self::All => true,
            Self::Movement => case.responsibilities == [Responsibility::Movement],
            Self::Escape(origins) => matches!(origin, Some(actual) if origins.contains(&actual)),
            Self::NativeOffer => matches!(case.start, Start::NativeSenderOffer { .. }),
            Self::ConstructedOffer => matches!(case.start, Start::ConstructedSenderOffer { .. }),
            Self::IntroRoom(scene) => matches!(
                &case.intro_join, Some(Join::Room { scene: selected, .. }) if selected == scene
            ),
        }
    }
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(untagged, deny_unknown_fields)]
enum Provider {
    Fixed(String),
    Selected {
        packet: Packet,
        #[serde(default)]
        prefix: String,
        #[serde(default)]
        suffix: String,
    },
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "kebab-case")]
enum Packet {
    SenderInputs,
    FixtureInputs,
}

impl Case {
    fn input_path(&self, packet: &Packet) -> Option<&str> {
        match packet {
            Packet::SenderInputs => Some(self.sender_packet().ok()?.input_path()),
            Packet::FixtureInputs => Some(&self.fixture_pair().ok()?.inputs.path),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reference {
    operation: String,
    provider: Option<String>,
    #[serde(default)]
    claim: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Declaration {
    Operation(Reference),
    Published(Borrowed),
}

impl Operations {
    fn resolve(&self, binding: Reference) -> Option<Borrowed> {
        let source = self.by_name.get(&binding.operation)?;
        let provider = match (&source.provider, binding.provider) {
            (Provider::Fixed(fixed), None) => Some(fixed.clone()),
            (Provider::Selected { .. }, Some(packet)) => Some(packet),
            _ => None,
        }?;
        Some(Borrowed {
            dependency: source.dependency.clone(),
            fields: source.fields.clone(),
            phase: source.phase.clone(),
            provider,
            claim: binding.claim,
        })
    }

    pub(crate) fn borrowed(&self, declared: Vec<Declaration>) -> Option<Vec<Borrowed>> {
        declared
            .into_iter()
            .map(|entry| match entry {
                Declaration::Published(input) => Some(input),
                Declaration::Operation(binding) => self.resolve(binding),
            })
            .collect()
    }
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct OperationIdentity<'a> {
    dependency: &'a str,
    provider: Cow<'a, str>,
    fields: BTreeSet<&'a str>,
    phase: &'a str,
}

fn field_set(fields: &[String]) -> Option<BTreeSet<&str>> {
    let set: BTreeSet<&str> = fields.iter().map(String::as_str).collect();
    if set.len() == fields.len() {
        Some(set)
    } else {
        None
    }
}

impl Borrowed {
    fn identity(&self) -> Option<OperationIdentity<'_>> {
        Some(OperationIdentity {
            dependency: &self.dependency,
            provider: Cow::Borrowed(&self.provider),
            fields: field_set(&self.fields)?,
            phase: &self.phase,
        })
    }
}

impl Operation {
    fn identity(&self, case: &Case) -> Option<OperationIdentity<'_>> {
        let provider = match &self.provider {
            Provider::Fixed(provider) => Cow::Borrowed(provider.as_str()),
            Provider::Selected {
                packet,
                prefix,
                suffix,
            } => {
                let path = case.input_path(packet)?;
                Cow::Owned(format!("{prefix}{path}{suffix}"))
            }
        };
        Some(OperationIdentity {
            dependency: &self.dependency,
            provider,
            fields: field_set(&self.fields)?,
            phase: &self.phase,
        })
    }
}

pub(crate) fn is_valid(case: &Case) -> bool {
    let origins = escape::Origin::candidates(case);
    if origins.is_empty() {
        valid_for(case, None)
    } else {
        origins.iter().any(|&origin| valid_for(case, Some(origin)))
    }
}

fn valid_for(case: &Case, origin: Option<escape::Origin>) -> bool {
    let mut required = BTreeSet::new();
    for operation in case
        .operations
        .by_name
        .values()
        .filter(|op| op.readers.contains(&case.inputs) && op.selection.applies(case, origin))
    {
        let Some(identity) = operation.identity(case) else {
            return false;
        };
        if !required.insert(identity) {
            return false;
        }
    }
    case.borrowed
        .iter()
        .all(|input| matches!(input.identity(), Some(identity) if required.remove(&identity)))
        && required.is_empty()
}

#[cfg(test)]
mod tests;
