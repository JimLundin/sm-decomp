pub(crate) mod escape;

use super::index::{Borrowed, Case, InputProvider, Responsibility, Start};
use super::intro_sources::{Join, Room};
use game::production::played::intro_rooms::Start as Scene;
use serde::Deserialize;
use std::{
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
    fn is_applicable(&self, case: &Case, origin: Option<escape::Origin>) -> bool {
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
struct OperationIdentity {
    dependency: String,
    provider: String,
    fields: BTreeSet<String>,
    phase: String,
}

fn field_set(fields: &[String]) -> Option<BTreeSet<String>> {
    let set: BTreeSet<String> = fields.iter().cloned().collect();
    if set.len() == fields.len() {
        Some(set)
    } else {
        None
    }
}

/// The identities as a set, when every one is known and none repeats.
fn identity_set(found: Option<Vec<OperationIdentity>>) -> Option<BTreeSet<OperationIdentity>> {
    let identities = found?;
    let count = identities.len();
    let set = BTreeSet::from_iter(identities);
    if set.len() == count { Some(set) } else { None }
}

impl Borrowed {
    fn identity(&self) -> Option<OperationIdentity> {
        Some(OperationIdentity {
            dependency: self.dependency.clone(),
            provider: self.provider.clone(),
            fields: field_set(&self.fields)?,
            phase: self.phase.clone(),
        })
    }
}

impl Operation {
    fn is_required_by(&self, case: &Case, origin: Option<escape::Origin>) -> bool {
        self.readers.contains(&case.inputs) && self.selection.is_applicable(case, origin)
    }

    fn identity(&self, case: &Case) -> Option<OperationIdentity> {
        let provider = match &self.provider {
            Provider::Fixed(provider) => provider.clone(),
            Provider::Selected {
                packet,
                prefix,
                suffix,
            } => {
                let path = case.input_path(packet)?;
                format!("{prefix}{path}{suffix}")
            }
        };
        Some(OperationIdentity {
            dependency: self.dependency.clone(),
            provider,
            fields: field_set(&self.fields)?,
            phase: self.phase.clone(),
        })
    }
}

pub(crate) fn is_valid(case: &Case) -> bool {
    let candidates = escape::Origin::candidates(case);
    let origins: Vec<Option<escape::Origin>> = if candidates.is_empty() {
        Vec::from([None])
    } else {
        candidates.into_iter().map(Some).collect()
    };
    origins.into_iter().any(|origin| is_valid_for(case, origin))
}

fn is_valid_for(case: &Case, origin: Option<escape::Origin>) -> bool {
    let required = identity_set(
        case.operations
            .by_name
            .values()
            .filter(|operation| operation.is_required_by(case, origin))
            .map(|operation| operation.identity(case))
            .collect(),
    );
    let borrowed = identity_set(case.borrowed.iter().map(Borrowed::identity).collect());
    required.is_some() && required == borrowed
}

#[cfg(test)]
mod tests;
