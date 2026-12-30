use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::borrowed::Declaration;
pub use super::borrowed::Operations;
pub use super::native_packets::NativePacket;
use super::played::witnesses::Witnesses;

pub(crate) const CURRENT_FORMAT: u16 = 2;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(transparent)]
pub struct CaseId(pub String);

impl CaseId {
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaseKind {
    Scoped,
    Integrated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Responsibility {
    Blackout,
    Intro,
    IntroRooms,
    Flashback,
    Playback,
    SaveFiles,
    Discovery,
    LandingSite,
    Movement,
    Audio,
    Camera,
    Ceres,
    Weapons,
    Contact,
    ShaftPicture,
    Hud,
    Appearance,
    Progress,
    Blocks,
    Doors,
    AudioSender,
    Health,
    ColourEffects,
    Explosion,
    Departure,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "source", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Start {
    PlayedContinuation {
        seed: u64,
        frame: u64,
    },
    NativeOpportunity {
        path: PathBuf,
        sha256: String,
        video_frame: u64,
        source_start_index: u64,
        source_completion_index: u64,
    },
    NativeSenderOffer {
        source_id: usize,
    },
    ConstructedSenderOffer {
        control: SenderOfferControl,
    },
    CacheCut {
        frame: u64,
    },
    NativeSeed {
        path: PathBuf,
        sha256: String,
    },
}

impl Start {
    #[must_use]
    pub const fn sender_control(&self) -> Option<&SenderOfferControl> {
        match self {
            Self::ConstructedSenderOffer { control } => Some(control),
            Self::PlayedContinuation { .. }
            | Self::NativeOpportunity { .. }
            | Self::NativeSenderOffer { .. }
            | Self::CacheCut { .. }
            | Self::NativeSeed { .. } => None,
        }
    }

    #[must_use]
    pub fn native_seed(&self) -> Option<SeedFile<'_>> {
        match self {
            Self::NativeSeed { path, sha256 } => Some(SeedFile { path, sha256 }),
            Self::PlayedContinuation { .. }
            | Self::NativeOpportunity { .. }
            | Self::NativeSenderOffer { .. }
            | Self::ConstructedSenderOffer { .. }
            | Self::CacheCut { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedFile<'start> {
    pub path: &'start Path,
    pub sha256: &'start str,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SenderOfferControl {
    pub(crate) group: sound::SoundGroup,
    pub(crate) seed: sound::CueQueue,
    pub(crate) cues: Vec<sound::CueId>,
    pub(crate) allowance: sound::CueAllowance,
    pub(crate) permission: sound::OfferPermission,
    pub(crate) expected: sound::CueQueue,
}

impl SenderOfferControl {
    const fn has_cues(&self) -> bool {
        !self.cues.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    pub cut_inclusive: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InputProvider {
    PlayedCeresInputs,
    Blackout,
    ScopedCeresFlyby,
    ScopedCeresWarning,
    PlayedShaftSound,
    PlayedRoomOutputs,
    PlayedShaftScroll,
    ScopedFightPicture,
    ShaftPictures,
    ScopedGetawayInputs,
    ScopedIntroInputs,
    IntroRoomJoin,
    FlashbackSegments,
    CinematicActorSegments,
    IntroMissileInputs,
    ScopedIntroDelivery,
    DiscoverySegments,
    LandingSiteTiming,
    FlightFinishedFrames,
    StationFinishedFrames,
    DepartureCuts,
    NativeSearchInputs,
    NativeTouchdownInputs,
    PrecedingCutMovement,
    PrecedingCutCamera,
    PrecedingWeaponsContact,
    ScopedShotDrawing,
    PrecedingCutAppearance,
    ObservedProgressEvents,
    Unavailable,
    SenderOffers,
    NativeFrameInputs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContentProvider {
    PlayerRomImport,
    SenderGroup,
    OpeningCeresAudio,
    RecordedScrollRun,
    HudReference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExpectedProvider {
    NativeMovementWork,
    NativeTouchdownObservations,
    WitnessedRecordCache,
    PinnedRecordCache,
    SenderOfferQueue,
    PinnedShotDrawing,
    NativeDecodedCuts,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeProjection {
    pub directory: String,
    pub sha256: String,
    pub member: String,
}

pub(crate) fn is_fixture_component(name: &str) -> bool {
    Path::new(name).file_name() == Some(std::ffi::OsStr::new(name))
}

pub(crate) fn is_pinned_directory(directory: &str, sha256: &str) -> bool {
    is_fixture_component(directory) && is_valid_hash(sha256)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expectations {
    pub provider: ExpectedProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection: Option<NativeProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) played: Option<PlayedWindow>,
    pub fields: Vec<String>,
    pub outputs: Vec<String>,
    #[serde(default)]
    pub output_cut: Option<u64>,
}

impl Expectations {
    pub(crate) fn has_field(&self, field: &str) -> bool {
        self.fields
            .iter()
            .chain(&self.outputs)
            .any(|name| name == field)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum PlayedWindow {
    FightPicture { appends: [DoorAppend; 2] },
    Flyby { first: u64, output_fields: usize },
}

impl PlayedWindow {
    fn is_for(&self, provider: InputProvider) -> bool {
        match self {
            Self::FightPicture { .. } => provider == InputProvider::ScopedFightPicture,
            Self::Flyby { .. } => provider == InputProvider::ScopedCeresFlyby,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DoorAppend {
    pub cut: u64,
    pub cursor: u8,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Borrowed {
    pub dependency: String,
    pub provider: String,
    pub fields: Vec<String>,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
}

impl Borrowed {
    fn is_incomplete(&self) -> bool {
        self.fields.is_empty()
            || [&self.dependency, &self.provider, &self.phase]
                .into_iter()
                .any(String::is_empty)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureFile {
    pub path: String,
    pub sha256: String,
}

fn is_clean_component(part: &str) -> bool {
    is_fixture_component(part) && !part.contains('\0')
}

impl FixtureFile {
    pub(crate) fn is_valid(&self) -> bool {
        matches!(
            self.path.split_once('/'),
            Some((directory, name)) if is_clean_component(directory) && is_clean_component(name)
        ) && is_valid_hash(&self.sha256)
    }

    pub(crate) fn read<T: serde::de::DeserializeOwned>(
        &self,
        root: &Path,
    ) -> Result<T, super::result::Outcome> {
        if self.is_valid() {
            toml::from_str(&self.pinned_text(root)?).map_err(|_| self.failure("fixture schema"))
        } else {
            Err(self.failure("fixture reference"))
        }
    }

    fn pinned_text(&self, root: &Path) -> Result<String, super::result::Outcome> {
        let text = std::fs::read_to_string(root.join(&self.path))
            .map_err(|_| self.failure("fixture file"))?;
        if crate::lock::Sha256::of(text.as_bytes()).to_string() == self.sha256 {
            Ok(text)
        } else {
            Err(self.failure("fixture pin"))
        }
    }

    fn failure(&self, reason: &str) -> super::result::Outcome {
        super::data_failure(None, &format!("{} {reason}", self.path))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FixturePair {
    pub provider: InputProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    door_slots: Option<Vec<u8>>,
    pub inputs: FixtureFile,
    pub expected: FixtureFile,
}

impl FixturePair {
    pub(crate) fn door_slots(&self) -> Option<&[u8]> {
        self.door_slots.as_deref()
    }

    fn is_valid(&self) -> bool {
        self.provider.is_paired_fixture()
            && (self.provider == InputProvider::ScopedShotDrawing
                && matches!(self.door_slots(), Some(slots) if super::shot_drawing::has_valid_slots(slots))
                || self.provider != InputProvider::ScopedShotDrawing && self.door_slots.is_none())
            && self.inputs.path != self.expected.path
            && self.inputs.sha256 != self.expected.sha256
            && self.inputs.is_valid()
            && self.expected.is_valid()
    }
}

impl InputProvider {
    const fn is_witness_backed(self) -> bool {
        matches!(
            self,
            Self::PlayedCeresInputs
                | Self::ScopedCeresFlyby
                | Self::ScopedFightPicture
                | Self::ScopedCeresWarning
                | Self::PlayedShaftSound
                | Self::PlayedRoomOutputs
                | Self::PlayedShaftScroll
                | Self::ShaftPictures
        )
    }

    const fn is_paired_fixture(self) -> bool {
        matches!(self, Self::NativeTouchdownInputs | Self::ScopedShotDrawing)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case<Input> {
    pub id: CaseId,
    pub description: String,
    pub kind: CaseKind,
    pub row: String,
    pub start: Start,
    pub end: End,
    pub rules: Vec<String>,
    pub profile: String,
    pub responsibilities: Vec<Responsibility>,
    pub content: ContentProvider,
    pub inputs: InputProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) intro_join: Option<super::intro_sources::Join>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<FixturePair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_packet: Option<NativePacket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) played_witnesses: Option<Witnesses>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ordinary_witness: Option<super::recorded::Witness>,
    pub expectations: Expectations,
    pub limits: Vec<String>,
    #[serde(default)]
    pub qualifications: Vec<String>,
    pub borrowed: Vec<Input>,
    pub checkpoints: Checkpoints,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Checkpoints {
    Omitted,
    Required,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(try_from = "IndexDocument")]
pub struct Index {
    pub format: u16,
    pub engine_api: String,
    pub observation_schema: String,
    pub lock: PathBuf,
    #[serde(rename = "borrowed")]
    pub operations: Operations,
    #[serde(rename = "case")]
    pub cases: Vec<Case<Borrowed>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexDocument {
    format: u16,
    engine_api: String,
    observation_schema: String,
    lock: PathBuf,
    #[serde(default)]
    fixture: Vec<FixturePair>,
    played_witnesses: Option<Witnesses>,
    native_packet: Option<Vec<NativePacket>>,
    #[serde(default, rename = "borrowed")]
    operations: Operations,
    #[serde(rename = "case")]
    cases: Vec<Case<Declaration>>,
}

impl Case<Declaration> {
    fn resolved(self, operations: &Operations) -> Option<Case<Borrowed>> {
        Some(Case {
            borrowed: operations.borrowed(self.borrowed)?,
            id: self.id,
            description: self.description,
            kind: self.kind,
            row: self.row,
            start: self.start,
            end: self.end,
            rules: self.rules,
            profile: self.profile,
            responsibilities: self.responsibilities,
            content: self.content,
            inputs: self.inputs,
            intro_join: self.intro_join,
            fixture: self.fixture,
            native_packet: self.native_packet,
            played_witnesses: self.played_witnesses,
            ordinary_witness: self.ordinary_witness,
            expectations: self.expectations,
            limits: self.limits,
            qualifications: self.qualifications,
            checkpoints: self.checkpoints,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DocumentFault {
    #[error("invalid or duplicate provider fixture")]
    ProviderFixture,
    #[error("invalid or duplicate native packet")]
    NativePacket,
    #[error("invalid case or borrowed input operation")]
    CaseOperation,
    #[error("missing or invalid played witnesses")]
    PlayedWitnesses,
}

const PLAYED_WITNESSES: DocumentFault = DocumentFault::PlayedWitnesses;

impl TryFrom<IndexDocument> for Index {
    type Error = DocumentFault;

    fn try_from(doc: IndexDocument) -> Result<Self, Self::Error> {
        let by_provider = fixture_pairs(doc.fixture)?;
        let declarations = doc.native_packet.unwrap_or_default();
        validate_native_packets(&declarations)?;
        let shared_witnesses = doc
            .played_witnesses
            .map(|data| Witnesses::resolve(Some(data)).ok_or(PLAYED_WITNESSES))
            .transpose()?;
        let cases = doc
            .cases
            .into_iter()
            .map(|declared| declared.resolved(&doc.operations))
            .collect::<Option<Vec<Case<Borrowed>>>>()
            .ok_or(DocumentFault::CaseOperation)?
            .into_iter()
            .map(|case| case.inherited(shared_witnesses.as_ref(), &declarations, &by_provider))
            .collect::<Result<Vec<Case<Borrowed>>, DocumentFault>>()?;
        Ok(Self {
            format: doc.format,
            engine_api: doc.engine_api,
            observation_schema: doc.observation_schema,
            lock: doc.lock,
            operations: doc.operations,
            cases,
        })
    }
}

fn fixture_pairs(
    pairs: Vec<FixturePair>,
) -> Result<BTreeMap<InputProvider, FixturePair>, DocumentFault> {
    pairs
        .into_iter()
        .try_fold(BTreeMap::new(), admit_pair)
        .ok_or(DocumentFault::ProviderFixture)
}

fn admit_pair(
    mut by_provider: BTreeMap<InputProvider, FixturePair>,
    pair: FixturePair,
) -> Option<BTreeMap<InputProvider, FixturePair>> {
    if pair.is_valid() && by_provider.insert(pair.provider, pair).is_none() {
        Some(by_provider)
    } else {
        None
    }
}

enum PacketRoles {
    Empty,
    Sender,
    Audio,
    Both,
}

impl PacketRoles {
    fn admitting(self, packet: &NativePacket) -> Option<Self> {
        if packet.is_valid() {
            self.admitting_valid(packet)
        } else {
            None
        }
    }

    const fn admitting_valid(self, packet: &NativePacket) -> Option<Self> {
        match (self, packet) {
            (Self::Empty, NativePacket::Sender(_)) => Some(Self::Sender),
            (Self::Empty, NativePacket::Audio(_)) => Some(Self::Audio),
            (Self::Sender, NativePacket::Audio(_)) | (Self::Audio, NativePacket::Sender(_)) => {
                Some(Self::Both)
            }
            (Self::Sender | Self::Both, NativePacket::Sender(_))
            | (Self::Audio | Self::Both, NativePacket::Audio(_)) => None,
        }
    }
}

fn validate_native_packets(packets: &[NativePacket]) -> Result<(), DocumentFault> {
    match packets
        .iter()
        .try_fold(PacketRoles::Empty, PacketRoles::admitting)
    {
        Some(_) => Ok(()),
        None => Err(DocumentFault::NativePacket),
    }
}

impl Case<Borrowed> {
    fn inherited(
        self,
        shared_witnesses: Option<&Witnesses>,
        declarations: &[NativePacket],
        by_provider: &BTreeMap<InputProvider, FixturePair>,
    ) -> Result<Self, DocumentFault> {
        let native_packet = match self.native_packet {
            Some(declared) => Some(declared),
            None => self.inherited_packet(declarations),
        };
        let played_witnesses = if self.inputs.is_witness_backed() {
            Some(match (self.played_witnesses, shared_witnesses) {
                (None, Some(shared)) => shared.clone(),
                (witnesses, _) => Witnesses::resolve(witnesses).ok_or(PLAYED_WITNESSES)?,
            })
        } else {
            self.played_witnesses
        };
        let fixture = self
            .fixture
            .or_else(|| by_provider.get(&self.inputs).cloned());
        Ok(Self {
            fixture,
            native_packet,
            played_witnesses,
            ..self
        })
    }

    fn inherited_packet(&self, declarations: &[NativePacket]) -> Option<NativePacket> {
        declarations
            .iter()
            .find(|packet| packet.is_applicable_to(self))
            .cloned()
    }
}

#[derive(Debug)]
pub struct IndexSnapshot {
    index: Index,
    sha256: String,
}

impl IndexSnapshot {
    pub fn read(path: &Path) -> Result<Self, IndexFault> {
        let text = std::fs::read_to_string(path).map_err(|_| IndexFault::Missing)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, IndexFault> {
        let index = Index::parse(text)?;
        let sha256 = crate::lock::Sha256::of(text.as_bytes()).to_string();
        Ok(Self { index, sha256 })
    }

    #[must_use]
    pub const fn index(&self) -> &Index {
        &self.index
    }

    #[must_use]
    pub fn into_index(self) -> Index {
        self.index
    }

    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexFault {
    Missing,
    Syntax,
    Schema,
    Empty,
    DuplicateCase(CaseId),
    InvalidCase(CaseId),
    UnknownCase(CaseId),
    DuplicateSelection(CaseId),
}

pub(crate) struct Window {
    pub row: String,
    pub origin: u64,
    pub cuts: std::ops::RangeInclusive<u64>,
}

impl Window {
    pub(crate) fn after(
        case: &Case<Borrowed>,
        origin: u64,
    ) -> Result<Self, super::result::Outcome> {
        let first = origin
            .checked_add(1)
            .filter(|&cut| cut <= case.end.cut_inclusive)
            .ok_or_else(|| super::data_failure(Some(origin), "empty replay window"))?;
        Ok(Self {
            row: case.row.clone(),
            origin,
            cuts: first..=case.end.cut_inclusive,
        })
    }
}

impl Case<Borrowed> {
    #[cfg(test)]
    pub(crate) const fn sender_control(&self) -> Option<&SenderOfferControl> {
        match &self.start {
            Start::ConstructedSenderOffer { control } => Some(control),
            Start::PlayedContinuation { .. }
            | Start::NativeOpportunity { .. }
            | Start::NativeSenderOffer { .. }
            | Start::CacheCut { .. }
            | Start::NativeSeed { .. } => None,
        }
    }

    pub(crate) fn cache_window(&self) -> Result<Window, super::result::Outcome> {
        let Start::CacheCut { frame } = self.start else {
            return Err(super::data_failure(None, "cache window origin"));
        };
        Window::after(self, frame)
    }

    pub(crate) fn ordinary_witness(&self) -> Option<&super::recorded::Witness> {
        if self.expectations.provider == ExpectedProvider::WitnessedRecordCache {
            self.ordinary_witness.as_ref()
        } else {
            None
        }
    }

    pub(crate) fn checked_expectations(
        &self,
        known: &[&str],
    ) -> Result<&Expectations, super::result::Outcome> {
        let mut declared = self
            .expectations
            .fields
            .iter()
            .chain(&self.expectations.outputs);
        match declared.find(|name| !known.contains(&name.as_str())) {
            Some(unknown) => Err(super::data_failure(
                None,
                &format!("declared field {unknown} is unknown to its reader"),
            )),
            None => Ok(&self.expectations),
        }
    }

    pub(crate) fn fixture_pair(&self) -> Result<&FixturePair, super::result::Outcome> {
        self.fixture
            .as_ref()
            .filter(|pair| pair.provider == self.inputs && pair.is_valid())
            .ok_or_else(|| super::data_failure(None, "scoped provider fixture"))
    }

    fn has_consistent_scope(&self) -> bool {
        let owners: BTreeSet<Responsibility> = self.responsibilities.iter().copied().collect();
        owners.len() == self.responsibilities.len()
            && self.is_cut_admitted()
            && super::recorded::Witness::is_valid_for(self)
    }

    const fn is_cut_admitted(&self) -> bool {
        match self.expectations.output_cut {
            None => true,
            Some(cut) => self.is_output_cut(cut),
        }
    }

    const fn is_output_cut(&self, cut: u64) -> bool {
        matches!(self.first_cut(), Some(first) if cut >= first)
            && cut <= self.end.cut_inclusive
            && !self.expectations.outputs.is_empty()
    }

    fn is_start_admitted(&self) -> bool {
        match &self.start {
            Start::NativeOpportunity {
                path,
                sha256,
                video_frame,
                source_start_index,
                source_completion_index,
            } => {
                !path.as_os_str().is_empty()
                    && is_valid_hash(sha256)
                    && video_frame == &self.end.cut_inclusive
                    && source_start_index < source_completion_index
            }
            &Start::PlayedContinuation { seed, frame } => {
                seed < frame
                    && frame < self.end.cut_inclusive
                    && matches!(
                        self.inputs,
                        InputProvider::PlayedShaftSound
                            | InputProvider::PlayedRoomOutputs
                            | InputProvider::PlayedShaftScroll
                            | InputProvider::ShaftPictures
                    )
            }
            &Start::CacheCut { frame } => {
                frame < self.end.cut_inclusive
                    || (frame == self.end.cut_inclusive && self.first_cut() == Some(frame))
            }
            Start::NativeSeed { path, sha256 } => {
                !path.as_os_str().is_empty() && is_valid_hash(sha256)
            }
            Start::NativeSenderOffer { source_id } => matches!(
                self.sender_packet(),
                Ok(packet) if *source_id < packet.windows && packet.row == self.row
            ),
            Start::ConstructedSenderOffer { control } => {
                control.has_cues()
                    && self.row == "constructed-sender-queue"
                    && self.end.cut_inclusive == 0
            }
        }
    }

    pub fn validate(&self, operations: &Operations) -> Result<(), IndexFault> {
        let declared = self
            .expectations
            .fields
            .len()
            .strict_add(self.expectations.outputs.len());
        if self.has_invalid_sources()
            || self.has_invalid_identity(declared)
            || self.has_invalid_scope(operations)
        {
            Err(IndexFault::InvalidCase(self.id.clone()))
        } else {
            Ok(())
        }
    }

    fn has_invalid_sources(&self) -> bool {
        self.inputs.is_witness_backed() != self.played_witnesses.is_some()
            || matches!(self.played_witnesses.as_ref(), Some(data) if !data.is_valid())
            || ((self.fixture.is_some() || self.inputs.is_paired_fixture())
                && self.fixture_pair().is_err())
            || matches!(
                self.native_packet.as_ref(),
                Some(packet) if !packet.is_applicable_to(self) || !packet.is_valid()
            )
            || (self.inputs == InputProvider::NativeFrameInputs
                && self.audio_declaration().is_err())
            || matches!(self.intro_join.as_ref(), Some(join) if !join.is_valid(self))
            || (self.expectations.projection.is_some()
                && self.inputs != InputProvider::NativeSearchInputs)
            || matches!(self.expectations.played.as_ref(), Some(window) if !window.is_for(self.inputs))
    }

    fn has_invalid_identity(&self, declared: usize) -> bool {
        let unique: BTreeSet<&String> = self
            .expectations
            .fields
            .iter()
            .chain(&self.expectations.outputs)
            .collect();
        self.id.as_str().is_empty()
            || self.description.trim().is_empty()
            || self.description.contains(['\r', '\n'])
            || self.row.is_empty()
            || (self.rules.is_empty() && self.inputs != InputProvider::Unavailable)
            || self.profile != "reference"
            || self.responsibilities.is_empty()
            || (declared == 0 && self.inputs != InputProvider::Unavailable)
            || unique.len() != declared
    }

    fn has_invalid_scope(&self, operations: &Operations) -> bool {
        !self.is_start_admitted()
            || !self.has_consistent_scope()
            || !super::borrowed::is_valid(self, operations)
            || self.borrowed.iter().any(Borrowed::is_incomplete)
    }

    #[must_use]
    pub const fn first_cut(&self) -> Option<u64> {
        match self.start {
            Start::CacheCut { frame } => self.cache_first_cut(frame),
            Start::PlayedContinuation { frame, .. } => frame.checked_add(1),
            Start::NativeOpportunity { video_frame, .. } => Some(video_frame),
            Start::NativeSenderOffer { .. } | Start::ConstructedSenderOffer { .. } => {
                Some(self.end.cut_inclusive)
            }
            Start::NativeSeed { .. } => Some(0),
        }
    }

    const fn cache_first_cut(&self, frame: u64) -> Option<u64> {
        if matches!(
            self.inputs,
            InputProvider::FlashbackSegments | InputProvider::IntroMissileInputs
        ) {
            Some(frame)
        } else {
            self.flyby_first_cut(frame)
        }
    }

    const fn flyby_first_cut(&self, frame: u64) -> Option<u64> {
        if matches!(self.inputs, InputProvider::ScopedCeresFlyby) {
            match self.expectations.played {
                Some(PlayedWindow::Flyby { first, .. }) => Some(first),
                _ => None,
            }
        } else {
            frame.checked_add(1)
        }
    }
}

impl Index {
    pub fn read(path: &Path) -> Result<Self, IndexFault> {
        let text = std::fs::read_to_string(path).map_err(|_| IndexFault::Missing)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, IndexFault> {
        let index: Self = toml::from_str(text).map_err(|_| IndexFault::Syntax)?;
        index.validate()?;
        Ok(index)
    }

    pub fn validate(&self) -> Result<(), IndexFault> {
        if self.format != CURRENT_FORMAT
            || self.engine_api != "production-v1"
            || self.observation_schema != "semantic-v1"
        {
            Err(IndexFault::Schema)
        } else {
            validate_cases(&self.cases, &self.operations)
        }
    }

    pub fn select(
        &self,
        ids: &[CaseId],
        rule: Option<&str>,
        kind: Option<CaseKind>,
    ) -> Result<Vec<&Case<Borrowed>>, IndexFault> {
        let cases = &self.cases;
        let unique = ids
            .iter()
            .try_fold(BTreeSet::new(), |set, id| select_id(set, id, cases))?;

        let selected: Vec<&Case<Borrowed>> = self
            .cases
            .iter()
            .filter(|case| unique.is_empty() || unique.contains(&case.id))
            .filter(
                |case| !matches!(rule, Some(wanted) if !case.rules.iter().any(|named| named == wanted)),
            )
            .filter(|case| !matches!(kind, Some(selected) if case.kind != selected))
            .collect();
        if selected.is_empty() {
            Err(IndexFault::Empty)
        } else {
            Ok(selected)
        }
    }
}

fn validate_cases(cases: &[Case<Borrowed>], operations: &Operations) -> Result<(), IndexFault> {
    if cases.is_empty() {
        Err(IndexFault::Empty)
    } else {
        cases
            .iter()
            .try_fold(BTreeSet::new(), |ids, case| {
                admit_case(ids, case, operations)
            })
            .and(Ok(()))
    }
}

fn admit_case(
    mut ids: BTreeSet<CaseId>,
    case: &Case<Borrowed>,
    operations: &Operations,
) -> Result<BTreeSet<CaseId>, IndexFault> {
    if ids.insert(case.id.clone()) {
        case.validate(operations)?;
        Ok(ids)
    } else {
        Err(IndexFault::DuplicateCase(case.id.clone()))
    }
}

fn select_id(
    mut unique: BTreeSet<CaseId>,
    id: &CaseId,
    cases: &[Case<Borrowed>],
) -> Result<BTreeSet<CaseId>, IndexFault> {
    if unique.insert(id.clone()) {
        known_selection(unique, id, cases)
    } else {
        Err(IndexFault::DuplicateSelection(id.clone()))
    }
}

fn known_selection(
    unique: BTreeSet<CaseId>,
    id: &CaseId,
    cases: &[Case<Borrowed>],
) -> Result<BTreeSet<CaseId>, IndexFault> {
    if cases.iter().any(|case| &case.id == id) {
        Ok(unique)
    } else {
        Err(IndexFault::UnknownCase(id.clone()))
    }
}

#[must_use]
pub fn is_valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests;
