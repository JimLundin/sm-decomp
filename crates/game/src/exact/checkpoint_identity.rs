use crate::production::{AdmissionFault, Content, Rules};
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
    pub(crate) fn of(content: &Content) -> Result<Self, AdmissionFault> {
        canonical::try_identity_bytes(content)
            .map(|payload| Self(digest(CONTENT_DOMAIN, &payload)))
            .map_err(|_| AdmissionFault::ContentEncoding)
    }
}

impl RulesDigest {
    pub(crate) fn of(rules: &Rules) -> Result<Self, AdmissionFault> {
        canonical::try_identity_bytes(rules)
            .map(|payload| Self(digest(RULES_DOMAIN, &payload)))
            .map_err(|_| AdmissionFault::RulesEncoding)
    }
}

impl Identity {
    pub(crate) fn new(content: &Content, rules: &Rules) -> Result<Self, AdmissionFault> {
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

fn digest(domain: &[u8], payload: &canonical::IdentityBytes) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0, IDENTITY_VERSION]);
    hash.update(payload.as_slice());
    hash.finalize().into()
}
