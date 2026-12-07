pub(super) mod escape;

use super::index::{Borrowed, Case, InputProvider, Responsibility, Start};
use super::intro_sources::{Join, Room};
use game::production::played::intro_rooms::Start as Scene;
use serde::Deserialize;
use std::{collections::BTreeMap, fmt, sync::Arc};

#[derive(Clone, Default, Deserialize)]
#[serde(from = "BTreeMap<String, Operation>")]
pub struct Operations(Arc<BTreeMap<String, Operation>>);

impl From<BTreeMap<String, Operation>> for Operations {
    fn from(operations: BTreeMap<String, Operation>) -> Self {
        Self(Arc::new(operations))
    }
}

#[cfg(test)]
impl serde::Serialize for Operations {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(serializer)
    }
}

impl fmt::Debug for Operations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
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
            Self::Escape(origins) => origin.is_some_and(|actual| origins.contains(&actual)),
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
    ConnectedDirectory,
    FixtureInputs,
    FixtureDirectory,
}

impl Packet {
    fn selected<'a>(&self, case: &'a Case) -> Option<&'a str> {
        match self {
            Self::SenderInputs => Some(case.sender_packet().ok()?.input_path()),
            Self::ConnectedDirectory => Some(&case.connected_packet.as_ref()?.directory),
            Self::FixtureInputs => Some(&case.fixture_pair().ok()?.inputs.path),
            Self::FixtureDirectory => {
                Some(case.fixture_pair().ok()?.inputs.path.split_once('/')?.0)
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    operation: String,
    provider: Option<String>,
    #[serde(default)]
    claim: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Declaration {
    Operation(Reference),
    Published(Borrowed),
}

impl Operations {
    fn resolve(&self, binding: Reference) -> Option<Borrowed> {
        let source = self.0.get(&binding.operation)?;
        let provider = match (&source.provider, binding.provider) {
            (Provider::Fixed(fixed), None) => fixed.clone(),
            (Provider::Selected { .. }, Some(packet)) => packet,
            _ => return None,
        };
        Some(Borrowed {
            dependency: source.dependency.clone(),
            fields: source.fields.clone(),
            phase: source.phase.clone(),
            provider,
            claim: binding.claim,
        })
    }

    pub(super) fn borrowed(&self, declared: Vec<Declaration>) -> Option<Vec<Borrowed>> {
        declared
            .into_iter()
            .map(|entry| match entry {
                Declaration::Published(input) => Some(input),
                Declaration::Operation(binding) => self.resolve(binding),
            })
            .collect()
    }
}

impl Borrowed {
    pub(super) fn describes(&self, dependency: &str, fields: &[String], phase: &str) -> bool {
        self.dependency == dependency
            && self.phase == phase
            && fields.len() == self.fields.len()
            && fields.iter().all(|field| self.fields.contains(field))
    }
}

impl Operation {
    fn describes(&self, input: &Borrowed) -> bool {
        input.describes(&self.dependency, &self.fields, &self.phase)
    }

    fn admits(&self, case: &Case, input: &Borrowed) -> bool {
        self.describes(input)
            && match &self.provider {
                Provider::Fixed(provider) => *provider == input.provider,
                Provider::Selected {
                    packet,
                    prefix,
                    suffix,
                } => input
                    .provider
                    .strip_prefix(prefix)
                    .and_then(|path| path.strip_suffix(suffix))
                    .is_some_and(|path| packet.selected(case) == Some(path)),
            }
    }
}

pub(super) fn valid(case: &Case) -> bool {
    let origins = escape::Origin::candidates(case);
    if origins.is_empty() {
        valid_for(case, None)
    } else {
        origins.iter().any(|&origin| valid_for(case, Some(origin)))
    }
}

fn valid_for(case: &Case, origin: Option<escape::Origin>) -> bool {
    let required: Vec<_> = case
        .operations
        .0
        .values()
        .filter(|op| op.readers.contains(&case.inputs) && op.selection.applies(case, origin))
        .collect();
    case.borrowed.len() == required.len()
        && required
            .iter()
            .all(|op| case.borrowed.iter().any(|input| op.admits(case, input)))
}

#[cfg(test)]
mod tests;
