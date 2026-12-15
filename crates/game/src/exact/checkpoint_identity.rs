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
    pub fn of(content: &ProductionContent) -> Result<Option<Self>, AdmissionFault> {
        if let ProductionContent::Intro(_) = content {
            return Ok(None);
        }
        digest(CONTENT_DOMAIN, content)
            .map(|bytes| Some(Self(bytes)))
            .map_err(|_| AdmissionFault::ContentEncoding)
    }
}

impl RulesDigest {
    pub fn of(rules: &ProductionRules) -> Result<Option<Self>, AdmissionFault> {
        if let ProductionRules::Intro(_) = rules {
            return Ok(None);
        }
        digest(RULES_DOMAIN, rules)
            .map(|bytes| Some(Self(bytes)))
            .map_err(|_| AdmissionFault::RulesEncoding)
    }
}

impl Identity {
    pub fn new(
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<Option<Self>, AdmissionFault> {
        Ok(ContentDigest::of(content)?
            .zip(RulesDigest::of(rules)?)
            .map(|(content, rules)| Self { content, rules }))
    }

    pub fn check_content(self, candidate: Option<ContentDigest>) -> Result<(), AdmissionFault> {
        if candidate != Some(self.content) {
            return Err(AdmissionFault::ContentChanged);
        }
        Ok(())
    }

    pub fn check_rules(self, candidate: Option<RulesDigest>) -> Result<(), AdmissionFault> {
        if candidate != Some(self.rules) {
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
