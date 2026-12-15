use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::borrowed::{Declaration, Operations};
pub use super::native_packets::NativePacket;
use super::played::witnesses::Witnesses;

pub(super) const CURRENT_FORMAT: u16 = 2;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(transparent)]
pub struct CaseId(#[doc = "Committed witness identity."] pub String);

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
    NativeRecord {
        path: PathBuf,
        sha256: String,
        frame: u64,
    },
    CacheCut {
        frame: u64,
    },
    NativeSeed {
        path: PathBuf,
        sha256: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SenderOfferControl {
    pub(super) group: sound::SoundGroup,
    pub(super) seed: sound::CueQueue,
    pub(super) cues: Vec<sound::CueId>,
    pub(super) allowance: sound::QueueAllowance,
    #[serde(with = "Permission")]
    pub(super) permission: sound::OfferPermission,
    pub(super) expected: sound::CueQueue,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "sound::OfferPermission")]
pub(super) enum Permission {
    Enabled,
    Disabled,
    Demo,
    Explosion,
}

impl SenderOfferControl {
    fn valid(&self) -> bool {
        !self.cues.is_empty()
            && self
                .cues
                .iter()
                .chain(self.seed.cues())
                .chain(self.expected.cues())
                .all(|cue| cue.group() == self.group)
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
    ScopedCeresFightPicture,
    ShaftPictures,
    ScopedGetawayInputs,
    ScopedIntroInputs,
    #[serde(rename = "intro-room-join")]
    IntroRoomJoinInputs,
    #[serde(rename = "flashback-segments")]
    FlashbackInputs,
    #[serde(rename = "cinematic-actor-segments")]
    CinematicActorOpportunities,
    IntroMissileInputs,
    ScopedIntroDeliveryInputs,
    #[serde(rename = "discovery-segments")]
    DiscoveryInputs,
    LandingSiteTiming,
    FlightFinishedFrames,
    StationFinishedFrames,
    DepartureCuts,
    EarlyMapInputs,
    NativeHealthTailInputs,
    ConnectedOrdinaryInputs,
    NativeSearchInputs,
    NativeTouchdownInputs,
    PrecedingCutMovementInputs,
    PrecedingCutCameraInputs,
    PrecedingCutWeaponsContactInputs,
    ScopedShotDrawingInputs,
    PrecedingCutAppearanceInputs,
    ObservedFixedProgressEvents,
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
    NativeEarlyMap,
    NativeHealthTailObservations,
    NativeCompleteMovementWork,
    NativeTouchdownObservations,
    WitnessedRecordCache,
    PinnedRecordCache,
    SenderOfferQueue,
    PinnedShotDrawingObservations,
    NativeDecodedCuts,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeProjection {
    pub directory: String,
    pub sha256: String,
    pub member: String,
}

pub(super) fn fixture_component(name: &str) -> bool {
    Path::new(name).file_name() == Some(std::ffi::OsStr::new(name))
}

pub(super) fn pinned_directory(directory: &str, sha256: &str) -> bool {
    fixture_component(directory) && valid_hash(sha256)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expectations {
    pub provider: ExpectedProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection: Option<NativeProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) played: Option<PlayedWindow>,
    pub fields: Vec<String>,
    pub outputs: Vec<String>,
    #[serde(default)]
    pub output_cut: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum PlayedWindow {
    FightPicture { appends: [DoorAppend; 2] },
    Flyby { first: u64, output_fields: usize },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DoorAppend {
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub claim: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectedPacket {
    pub directory: String,
    pub sha256: String,
    pub row: String,
    pub initial_cut: u64,
    pub first_end: u64,
    pub last_cut: u64,
}

impl ConnectedPacket {
    fn admits(&self, case: &Case) -> bool {
        pinned_directory(&self.directory, &self.sha256)
            && self.row == case.row
            && case.start
                == (Start::CacheCut {
                    frame: self.initial_cut,
                })
            && self.initial_cut < self.first_end
            && (self.first_end..=self.last_cut).contains(&case.end.cut_inclusive)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureFile {
    pub path: String,
    pub sha256: String,
}

impl FixtureFile {
    pub(super) fn valid(&self) -> bool {
        let component = |part: &str| fixture_component(part) && !part.contains('\0');
        matches!(self.path.split_once('/'), Some((directory, name)) if component(directory) && component(name))
            && valid_hash(&self.sha256)
    }

    pub(super) fn read<T: serde::de::DeserializeOwned>(
        &self,
        root: &Path,
    ) -> Result<T, super::result::Outcome> {
        let failure = |reason| super::data_failure(None, &format!("{} {reason}", self.path));
        if !self.valid() {
            return Err(failure("fixture reference"));
        }
        let text =
            std::fs::read_to_string(root.join(&self.path)).map_err(|_| failure("fixture file"))?;
        if crate::lock::Sha256::of(text.as_bytes()).to_string() != self.sha256 {
            return Err(failure("fixture pin"));
        }
        toml::from_str(&text).map_err(|_| failure("fixture schema"))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FixturePair {
    pub provider: InputProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    door_slots: Option<Vec<u8>>,
    pub inputs: FixtureFile,
    pub expected: FixtureFile,
}

impl FixturePair {
    pub(super) fn door_slots(&self) -> Option<&[u8]> {
        self.door_slots.as_deref()
    }

    fn valid(&self) -> bool {
        let revision_valid = if self.provider == InputProvider::EarlyMapInputs {
            matches!(self.repository.as_deref(), Some(revision) if valid_hex(revision, 40))
        } else {
            self.repository.is_none()
        };
        let slots_valid = if self.provider == InputProvider::ScopedShotDrawingInputs {
            matches!(self.door_slots(), Some(slots) if super::shot_drawing::valid_slots(slots))
        } else {
            self.door_slots.is_none()
        };
        self.provider.uses_fixture_pair()
            && slots_valid
            && revision_valid
            && self.inputs.path != self.expected.path
            && self.inputs.sha256 != self.expected.sha256
            && self.inputs.valid()
            && self.expected.valid()
    }
}

impl InputProvider {
    const fn uses_played_witnesses(self) -> bool {
        matches!(
            self,
            Self::PlayedCeresInputs
                | Self::ScopedCeresFlyby
                | Self::ScopedCeresFightPicture
                | Self::ScopedCeresWarning
                | Self::PlayedShaftSound
                | Self::PlayedRoomOutputs
                | Self::ShaftPictures
        )
    }

    const fn uses_fixture_pair(self) -> bool {
        matches!(
            self,
            Self::EarlyMapInputs | Self::NativeTouchdownInputs | Self::ScopedShotDrawingInputs
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Input: Deserialize<'de>"))]
pub struct Case<Input = Borrowed> {
    pub id: CaseId,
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
    pub(super) intro_join: Option<super::intro_sources::Join>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_packet: Option<ConnectedPacket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<FixturePair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_packet: Option<NativePacket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) played_witnesses: Option<Witnesses>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ordinary_witness: Option<super::recorded::Witness>,
    pub expectations: Expectations,
    pub limits: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub qualifications: Vec<String>,
    #[serde(default)]
    pub borrowed: Vec<Input>,
    #[serde(skip)]
    pub(super) operations: Operations,
    #[serde(default)]
    pub checkpoints: Checkpoints,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "bool", into = "bool")]
pub enum Checkpoints {
    #[default]
    Omitted,
    Required,
}

impl From<bool> for Checkpoints {
    fn from(required: bool) -> Self {
        if required {
            Self::Required
        } else {
            Self::Omitted
        }
    }
}

impl From<Checkpoints> for bool {
    fn from(checkpoints: Checkpoints) -> Self {
        checkpoints == Checkpoints::Required
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(try_from = "IndexDocument")]
pub struct Index {
    pub format: u16,
    pub engine_api: String,
    pub observation_schema: String,
    pub lock: PathBuf,
    #[serde(rename = "case")]
    pub cases: Vec<Case>,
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
    #[serde(default)]
    played_witnesses: Option<Witnesses>,
    #[serde(default)]
    native_packet: Option<Vec<NativePacket>>,
    #[serde(default, rename = "borrowed")]
    operations: Operations,
    #[serde(rename = "case")]
    cases: Vec<Case<Declaration>>,
}

fn case(declared: Case<Declaration>, operations: &Operations) -> Option<Case> {
    let Case {
        id,
        kind,
        row,
        start,
        end,
        rules,
        profile,
        responsibilities,
        content,
        inputs,
        intro_join,
        connected_packet,
        fixture,
        native_packet,
        played_witnesses,
        ordinary_witness,
        expectations,
        limits,
        qualifications,
        borrowed,
        operations: _,
        checkpoints,
    } = declared;
    Some(Case {
        id,
        kind,
        row,
        start,
        end,
        rules,
        profile,
        responsibilities,
        content,
        inputs,
        intro_join,
        connected_packet,
        fixture,
        native_packet,
        played_witnesses,
        ordinary_witness,
        expectations,
        limits,
        qualifications,
        borrowed: operations.borrowed(borrowed)?,
        operations: operations.clone(),
        checkpoints,
    })
}

impl TryFrom<IndexDocument> for Index {
    type Error = &'static str;

    fn try_from(doc: IndexDocument) -> Result<Self, Self::Error> {
        let by_provider = fixture_pairs(doc.fixture)?;
        let declarations = doc.native_packet.unwrap_or_default();
        validate_native_packets(&declarations)?;
        let shared_witnesses = doc
            .played_witnesses
            .map(|data| Witnesses::resolve(Some(data)))
            .transpose()?;
        let mut cases = doc
            .cases
            .into_iter()
            .map(|declared| case(declared, &doc.operations))
            .collect::<Option<Vec<_>>>()
            .ok_or("invalid case or borrowed input operation")?;
        for case in &mut cases {
            inherit_requirements(case, shared_witnesses.as_ref(), &declarations, &by_provider)?;
        }
        Ok(Self {
            format: doc.format,
            engine_api: doc.engine_api,
            observation_schema: doc.observation_schema,
            lock: doc.lock,
            cases,
        })
    }
}

fn fixture_pairs(
    pairs: Vec<FixturePair>,
) -> Result<BTreeMap<InputProvider, FixturePair>, &'static str> {
    let mut by_provider = BTreeMap::new();
    for pair in pairs {
        if !pair.valid() || by_provider.insert(pair.provider, pair).is_some() {
            return Err("invalid or duplicate provider fixture");
        }
    }
    Ok(by_provider)
}

fn validate_native_packets(packets: &[NativePacket]) -> Result<(), &'static str> {
    let mut kinds = HashSet::new();
    for packet in packets {
        if !packet.valid() || !kinds.insert(std::mem::discriminant(packet)) {
            return Err("invalid or duplicate native packet");
        }
    }
    Ok(())
}

fn inherit_requirements(
    case: &mut Case,
    shared_witnesses: Option<&Witnesses>,
    declarations: &[NativePacket],
    by_provider: &BTreeMap<InputProvider, FixturePair>,
) -> Result<(), &'static str> {
    if case.inputs.uses_played_witnesses() {
        let declared = case.played_witnesses.take();
        case.played_witnesses = Some(match (declared, shared_witnesses) {
            (None, Some(shared)) => shared.clone(),
            (declared, _) => Witnesses::resolve(declared)?,
        });
    }
    case.native_packet = case.native_packet.take().or_else(|| {
        declarations
            .iter()
            .find(|packet| packet.applies_to(case))
            .cloned()
    });
    case.fixture = case
        .fixture
        .take()
        .or_else(|| by_provider.get(&case.inputs).cloned());
    Ok(())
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

fn scope_valid(case: &Case) -> bool {
    let owners: BTreeSet<_> = case.responsibilities.iter().collect();
    owners.len() == case.responsibilities.len()
        && output_cut_valid(case)
        && super::recorded::Witness::valid_for(case)
        && !matches!(case.connected_packet.as_ref(), Some(packet) if !packet.admits(case))
}

const fn output_cut_valid(case: &Case) -> bool {
    let Some(cut) = case.expectations.output_cut else {
        return true;
    };
    matches!(case.first_cut(), Some(first) if cut >= first)
        && cut <= case.end.cut_inclusive
        && !case.expectations.outputs.is_empty()
}

fn played_window_valid(case: &Case) -> bool {
    match case.expectations.played.as_ref() {
        None => true,
        Some(PlayedWindow::FightPicture { .. }) => {
            case.inputs == InputProvider::ScopedCeresFightPicture
        }
        Some(PlayedWindow::Flyby { .. }) => case.inputs == InputProvider::ScopedCeresFlyby,
    }
}

fn start_valid(case: &Case) -> bool {
    match &case.start {
        Start::NativeOpportunity {
            path,
            sha256,
            video_frame,
            source_start_index,
            source_completion_index,
        } => {
            !path.as_os_str().is_empty()
                && valid_hash(sha256)
                && *video_frame == case.end.cut_inclusive
                && source_start_index < source_completion_index
        }
        Start::PlayedContinuation { seed, frame } => {
            *seed < *frame
                && *frame < case.end.cut_inclusive
                && matches!(
                    case.inputs,
                    InputProvider::PlayedShaftSound
                        | InputProvider::PlayedRoomOutputs
                        | InputProvider::ShaftPictures
                )
        }
        Start::CacheCut { frame } => {
            *frame < case.end.cut_inclusive
                || (*frame == case.end.cut_inclusive && case.first_cut() == Some(*frame))
        }
        Start::NativeRecord {
            path,
            sha256,
            frame,
        } => {
            case.inputs == InputProvider::NativeHealthTailInputs
                && case.health_packet().is_ok()
                && !path.as_os_str().is_empty()
                && valid_hash(sha256)
                && *frame < case.end.cut_inclusive
        }
        Start::NativeSeed { path, sha256 } => !path.as_os_str().is_empty() && valid_hash(sha256),
        Start::NativeSenderOffer { source_id } => matches!(
            case.sender_packet(),
            Ok(packet) if *source_id < packet.windows && packet.row == case.row
        ),
        Start::ConstructedSenderOffer { control } => {
            control.valid() && case.row == "constructed-sender-queue" && case.end.cut_inclusive == 0
        }
    }
}

pub(super) struct Window<'a> {
    pub row: &'a str,
    pub origin: u64,
    pub cuts: std::ops::RangeInclusive<u64>,
}

impl<'a> Window<'a> {
    pub(super) fn after(case: &'a Case, origin: u64) -> Result<Self, super::result::Outcome> {
        let first = origin
            .checked_add(1)
            .filter(|cut| *cut <= case.end.cut_inclusive)
            .ok_or_else(|| super::data_failure(Some(origin), "empty replay window"))?;
        Ok(Self {
            row: &case.row,
            origin,
            cuts: first..=case.end.cut_inclusive,
        })
    }
}

impl Case {
    pub(super) fn cache_window(&self) -> Result<Window<'_>, super::result::Outcome> {
        let Start::CacheCut { frame } = self.start else {
            return Err(super::data_failure(None, "cache window origin"));
        };
        Window::after(self, frame)
    }

    pub(super) fn ordinary_witness(&self) -> Option<&super::recorded::Witness> {
        if self.expectations.provider == ExpectedProvider::WitnessedRecordCache {
            self.ordinary_witness.as_ref()
        } else {
            None
        }
    }

    pub(super) fn declares(
        &self,
        known: &[&str],
        flag: &str,
    ) -> Result<bool, super::result::Outcome> {
        let mut declared = self
            .expectations
            .fields
            .iter()
            .chain(&self.expectations.outputs);
        if let Some(unknown) = declared
            .clone()
            .find(|name| !known.contains(&name.as_str()))
        {
            return Err(super::data_failure(
                None,
                &format!("declared field {unknown} is unknown to its reader"),
            ));
        }
        Ok(declared.any(|name| name == flag))
    }

    pub(super) fn fixture_pair(&self) -> Result<&FixturePair, super::result::Outcome> {
        self.fixture
            .as_ref()
            .filter(|pair| pair.provider == self.inputs && pair.valid())
            .ok_or_else(|| super::data_failure(None, "scoped provider fixture"))
    }

    pub fn validate(&self) -> Result<(), IndexFault> {
        let case = self;
        let observations: Vec<_> = case
            .expectations
            .fields
            .iter()
            .chain(&case.expectations.outputs)
            .collect();
        let unique: BTreeSet<_> = observations.iter().copied().collect();
        if case.inputs.uses_played_witnesses() != case.played_witnesses.is_some()
            || matches!(case.played_witnesses.as_ref(), Some(data) if !data.valid())
        {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        if (case.fixture.is_some() || case.inputs.uses_fixture_pair())
            && case.fixture_pair().is_err()
        {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        if matches!(
            case.native_packet.as_ref(),
            Some(packet) if !packet.applies_to(case) || !packet.valid()
        ) {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        if case.inputs == InputProvider::NativeFrameInputs && case.audio_packet().is_err() {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        if matches!(case.intro_join.as_ref(), Some(join) if !join.valid(case)) {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        if (case.expectations.projection.is_some()
            && case.inputs != InputProvider::NativeSearchInputs)
            || !played_window_valid(case)
            || (case.connected_packet.is_some()
                && case.inputs != InputProvider::ConnectedOrdinaryInputs)
            || case.id.0.is_empty()
            || case.row.is_empty()
            || (case.rules.is_empty() && case.inputs != InputProvider::Unavailable)
            || case.profile != "reference"
            || case.responsibilities.is_empty()
            || (observations.is_empty() && case.inputs != InputProvider::Unavailable)
            || unique.len() != observations.len()
            || !start_valid(case)
            || !scope_valid(case)
            || !super::borrowed::valid(case)
            || case.borrowed.iter().any(|borrowed| {
                borrowed.fields.is_empty()
                    || [&borrowed.dependency, &borrowed.provider, &borrowed.phase]
                        .into_iter()
                        .any(String::is_empty)
            })
        {
            return Err(IndexFault::InvalidCase(case.id.clone()));
        }
        Ok(())
    }

    #[must_use]
    pub const fn first_cut(&self) -> Option<u64> {
        if let Start::CacheCut { frame } = self.start
            && matches!(
                self.inputs,
                InputProvider::FlashbackInputs | InputProvider::IntroMissileInputs
            )
        {
            return Some(frame);
        }
        match self.start {
            Start::CacheCut { .. } if matches!(self.inputs, InputProvider::ScopedCeresFlyby) => {
                match self.expectations.played {
                    Some(PlayedWindow::Flyby { first, .. }) => Some(first),
                    _ => None,
                }
            }
            Start::CacheCut { frame }
            | Start::NativeRecord { frame, .. }
            | Start::PlayedContinuation { frame, .. } => frame.checked_add(1),
            Start::NativeOpportunity { video_frame, .. } => Some(video_frame),
            Start::NativeSenderOffer { .. } | Start::ConstructedSenderOffer { .. } => {
                Some(self.end.cut_inclusive)
            }
            Start::NativeSeed { .. } => Some(0),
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
            return Err(IndexFault::Schema);
        }
        if self.cases.is_empty() {
            return Err(IndexFault::Empty);
        }
        validate_cases(&self.cases)
    }

    pub fn select(
        &self,
        ids: &[CaseId],
        rule: Option<&str>,
        kind: Option<CaseKind>,
    ) -> Result<Vec<&Case>, IndexFault> {
        let mut unique = BTreeSet::new();
        for id in ids {
            validate_selection(id, &mut unique, &self.cases)?;
        }
        let selected: Vec<_> = self
            .cases
            .iter()
            .filter(|case| ids.is_empty() || ids.contains(&case.id))
            .filter(
                |case| !matches!(rule, Some(rule) if !case.rules.iter().any(|named| named == rule)),
            )
            .filter(|case| !matches!(kind, Some(kind) if case.kind != kind))
            .collect();
        if selected.is_empty() {
            Err(IndexFault::Empty)
        } else {
            Ok(selected)
        }
    }
}

fn validate_cases(cases: &[Case]) -> Result<(), IndexFault> {
    let mut ids = BTreeSet::new();
    for case in cases {
        if !ids.insert(&case.id) {
            return Err(IndexFault::DuplicateCase(case.id.clone()));
        }
        case.validate()?;
    }
    Ok(())
}

fn validate_selection<'a>(
    id: &'a CaseId,
    unique: &mut BTreeSet<&'a CaseId>,
    cases: &[Case],
) -> Result<(), IndexFault> {
    if !unique.insert(id) {
        return Err(IndexFault::DuplicateSelection(id.clone()));
    }
    if !cases.iter().any(|case| &case.id == id) {
        return Err(IndexFault::UnknownCase(id.clone()));
    }
    Ok(())
}

#[must_use]
pub fn valid_hash(hash: &str) -> bool {
    valid_hex(hash, 64)
}

fn valid_hex(hash: &str, width: usize) -> bool {
    hash.len() == width
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests;
