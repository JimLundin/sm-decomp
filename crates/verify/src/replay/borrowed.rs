pub(super) mod escape;

use super::index::{Borrowed, Case, InputProvider, Responsibility, Start};
use super::intro_sources::{Join, Room};
use super::save_files::SaveSource;
use game::production::played::intro_rooms::Start as Scene;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(
    from = "BTreeMap<String, Operation>",
    into = "BTreeMap<String, Operation>"
)]
pub struct Operations(Arc<BTreeMap<String, Operation>>);

impl From<BTreeMap<String, Operation>> for Operations {
    fn from(operations: BTreeMap<String, Operation>) -> Self {
        Self(Arc::new(operations))
    }
}

impl From<Operations> for BTreeMap<String, Operation> {
    fn from(operations: Operations) -> Self {
        Arc::unwrap_or_clone(operations.0)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Operation {
    readers: Vec<InputProvider>,
    #[serde(default, skip_serializing_if = "Selection::is_all")]
    selection: Selection,
    dependency: String,
    provider: Provider,
    fields: Vec<String>,
    phase: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Selection {
    #[default]
    All,
    Movement,
    Escape(Vec<escape::Origin>),
    NativeOffer,
    ConstructedOffer,
    IntroRoom(#[serde(with = "Room")] Scene),
    Save(SaveSource),
}

impl Selection {
    const fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }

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
            Self::Save(source) => case
                .save_steps
                .as_ref()
                .is_some_and(|steps| steps.uses(*source)),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Provider {
    Fixed(String),
    Selected {
        packet: Packet,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        prefix: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        suffix: String,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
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
