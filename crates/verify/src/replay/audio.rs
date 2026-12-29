use super::audio_projection::SemanticObservation;
use super::compare::Observation;
use super::index::{FixtureFile, is_valid_hash};
use data::assets::audio::{CueAliases, cue_name};
use serde::{Deserialize, Serialize};
use sound::frame::{EffectCadence, FrameCadence, TurnCount};
use sound::{
    CueId, EffectClip, EffectOffer, EffectWork, GroupState, MusicWaiting, Request,
    ResidentMusicReply, SongState, SoundGroup, TrackContent,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) mod fixture_cue;
pub(crate) mod room_load;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeAudioArm {
    Control,
    Expiry,
}

impl core::str::FromStr for NativeAudioArm {
    type Err = super::Outcome;

    fn from_str(row: &str) -> Result<Self, Self::Err> {
        match row {
            "native-control" => Ok(Self::Control),
            "native-expire" => Ok(Self::Expiry),
            _ => Err(super::data_failure(None, "native audio capture arm")),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AudioPacket {
    origin: FixtureFile,
    seed_row: String,
    roster_sha256: String,
    roster_files: usize,
    pins: usize,
    cuts: usize,
    publications: usize,
    writer_masks: usize,
    writers: BTreeSet<String>,
    max_inactive_ramps: usize,
    expiry_prefix_end: u64,
    instruments: usize,
    samples: usize,
    resources_sha256: String,
}

impl AudioPacket {
    pub(crate) fn is_valid(&self) -> bool {
        self.origin.is_valid()
            && !self.seed_row.is_empty()
            && is_valid_hash(&self.roster_sha256)
            && is_valid_hash(&self.resources_sha256)
            && self.roster_files > 0
            && self.pins > 0
            && matches!(usize::try_from(self.expiry_prefix_end), Ok(end) if end < self.cuts)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdmissionFault {
    PhysicalGroup,
    FixtureEncoding,
    FixtureSchema,
    CaptureExtent,
    ExpiryIntervention,
    BeyondCapture,
    SourceContract,
    CaptureOrder,
    TurnsPerFrame,
    CutIndex,
    PresentationByte,
    SeedAlias,
}

impl std::fmt::Display for AdmissionFault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PhysicalGroup => "unsupported physical group",
            Self::FixtureEncoding => "native fixture encoding",
            Self::FixtureSchema => "native fixture schema",
            Self::CaptureExtent => "native audio capture extent",
            Self::ExpiryIntervention => "expiry ends before the external repeat-count intervention",
            Self::BeyondCapture => "audio comparison beyond capture",
            Self::SourceContract => "native source provenance or field contract",
            Self::CaptureOrder => "native capture order",
            Self::TurnsPerFrame => "more than two audio turns in a frame",
            Self::CutIndex => "cut index",
            Self::PresentationByte => "unsupported presentation byte",
            Self::SeedAlias => "seed request alias",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProviderFault {
    Admission(AdmissionFault),
    Observation(super::Outcome),
    Pin,
    Missing,
}

#[derive(Clone, Copy, Debug)]
struct Instant {
    numerator: u128,
    denominator: u128,
}

#[derive(Deserialize)]
struct Integer(i8, Vec<u32>);

impl Integer {
    fn value(&self) -> Option<u128> {
        if self.0 < 0 || self.1.len() > 2 {
            None
        } else {
            Some(
                self.1
                    .iter()
                    .rev()
                    .fold(0, |value, &limb| (value << 32) | u128::from(limb)),
            )
        }
    }
}

#[derive(Deserialize)]
struct Fraction {
    numerator: Integer,
    denominator: Integer,
}

impl<'de> Deserialize<'de> for Instant {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fraction = Fraction::deserialize(deserializer)?;
        match (fraction.numerator.value(), fraction.denominator.value()) {
            (Some(numerator), Some(denominator @ 1..)) => Ok(Self {
                numerator,
                denominator,
            }),
            _ => Err(serde::de::Error::custom("captured instant fraction")),
        }
    }
}

impl PartialEq for Instant {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Instant {}

impl PartialOrd for Instant {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Instant {
    fn cmp(&self, other: &Self) -> Ordering {
        let left = self.numerator.saturating_mul(other.denominator);
        let right = other.numerator.saturating_mul(self.denominator);
        left.cmp(&right)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Line {
    Music,
    Group(SoundGroup),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    line: Line,
    #[serde(rename = "byte")]
    _byte: u8,
    at: Instant,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    index: usize,
    at: Instant,
    publications: usize,
    replies: [u8; 4],
    fields: Vec<SemanticObservation>,
    #[serde(rename = "music_waiting")]
    _music_waiting: MusicWaiting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    group: u8,
    byte: u8,
    at: Instant,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Alias {
    group: u8,
    byte: u8,
    #[serde(deserialize_with = "fixture_cue::cue")]
    cue: CueId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    name: String,
    size: usize,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriterMask {
    cut: usize,
    field: String,
    writer: String,
}

impl WriterMask {
    fn is_declared(&self, cuts: usize, writers: &BTreeSet<String>) -> bool {
        self.cut < cuts && !self.field.is_empty() && writers.contains(&self.writer)
    }
}

#[derive(Clone, Deserialize)]
pub(crate) struct Seed {
    pub groups: enum_map::EnumMap<SoundGroup, GroupState>,
    pub song: SongState,
    pub reservations: BTreeSet<sound::EffectVoiceId>,
    pub requests: enum_map::EnumMap<SoundGroup, Request>,
    pub resident_music_reply: ResidentMusicReply,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum ReplayExtent {
    ExpiryPrefix,
    Complete,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ObservedGraph {
    #[serde(deserialize_with = "effect_clips")]
    pub effects: BTreeMap<CueId, EffectClip>,
    pub tracks: Vec<TrackContent>,
}

fn effect_clips<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<CueId, EffectClip>, D::Error> {
    let clips = BTreeMap::<fixture_cue::Cue, EffectClip>::deserialize(deserializer)?;
    Ok(clips
        .into_iter()
        .map(|(fixture_cue::Cue(cue), clip)| (cue, clip))
        .collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    seed: Seed,
    content: ObservedGraph,
    inputs: Vec<Presentation>,
    publications: Vec<Publication>,
    initial_replies: [u8; 4],
    cuts: Vec<Cut>,
    extent: ReplayExtent,
    aliases: Vec<Alias>,
    source_writer_masks: usize,
    masks: Vec<WriterMask>,
    inactive_ramp_observations: usize,
    pins: Vec<Pin>,
    roster_sha256: String,
    roster_files: usize,
    timbres: usize,
}

pub(crate) struct Frame {
    pub work: Vec<EffectWork>,
    pub cadence: FrameCadence,
}

pub(crate) struct TimedCut<T> {
    pub(crate) number: u64,
    pub(crate) value: T,
}

#[derive(Clone)]
struct PresentedWrite {
    group: SoundGroup,
    byte: u8,
    at: Instant,
}

impl PresentedWrite {
    fn read(input: &Presentation) -> Result<Self, ProviderFault> {
        Ok(Self {
            group: group(input.group)?,
            byte: input.byte,
            at: input.at,
        })
    }
}

pub(crate) struct InputTape {
    pub seed: Seed,
    pub content: ObservedGraph,
    pub initial_replies: [u8; 4],
    aliases: Vec<Alias>,
    pub frames: Vec<TimedCut<Frame>>,
}

pub(crate) struct ExpectedCut {
    pub fields: Vec<Observation>,
    pub semantic_count: usize,
    pub replies: usize,
}

pub(crate) struct ExpectedTape {
    pub cuts: Vec<TimedCut<ExpectedCut>>,
}

pub(crate) const fn group(value: u8) -> Result<SoundGroup, ProviderFault> {
    match value {
        1 => Ok(SoundGroup::Action),
        2 => Ok(SoundGroup::Ambient),
        3 => Ok(SoundGroup::Contact),
        _ => Err(ProviderFault::Admission(AdmissionFault::PhysicalGroup)),
    }
}

const fn slot(group: SoundGroup) -> usize {
    match group {
        SoundGroup::Action => 1,
        SoundGroup::Ambient => 2,
        SoundGroup::Contact => 3,
    }
}

fn encode(aliases: &[Alias], line: SoundGroup, request: Request) -> Option<u8> {
    match request {
        Request::Absent => Some(0),
        Request::Cue(cue) => aliases
            .iter()
            .find(|alias| alias.cue == cue && group(alias.group).ok() == Some(line))
            .map(|alias| alias.byte),
    }
}

fn is_alias_match(aliases: &CueAliases, observed: &[Alias]) -> bool {
    aliases.len() == observed.len()
        && observed
            .iter()
            .map(|alias| cue_name(alias.cue))
            .collect::<BTreeSet<&str>>()
            .len()
            == aliases.len()
        && observed.iter().all(|expected| matches!(aliases.get(cue_name(expected.cue)),
                Some(actual) if group(expected.group).ok() == Some(actual.group) && expected.byte == actual.byte))
}

fn read(path: &Path, hash: &str) -> Result<Fixture, ProviderFault> {
    let bytes = std::fs::read(path).map_err(|_| ProviderFault::Missing)?;
    if crate::lock::Sha256::try_from(hash).ok() == Some(crate::lock::Sha256::of(&bytes)) {
        Ok(())
    } else {
        Err(ProviderFault::Pin)
    }?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| ProviderFault::Admission(AdmissionFault::FixtureEncoding))?;
    let fixture: Fixture = toml::from_str(text)
        .map_err(|_| ProviderFault::Admission(AdmissionFault::FixtureSchema))?;
    if fixture
        .cuts
        .iter()
        .flat_map(|cut| &cut.fields)
        .any(|field| !field.has_declared_value())
    {
        Err(ProviderFault::Admission(AdmissionFault::FixtureSchema))
    } else {
        Ok(fixture)
    }
}

pub(crate) struct ReplayContract<'a> {
    pub(crate) packet: &'a AudioPacket,
    pub(crate) arm: NativeAudioArm,
}

pub(crate) struct ReplayTapes {
    pub(crate) inputs: InputTape,
    pub(crate) expected: ExpectedTape,
}

pub(crate) fn load(
    path: &Path,
    hash: &str,
    end: u64,
    ReplayContract { packet, arm }: ReplayContract<'_>,
) -> Result<ReplayTapes, ProviderFault> {
    let fixture = read(path, hash)?;
    validate_extent(arm, fixture.extent, end, packet)?;
    validate_provenance(&fixture, packet)?;
    validate_order(&fixture)?;
    let writes = fixture
        .inputs
        .iter()
        .map(PresentedWrite::read)
        .collect::<Result<Vec<PresentedWrite>, ProviderFault>>()?;
    let frames = frames(&fixture, &writes, end)?;
    let expected = expected(&fixture, &writes, end)?;
    Ok(ReplayTapes {
        inputs: InputTape {
            seed: fixture.seed,
            content: fixture.content,
            initial_replies: fixture.initial_replies,
            aliases: fixture.aliases,
            frames,
        },
        expected,
    })
}

fn validate_extent(
    arm: NativeAudioArm,
    extent: ReplayExtent,
    end: u64,
    packet: &AudioPacket,
) -> Result<(), ProviderFault> {
    let declared_extent = match arm {
        NativeAudioArm::Control => ReplayExtent::Complete,
        NativeAudioArm::Expiry => ReplayExtent::ExpiryPrefix,
    };
    if extent == declared_extent {
        Ok(())
    } else {
        Err(ProviderFault::Admission(AdmissionFault::CaptureExtent))
    }?;
    if arm == NativeAudioArm::Expiry && end > packet.expiry_prefix_end {
        Err(ProviderFault::Admission(AdmissionFault::ExpiryIntervention))
    } else {
        Ok(())
    }?;
    if matches!(usize::try_from(end), Ok(limit) if limit < packet.cuts) {
        Ok(())
    } else {
        Err(ProviderFault::Admission(AdmissionFault::BeyondCapture))
    }
}

fn validate_provenance(fixture: &Fixture, packet: &AudioPacket) -> Result<(), ProviderFault> {
    if fixture.source_writer_masks != packet.writer_masks
        || fixture.masks.len() != packet.writer_masks
        || fixture
            .masks
            .iter()
            .any(|mask| !mask.is_declared(fixture.cuts.len(), &packet.writers))
        || fixture.pins.len() != packet.pins
        || fixture.roster_files != packet.roster_files
        || fixture.roster_sha256 != packet.roster_sha256
        || fixture
            .pins
            .iter()
            .any(|pin| pin.name.is_empty() || pin.size == 0 || !is_valid_hash(&pin.sha256))
        || fixture.cuts.len() != packet.cuts
        || fixture.publications.len() != packet.publications
        || fixture
            .cuts
            .iter()
            .enumerate()
            .any(|(index, cut)| cut.index != index || cut.fields.is_empty())
        || fixture.inactive_ramp_observations > packet.max_inactive_ramps
        || fixture.timbres == 0
        || !fixture.seed.reservations.is_empty()
    {
        Err(ProviderFault::Admission(AdmissionFault::SourceContract))
    } else {
        Ok(())
    }
}

fn validate_order(fixture: &Fixture) -> Result<(), ProviderFault> {
    let ordered = |at: &[Instant]| at.is_sorted();
    let cuts: Vec<Instant> = fixture.cuts.iter().map(|cut| cut.at).collect();
    let publications: Vec<Instant> = fixture.publications.iter().map(|at| at.at).collect();
    let inputs: Vec<Instant> = fixture.inputs.iter().map(|input| input.at).collect();
    if !ordered(&cuts)
        || !ordered(&publications)
        || !ordered(&inputs)
        || !has_publication_prefixes(fixture)
    {
        Err(ProviderFault::Admission(AdmissionFault::CaptureOrder))
    } else {
        Ok(())
    }
}

fn has_publication_prefixes(fixture: &Fixture) -> bool {
    fixture
        .cuts
        .iter()
        .all(|cut| publications_through(fixture, cut.at) == cut.publications)
}

fn publications_through(fixture: &Fixture, at: Instant) -> usize {
    fixture
        .publications
        .iter()
        .filter(|publication| publication.at <= at)
        .count()
}

fn is_within_cut(cuts: &[Cut], index: usize, at: Instant) -> bool {
    let previous = index.checked_sub(1).and_then(|previous| cuts.get(previous));
    matches!(cuts.get(index), Some(cut) if at <= cut.at)
        && !matches!(previous, Some(preceding) if at <= preceding.at)
}

fn turns(count: usize) -> Result<TurnCount, ProviderFault> {
    u8::try_from(count)
        .ok()
        .and_then(TurnCount::new)
        .ok_or(ProviderFault::Admission(AdmissionFault::TurnsPerFrame))
}

fn frames(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    end: u64,
) -> Result<Vec<TimedCut<Frame>>, ProviderFault> {
    let signals = FrameSignals {
        effects: published_at(fixture, Line::Group(SoundGroup::Contact)),
        music: published_at(fixture, Line::Music),
        writes: writes.to_vec(),
    };
    fixture
        .cuts
        .iter()
        .enumerate()
        .map_while(|(index, cut)| frame_cut(index, cut, end).transpose())
        .scan(
            enum_map::EnumMap::<SoundGroup, u8>::default(),
            |bytes, numbered| Some(numbered.and_then(|cut| signals.frame(fixture, cut, bytes))),
        )
        .collect()
}

fn published_at(fixture: &Fixture, line: Line) -> Vec<Instant> {
    fixture
        .publications
        .iter()
        .filter(|publication| publication.line == line)
        .map(|publication| publication.at)
        .collect()
}

struct FrameCut {
    index: usize,
    number: u64,
}

fn frame_cut(index: usize, cut: &Cut, end: u64) -> Result<Option<FrameCut>, ProviderFault> {
    let number =
        u64::try_from(cut.index).map_err(|_| ProviderFault::Admission(AdmissionFault::CutIndex))?;
    if number > end {
        Ok(None)
    } else {
        Ok(Some(FrameCut { index, number }))
    }
}

struct FrameSignals {
    effects: Vec<Instant>,
    music: Vec<Instant>,
    writes: Vec<PresentedWrite>,
}

impl FrameSignals {
    fn frame(
        &self,
        fixture: &Fixture,
        FrameCut { index, number }: FrameCut,
        presented: &mut enum_map::EnumMap<SoundGroup, u8>,
    ) -> Result<TimedCut<Frame>, ProviderFault> {
        let FrameWork { offers, service } = frame_work(fixture, &self.writes, index, presented)?;
        let effects = within_cut(&fixture.cuts, index, &self.effects);
        let before = earlier_turns(&effects, service);
        let after = effects.len().saturating_sub(before);
        Ok(TimedCut {
            number,
            value: Frame {
                work: offers,
                cadence: FrameCadence {
                    effects: EffectCadence::AroundService {
                        before: turns(before)?,
                        after: turns(after)?,
                    },
                    music: turns(within_cut(&fixture.cuts, index, &self.music).len())?,
                },
            },
        })
    }
}

struct FrameWork {
    offers: Vec<EffectWork>,
    service: Option<Instant>,
}

fn frame_work(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    index: usize,
    presented: &mut enum_map::EnumMap<SoundGroup, u8>,
) -> Result<FrameWork, ProviderFault> {
    let in_cut = |write: &&PresentedWrite| is_within_cut(&fixture.cuts, index, write.at);
    let service = writes.iter().find(in_cut).map(|write| write.at);
    let offers = writes
        .iter()
        .filter(in_cut)
        .filter_map(|write| presented_offer(&fixture.aliases, write, presented))
        .collect::<Result<Vec<EffectWork>, ProviderFault>>()?;
    Ok(FrameWork { offers, service })
}

fn presented_offer(
    aliases: &[Alias],
    &PresentedWrite {
        group: line, byte, ..
    }: &PresentedWrite,
    presented: &mut enum_map::EnumMap<SoundGroup, u8>,
) -> Option<Result<EffectWork, ProviderFault>> {
    let prior = std::mem::replace(&mut presented[line], byte);
    if byte != 0 && byte != prior {
        Some(
            presented_cue(aliases, line, byte)
                .map(|cue| EffectWork::Offer(EffectOffer::usual(cue))),
        )
    } else {
        None
    }
}

fn presented_cue(aliases: &[Alias], line: SoundGroup, byte: u8) -> Result<CueId, ProviderFault> {
    aliases
        .iter()
        .find(|alias| group(alias.group).ok() == Some(line) && alias.byte == byte)
        .map(|alias| alias.cue)
        .ok_or(ProviderFault::Admission(AdmissionFault::PresentationByte))
}

fn earlier_turns(effects: &[Instant], service: Option<Instant>) -> usize {
    match service {
        Some(current) => effects.iter().filter(|&&at| at < current).count(),
        None => effects.len(),
    }
}

fn within_cut(cuts: &[Cut], index: usize, times: &[Instant]) -> Vec<Instant> {
    times
        .iter()
        .copied()
        .filter(|&at| is_within_cut(cuts, index, at))
        .collect()
}

fn expected(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    end: u64,
) -> Result<ExpectedTape, ProviderFault> {
    let cuts = fixture
        .cuts
        .iter()
        .map_while(|cut| expected_timed(fixture, writes, end, cut).transpose())
        .collect::<Result<Vec<TimedCut<ExpectedCut>>, ProviderFault>>()?;
    Ok(ExpectedTape { cuts })
}

fn expected_timed(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    end: u64,
    cut: &Cut,
) -> Result<Option<TimedCut<ExpectedCut>>, ProviderFault> {
    let number =
        u64::try_from(cut.index).map_err(|_| ProviderFault::Admission(AdmissionFault::CutIndex))?;
    if number > end {
        Ok(None)
    } else {
        Ok(Some(TimedCut {
            number,
            value: expected_cut(fixture, writes, cut)?,
        }))
    }
}

fn projected_audio_observations(
    samples: &[SemanticObservation],
) -> Result<Vec<Observation>, super::Outcome> {
    samples.iter().map(SemanticObservation::observe).collect()
}

fn expected_cut(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    cut: &Cut,
) -> Result<ExpectedCut, ProviderFault> {
    let semantic = projected_audio_observations(&cut.fields).map_err(ProviderFault::Observation)?;
    let semantic_count = semantic.len();
    let lines = SoundGroup::IN_TURN_ORDER
        .into_iter()
        .map(|line| LineFields::read(fixture, writes, cut, line))
        .collect::<Result<Vec<LineFields>, ProviderFault>>()?;
    let replies = lines
        .iter()
        .filter(|line| line.reply.is_some())
        .fold(1_usize, |count, _| count.saturating_add(1));
    let fields = semantic
        .into_iter()
        .chain([Observation::quantity(
            "audio.reply0",
            i64::from(cut_reply(cut, 0)),
        )])
        .chain(lines.into_iter().flat_map(LineFields::observations))
        .collect();
    Ok(ExpectedCut {
        fields,
        semantic_count,
        replies,
    })
}

fn published(fixture: &Fixture, at: Instant, line: Line) -> usize {
    fixture
        .publications
        .iter()
        .filter(|publication| publication.line == line && publication.at <= at)
        .count()
}

fn cut_reply(cut: &Cut, index: usize) -> u8 {
    match cut.replies.get(index) {
        Some(&reply) => reply,
        None => 0,
    }
}

struct LineFields {
    reply: Option<Observation>,
    request: Observation,
}

impl LineFields {
    fn read(
        fixture: &Fixture,
        writes: &[PresentedWrite],
        cut: &Cut,
        line: SoundGroup,
    ) -> Result<Self, ProviderFault> {
        let index = slot(line);
        let complete = published(fixture, cut.at, Line::Group(SoundGroup::Contact));
        let reply = if published(fixture, cut.at, Line::Group(line)) == complete {
            Some(Observation::quantity(
                format!("audio.reply{index}"),
                i64::from(cut_reply(cut, index)),
            ))
        } else {
            None
        };
        let written = request_byte(fixture, writes, cut.at, line)?;
        Ok(Self {
            reply,
            request: Observation::quantity(format!("audio.request{index}"), i64::from(written)),
        })
    }

    fn observations(self) -> Vec<Observation> {
        self.reply.into_iter().chain([self.request]).collect()
    }
}

fn request_byte(
    fixture: &Fixture,
    writes: &[PresentedWrite],
    cut: Instant,
    line: SoundGroup,
) -> Result<u8, ProviderFault> {
    match writes
        .iter()
        .rfind(|write| write.group == line && write.at <= cut)
    {
        Some(write) => Ok(write.byte),
        None => encode(&fixture.aliases, line, fixture.seed.requests[line])
            .ok_or(ProviderFault::Admission(AdmissionFault::SeedAlias)),
    }
}

pub(crate) fn advance(
    production: &mut game::production::Production,
    tape: &InputTape,
    cut: u64,
) -> Result<game::production::ProductionOutputs, super::Outcome> {
    let frame = tape
        .frames
        .iter()
        .find(|frame| frame.number == cut)
        .map(|frame| &frame.value)
        .ok_or_else(|| super::data_failure(Some(cut), "borrowed audio frame"))?;
    production
        .advance(
            game::production::AudioFrame {
                work: &frame.work,
                cadence: frame.cadence,
            }
            .into(),
        )
        .map_err(|fault| super::production_failure(cut, fault))
}

pub(crate) fn actual(
    production: &game::production::Production,
    aliases: &CueAliases,
) -> Result<Vec<Observation>, super::Outcome> {
    let state = production
        .transport()
        .ok_or_else(|| super::data_failure(None, "audio state scope"))?;
    let mut fields = projected_audio_observations(&super::audio_projection::project(state))?;
    fields.push(Observation::quantity(
        "audio.reply0",
        i64::from(state.music_reply.original_byte),
    ));
    for line in SoundGroup::IN_TURN_ORDER {
        let index = slot(line);
        let byte = |request| {
            match request {
                Request::Absent => Some(0),
                Request::Cue(cue) => aliases
                    .get(cue_name(cue))
                    .filter(|alias| alias.group == line)
                    .map(|alias| alias.byte),
            }
            .map(i64::from)
            .ok_or_else(|| super::data_failure(None, "physical cue alias"))
        };
        fields.push(Observation::quantity(
            format!("audio.reply{index}"),
            byte(state.groups[line].reply)?,
        ));
        fields.push(Observation::quantity(
            format!("audio.request{index}"),
            byte(state.sender.request_lines[line])?,
        ));
    }
    Ok(fields)
}

#[cfg(test)]
mod import_witness;

#[cfg(test)]
mod tests;
