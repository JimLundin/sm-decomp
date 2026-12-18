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
    pub fn of(content: &ProductionContent) -> Result<Self, AdmissionFault> {
        digest(CONTENT_DOMAIN, content)
            .map(Self)
            .map_err(|_| AdmissionFault::ContentEncoding)
    }
}

impl RulesDigest {
    pub fn of(rules: &ProductionRules) -> Result<Self, AdmissionFault> {
        digest(RULES_DOMAIN, rules)
            .map(Self)
            .map_err(|_| AdmissionFault::RulesEncoding)
    }
}

impl Identity {
    pub fn new(
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        Ok(Self {
            content: ContentDigest::of(content)?,
            rules: RulesDigest::of(rules)?,
        })
    }

    pub(crate) fn in_domain(
        (content_domain, rules_domain): (&[u8], &[u8]),
        content: &impl Serialize,
        rules: &impl Serialize,
    ) -> Result<Self, AdmissionFault> {
        Ok(Self {
            content: ContentDigest(
                digest(content_domain, content).map_err(|_| AdmissionFault::ContentEncoding)?,
            ),
            rules: RulesDigest(
                digest(rules_domain, rules).map_err(|_| AdmissionFault::RulesEncoding)?,
            ),
        })
    }

    pub fn check_content(self, candidate: ContentDigest) -> Result<(), AdmissionFault> {
        if candidate != self.content {
            return Err(AdmissionFault::ContentChanged);
        }
        Ok(())
    }

    pub fn check_rules(self, candidate: RulesDigest) -> Result<(), AdmissionFault> {
        if candidate != self.rules {
            return Err(AdmissionFault::RulesChanged);
        }
        Ok(())
    }
}

fn digest(domain: &[u8], value: &impl Serialize) -> Result<[u8; 32], canonical::EncodeError> {
    let payload = canonical::try_identity_bytes(value)?;
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0, IDENTITY_VERSION]);
    hash.update(payload);
    Ok(hash.finalize().into())
}
