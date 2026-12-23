use crate::production::{AdmissionFault, ProductionContent, ProductionRules};
use serde::Serialize;
use sha2::{Digest, Sha256};

const IDENTITY_VERSION: u8 = 1;
const CONTENT_DOMAIN: &[u8] = b"game.production.content";
const RULES_DOMAIN: &[u8] = b"game.production.rules";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentDigest([u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RulesDigest([u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub content: ContentDigest,
    pub rules: RulesDigest,
}

impl ContentDigest {
    pub(crate) fn of(content: &ProductionContent) -> Result<Self, AdmissionFault> {
        digest(CONTENT_DOMAIN, content)
            .map(Self)
            .map_err(|_| AdmissionFault::ContentEncoding)
    }
}

impl RulesDigest {
    pub(crate) fn of(rules: &ProductionRules) -> Result<Self, AdmissionFault> {
        let Some(flight) = &rules.ceres_flight else {
            return Self::encode(rules);
        };
        Self::encode(&(rules, flight))
    }

    fn encode(value: &impl Serialize) -> Result<Self, AdmissionFault> {
        digest(RULES_DOMAIN, value)
            .map(Self)
            .map_err(|_| AdmissionFault::RulesEncoding)
    }
}

impl Identity {
    pub(crate) fn new(
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        Ok(Self {
            content: ContentDigest::of(content)?,
            rules: RulesDigest::of(rules)?,
        })
    }

    pub(crate) fn check_content(self, candidate: ContentDigest) -> Result<(), AdmissionFault> {
        if candidate == self.content {
            Ok(())
        } else {
            Err(AdmissionFault::ContentChanged)
        }
    }

    pub(crate) fn check_rules(self, candidate: RulesDigest) -> Result<(), AdmissionFault> {
        if candidate == self.rules {
            Ok(())
        } else {
            Err(AdmissionFault::RulesChanged)
        }
    }
}

fn digest(domain: &[u8], value: &impl Serialize) -> Result<[u8; 32], canonical::EncodeError> {
    let payload = canonical::try_identity_bytes(value)?;
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0, IDENTITY_VERSION]);
    hash.update(payload.as_slice());
    Ok(hash.finalize().into())
}
