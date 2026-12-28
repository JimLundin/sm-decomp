use enum_map::Enum;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, btree_map::Entry};
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum SoundGroup {
    Action,
    Ambient,
    Contact,
}

impl SoundGroup {
    pub const IN_TURN_ORDER: [Self; 3] = [Self::Action, Self::Ambient, Self::Contact];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum CueId {
    Footstep,
    PlainSpin,
    SpinEnded,
    Land,
    Beam,
    SamusSilence,
    BackgroundSilence,
    Door,
    ShaftExplosion,
    SpaceJump,
    ScrewAttack,
    ScrewAttackEnded,
    ContactSilence,
    Boosting,
    Hurt,
    HardLand,
    LowEnergyWarning,
    BeamImpact,
    MenuCursor,
    FileChosen,
    MenuSelected,
    ItemSwitchClick,
    IntroClick,
    DiscoveryHatch,
    DiscoveryCry,
    RidleyRoar,
    CeresBabyCry,
    TailSwish,
    RidleyGetaway,
    WarningStroke,
    BlockCrumbles,
    BlockBreaksOnContact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EffectOccasion {
    Usual,
    Touchdown,
    HurtSpinRestart,
    PassageSpinRestart,
    ShutterOpening,
    Blackout,
    BombBlock,
    SuperMissileBlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectOffer {
    pub cue: CueId,
    pub occasion: EffectOccasion,
}

impl EffectOffer {
    #[must_use]
    pub const fn new(cue: CueId, occasion: EffectOccasion) -> Self {
        Self { cue, occasion }
    }

    #[must_use]
    pub const fn usual(cue: CueId) -> Self {
        Self::new(cue, EffectOccasion::Usual)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueAllowance {
    One,
    Three,
    Six,
    Nine,
    Fifteen,
}

const ALLOWANCES: [CueAllowance; 5] = [
    CueAllowance::One,
    CueAllowance::Three,
    CueAllowance::Six,
    CueAllowance::Nine,
    CueAllowance::Fifteen,
];

impl CueAllowance {
    #[must_use]
    pub const fn cues(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Three => 3,
            Self::Six => 6,
            Self::Nine => 9,
            Self::Fifteen => 15,
        }
    }

    pub fn from_count(count: u8) -> Result<Self, EffectBankError> {
        ALLOWANCES
            .into_iter()
            .find(|allowance| allowance.cues() == count)
            .ok_or(EffectBankError::InvalidAllowance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectBankRow {
    pub cue: CueId,
    pub queue: Option<SoundGroup>,
    pub occasion: EffectOccasion,
    pub allowance: u8,
}

impl EffectBankRow {
    #[must_use]
    pub const fn new(
        cue: CueId,
        queue: SoundGroup,
        occasion: EffectOccasion,
        allowance: CueAllowance,
    ) -> Self {
        Self {
            cue,
            queue: Some(queue),
            occasion,
            allowance: allowance.cues(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum EffectBankError {
    DuplicateOccasion,
    ConflictingQueue,
    UnknownQueue,
    InvalidAllowance,
}

impl fmt::Display for EffectBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DuplicateOccasion => "an effect cue repeats an occasion",
            Self::ConflictingQueue => "an effect cue names more than one queue",
            Self::UnknownQueue => "an effect cue has no queue",
            Self::InvalidAllowance => "an effect allowance is outside the declared choices",
        })
    }
}

impl std::error::Error for EffectBankError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum EffectRefusal {
    UnknownCue,
    UnknownOccasion,
    WrongQueue,
    InterruptedLine,
}

impl fmt::Display for EffectRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownCue => "the effect bank does not admit this cue",
            Self::UnknownOccasion => "the effect bank does not admit this occasion for the cue",
            Self::WrongQueue => "the effect bank gives this cue a different queue",
            Self::InterruptedLine => "an interrupted sender must carry an absent request line",
        })
    }
}

impl std::error::Error for EffectRefusal {}

#[derive(Debug, PartialEq, Eq)]
struct CueRows {
    queue: SoundGroup,
    allowances: BTreeMap<EffectOccasion, CueAllowance>,
}

impl CueRows {
    fn allow(
        &mut self,
        occasion: EffectOccasion,
        allowance: CueAllowance,
    ) -> Result<(), EffectBankError> {
        let Entry::Vacant(entry) = self.allowances.entry(occasion) else {
            return Err(EffectBankError::DuplicateOccasion);
        };
        let _ = entry.insert(allowance);
        Ok(())
    }

    fn bank_rows(&self, cue: CueId) -> impl Iterator<Item = EffectBankRow> + '_ {
        let queue = self.queue;
        self.allowances
            .iter()
            .map(move |(&occasion, &allowance)| EffectBankRow::new(cue, queue, occasion, allowance))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<EffectBankRow>", into = "Vec<EffectBankRow>")]
pub struct EffectBank(Arc<BTreeMap<CueId, CueRows>>);

pub(crate) struct OfferRule {
    pub(crate) group: SoundGroup,
    pub(crate) allowance: CueAllowance,
}

impl EffectBank {
    pub fn new(rows: impl IntoIterator<Item = EffectBankRow>) -> Result<Self, EffectBankError> {
        let cues = rows.into_iter().try_fold(BTreeMap::new(), Self::inserted)?;
        Ok(Self(Arc::new(cues)))
    }

    fn inserted(
        mut cues: BTreeMap<CueId, CueRows>,
        row: EffectBankRow,
    ) -> Result<BTreeMap<CueId, CueRows>, EffectBankError> {
        Self::insert(&mut cues, row)?;
        Ok(cues)
    }

    fn insert(
        cues: &mut BTreeMap<CueId, CueRows>,
        row: EffectBankRow,
    ) -> Result<(), EffectBankError> {
        let queue = row.queue.ok_or(EffectBankError::UnknownQueue)?;
        let allowance = CueAllowance::from_count(row.allowance)?;
        let cue = cues.entry(row.cue).or_insert_with(|| CueRows {
            queue,
            allowances: BTreeMap::new(),
        });
        if cue.queue == queue {
            cue.allow(row.occasion, allowance)
        } else {
            Err(EffectBankError::ConflictingQueue)
        }
    }

    pub fn queue(&self, cue: CueId) -> Result<SoundGroup, EffectRefusal> {
        self.0
            .get(&cue)
            .map(|rows| rows.queue)
            .ok_or(EffectRefusal::UnknownCue)
    }

    pub(crate) fn require_group(&self, group: SoundGroup, cue: CueId) -> Result<(), EffectRefusal> {
        if self.queue(cue)? == group {
            Ok(())
        } else {
            Err(EffectRefusal::WrongQueue)
        }
    }

    pub fn resolve(&self, offer: EffectOffer) -> Result<(SoundGroup, CueAllowance), EffectRefusal> {
        let OfferRule { group, allowance } = self.offer_rule(offer)?;
        Ok((group, allowance))
    }

    pub(crate) fn offer_rule(&self, offer: EffectOffer) -> Result<OfferRule, EffectRefusal> {
        let rows = self.0.get(&offer.cue).ok_or(EffectRefusal::UnknownCue)?;
        let &allowance = rows
            .allowances
            .get(&offer.occasion)
            .ok_or(EffectRefusal::UnknownOccasion)?;
        Ok(OfferRule {
            group: rows.queue,
            allowance,
        })
    }
}

impl TryFrom<Vec<EffectBankRow>> for EffectBank {
    type Error = EffectBankError;

    fn try_from(rows: Vec<EffectBankRow>) -> Result<Self, Self::Error> {
        Self::new(rows)
    }
}

impl From<EffectBank> for Vec<EffectBankRow> {
    fn from(EffectBank(cues): EffectBank) -> Self {
        cues.iter()
            .flat_map(|(&cue, definition)| definition.bank_rows(cue))
            .collect()
    }
}
