use std::collections::VecDeque;
use std::num::NonZeroU8;
use std::path::Path;

use game::production::{
    AdvanceInput, Production, ProductionContent, ProductionOutputs, ProductionRules,
    ProductionSeed, audio,
};
use serde::{Deserialize, Serialize};
use sound::frame::{EffectCadence, FrameCadence, TurnCount};
use sound::{
    CueId, CueQueue, DemoPlayback, ExplosionSuppression, GroupState, Loudness, OfferCurrent,
    OfferPermission, Playback, QueueAllowance, ReleaseMemory, Request, ResidentMusicReply,
    SenderProgress, SenderState, SongMix, SongState, SoundGroup, Sounds, State,
};

use super::compare::Observation;
use super::index::{Case, FixtureFile, SenderOfferControl, Start, valid_hash};
use super::readers::{ActualReader, AdmittedCase, ExpectedReader, InputReader};
use super::result::Outcome;
use super::{Sources, data_failure, production_failure};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SenderPacket {
    pub(crate) row: String,
    capture_sha256: String,
    pub(crate) windows: usize,
    inputs: FixtureFile,
    expected: FixtureFile,
    simultaneous: Vec<OfferOrder>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OfferOrder {
    cut: u64,
    offers: Vec<(SoundGroup, CueId)>,
}

impl SenderPacket {
    pub(crate) fn input_path(&self) -> &str {
        &self.inputs.path
    }

    pub(crate) fn valid(&self) -> bool {
        !self.row.is_empty()
            && valid_hash(&self.capture_sha256)
            && self.windows > 0
            && self.inputs.valid()
            && self.expected.valid()
            && self.inputs.path != self.expected.path
            && self.inputs.sha256 != self.expected.sha256
            && self
                .simultaneous
                .is_sorted_by(|first, second| first.cut < second.cut)
            && self
                .simultaneous
                .iter()
                .all(|order| order.offers.len() >= 2)
    }

    fn cross_group_order(&self, offers: &[NativeOffer]) -> bool {
        self.simultaneous.iter().all(|order| {
            offers
                .iter()
                .filter(|offer| offer.cut == order.cut)
                .map(|offer| (offer.group, offer.cue))
                .eq(order.offers.iter().copied())
        }) && !offers.windows(2).any(|pair| {
            matches!(pair, [first, second] if first.cut == second.cut && first.group != second.group
                && !self.simultaneous.iter().any(|order| order.cut == first.cut))
        })
    }
}

#[derive(Deserialize)]
struct Header {
    schema: u8,
    source_row: String,
    source_ciphertext_sha256: String,
    time_unit: String,
    origin: String,
    scope: String,
}

impl Header {
    fn valid(&self, packet: &SenderPacket) -> bool {
        self.schema == 1
            && self.source_row == packet.row
            && self.source_ciphertext_sha256 == packet.capture_sha256
            && self.time_unit == "CpuMasterTicks"
            && self.origin == "LockedRoomEntry"
            && self.scope == "ScopedSingleOffer"
    }
}

#[derive(Deserialize)]
struct Inputs {
    #[serde(flatten)]
    header: Header,
    offer: Vec<NativeOffer>,
}

#[derive(Deserialize)]
struct Expected {
    #[serde(flatten)]
    header: Header,
    fifo: Vec<Fifo>,
}

#[derive(Deserialize)]
struct NativeOffer {
    source_id: usize,
    cut: u64,
    group: SoundGroup,
    cue: CueId,
    allowance: QueueAllowance,
    #[serde(with = "super::index::Permission")]
    permission: OfferPermission,
    prefetch_master_ticks: u64,
    exec_master_ticks: u64,
    #[serde(rename = "disabled", deserialize_with = "sounds")]
    sounds: Sounds,
    #[serde(deserialize_with = "demo")]
    demo: DemoPlayback,
    #[serde(rename = "exploding", deserialize_with = "explosion")]
    explosion: ExplosionSuppression,
    previous_group_service_id: Option<u64>,
    previous_group_service_end_master_ticks: Option<u64>,
    seed: Seed,
}

fn sounds<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Sounds, D::Error> {
    Ok(if bool::deserialize(value)? {
        Sounds::Disabled
    } else {
        Sounds::Enabled
    })
}

fn demo<'de, D: serde::Deserializer<'de>>(value: D) -> Result<DemoPlayback, D::Error> {
    Ok(if bool::deserialize(value)? {
        DemoPlayback::Active
    } else {
        DemoPlayback::Inactive
    })
}

fn explosion<'de, D: serde::Deserializer<'de>>(value: D) -> Result<ExplosionSuppression, D::Error> {
    Ok(if bool::deserialize(value)? {
        ExplosionSuppression::Active
    } else {
        ExplosionSuppression::Inactive
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Service {
    Pending,
    Idle,
}

impl From<bool> for Service {
    fn from(pending: bool) -> Self {
        if pending { Self::Pending } else { Self::Idle }
    }
}

#[derive(Deserialize, PartialEq)]
enum StartBoundary {
    LockedLoad,
    PrecedingCut,
}

#[derive(Deserialize)]
struct Seed {
    now_master_ticks: u64,
    boundary: StartBoundary,
    cut: Option<u64>,
    service_pending: Service,
    queue: VecDeque<CueId>,
    #[serde(flatten)]
    progress: RecordedProgress,
}

#[derive(Deserialize)]
struct Fifo {
    source_id: usize,
    boundary: String,
    group_service_id: u64,
    master_ticks: u64,
    queue: VecDeque<CueId>,
    #[serde(flatten)]
    progress: RecordedProgress,
}

#[derive(Deserialize)]
struct RecordedProgress {
    progress: ProgressKind,
    progress_cue: Option<CueId>,
    progress_remaining_turns: Option<NonZeroU8>,
}

#[derive(Deserialize)]
enum ProgressKind {
    Ready,
    AwaitCue,
    ClearDelay,
    AwaitClear,
    ResetDelay,
}

impl RecordedProgress {
    fn decode(self) -> Result<SenderProgress, Outcome> {
        use ProgressKind::{AwaitClear, AwaitCue, ClearDelay, Ready, ResetDelay};
        match (
            self.progress,
            self.progress_cue,
            self.progress_remaining_turns,
        ) {
            (Ready, None, None) => Ok(SenderProgress::Ready),
            (AwaitCue, Some(cue), None) => Ok(SenderProgress::AwaitCue(cue)),
            (ClearDelay, None, Some(turns)) => Ok(SenderProgress::ClearDelay(turns)),
            (AwaitClear, None, None) => Ok(SenderProgress::AwaitClear),
            (ResetDelay, None, Some(turns)) => Ok(SenderProgress::ResetDelay(turns)),
            _ => Err(data_failure(None, "sender progress payload")),
        }
    }
}

impl NativeOffer {
    fn permission(&self) -> Result<OfferPermission, Outcome> {
        let permission = if self.sounds == Sounds::Disabled {
            OfferPermission::Disabled
        } else if self.demo == DemoPlayback::Active {
            OfferPermission::Demo
        } else if self.explosion == ExplosionSuppression::Active {
            OfferPermission::Explosion
        } else {
            OfferPermission::Enabled
        };
        if self.permission != permission {
            return Err(data_failure(None, "sender offer suppression priority"));
        }
        Ok(permission)
    }

    fn valid_seed(&self) -> bool {
        let seed = &self.seed;
        let at_cut = match seed.boundary {
            StartBoundary::LockedLoad => {
                self.source_id == 0
                    && seed.now_master_ticks == 0
                    && self.cut == 0
                    && seed.cut.is_none()
            }
            StartBoundary::PrecedingCut => {
                self.source_id != 0 && seed.cut.and_then(|cut| cut.checked_add(1)) == Some(self.cut)
            }
        };
        at_cut
            && seed.service_pending == Service::Idle
            && seed.now_master_ticks < self.prefetch_master_ticks
            && self.prefetch_master_ticks.checked_add(2) == Some(self.exec_master_ticks)
    }

    fn valid_bracket(&self, after: &Fifo) -> bool {
        let prior_service = match (
            self.previous_group_service_id,
            self.previous_group_service_end_master_ticks,
        ) {
            (Some(id), Some(time)) => {
                id < after.group_service_id && time <= self.seed.now_master_ticks
            }
            (None, None) => true,
            _ => false,
        };
        self.valid_seed()
            && prior_service
            && self.exec_master_ticks < after.master_ticks
            && after.boundary == "NextSelectedGroupServiceEntry"
    }
}

struct Window {
    seed: SenderState,
    group: SoundGroup,
    offers: Vec<sound::Offer>,
    expected: Vec<Observation>,
}

pub(crate) const fn offers_only() -> FrameCadence {
    FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ZERO),
        music: TurnCount::ZERO,
    }
}

const fn parts(group: SoundGroup) -> usize {
    match group {
        SoundGroup::Action | SoundGroup::Ambient => 1,
        SoundGroup::Contact => 2,
    }
}

pub(crate) fn silent_transport(group: SoundGroup, sender: SenderState) -> State {
    let reply = ResidentMusicReply {
        identity: "silent".to_owned(),
        original_byte: 0,
    };
    let mut sender = Some(sender);
    State {
        senders: enum_map::EnumMap::from_fn(|line| {
            let Some(sender) = sender.take_if(|_| line == group) else {
                return SenderState {
                    queue: CueQueue::default(),
                    progress: SenderProgress::Ready,
                };
            };
            sender
        }),
        request_lines: enum_map::EnumMap::from_fn(|_| Request::Absent),
        groups: enum_map::EnumMap::from_fn(|line| GroupState {
            history: Vec::from_iter(std::iter::repeat_n(ReleaseMemory::Inactive, parts(line))),
            handled: Request::Absent,
            staged: Request::Absent,
            reply: Request::Absent,
            playback: Playback::Empty,
        }),
        song: SongState {
            tracks: Vec::new(),
            mix: SongMix {
                master: Loudness(0),
                percussion: 0,
                echo_voices: std::collections::BTreeSet::new(),
                echo_left: 0,
                echo_right: 0,
                echo_delay: 0,
                feedback: 0,
                filter: 0,
                echo_enabled: sound::EchoWrites::Disabled,
            },
        },
        music_reply: reply.clone(),
        resident_music_reply: reply,
        reservations: std::collections::BTreeSet::new(),
    }
}

#[derive(Clone, Copy)]
enum ReplayCut {
    SingleOffer,
    UninterruptedContact,
}

#[derive(Clone, Copy)]
struct NativeCut {
    source_id: usize,
    cut: u64,
    scope: ReplayCut,
}

fn native_records(
    path: &Path,
    packet: &SenderPacket,
    selected: NativeCut,
) -> Result<(NativeOffer, Fifo), Outcome> {
    let NativeCut {
        source_id,
        cut,
        scope,
    } = selected;
    let inputs: Inputs = packet.inputs.read(path)?;
    let expected: Expected = packet.expected.read(path)?;
    if !inputs.header.valid(packet)
        || !expected.header.valid(packet)
        || inputs.offer.len() != packet.windows
        || expected.fifo.len() != packet.windows
        || inputs.offer.windows(2).any(|pair| {
            matches!(pair, [first, second] if first.exec_master_ticks >= second.exec_master_ticks || first.cut > second.cut)
        })
        || !inputs.offer.iter().zip(&expected.fifo).enumerate().all(|(id, (offer, fifo))| {
            id == offer.source_id && id == fifo.source_id && offer.valid_bracket(fifo)
        })
        || !packet.cross_group_order(&inputs.offer)
    {
        return Err(data_failure(None, "sender offer source order or bracket"));
    }
    if matches!(scope, ReplayCut::UninterruptedContact) {
        let (offer, fifo) = inputs
            .offer
            .get(source_id)
            .zip(expected.fifo.get(source_id))
            .ok_or_else(|| data_failure(Some(cut), "native Contact offer bracket"))?;
        if offer.group != SoundGroup::Contact
            || inputs.offer.iter().any(|later| {
                later.group == SoundGroup::Contact
                    && later.exec_master_ticks > offer.exec_master_ticks
                    && later.prefetch_master_ticks < fifo.master_ticks
            })
        {
            return Err(data_failure(
                Some(cut),
                "intervening Contact offer before FIFO observation",
            ));
        }
    }
    inputs
        .offer
        .into_iter()
        .zip(expected.fifo)
        .nth(source_id)
        .filter(|(offer, _)| offer.cut == cut)
        .ok_or_else(|| data_failure(Some(cut), "sender offer source identity"))
}

fn native(
    path: &Path,
    packet: &SenderPacket,
    source_id: usize,
    cut: u64,
) -> Result<Window, Outcome> {
    let (offer, fifo) = native_records(
        path,
        packet,
        NativeCut {
            source_id,
            cut,
            scope: ReplayCut::SingleOffer,
        },
    )?;
    let request = sound::Offer {
        cue: offer.cue,
        allowance: offer.allowance,
        permission: offer.permission()?,
    };
    Ok(Window {
        group: offer.group,
        offers: Vec::from([request]),
        seed: offer.seed.decode(cut)?,
        expected: observations(&fifo.queue, &fifo.progress.decode()?),
    })
}

impl Seed {
    fn decode(self, cut: u64) -> Result<SenderState, Outcome> {
        Ok(SenderState {
            queue: CueQueue::try_from(self.queue)
                .map_err(|_| data_failure(Some(cut), "sender seed queue length"))?,
            progress: self.progress.decode()?,
        })
    }
}

pub(crate) struct ContactIngress {
    pub seed: SenderState,
    pub source_id: usize,
    pub current: sound::OfferCurrent,
}

pub(crate) fn contact_ingress(
    path: &Path,
    packet: &SenderPacket,
    cut: u64,
    seed_master_ticks: u64,
) -> Result<ContactIngress, Outcome> {
    let inputs: Inputs = packet.inputs.read(path)?;
    if !inputs.header.valid(packet) || inputs.offer.len() != packet.windows {
        return Err(data_failure(None, "native Contact ingress header"));
    }
    let mut matching = inputs.offer.into_iter().enumerate().filter(|(_, offer)| {
        offer.group == SoundGroup::Contact
            && offer.cut == cut
            && offer.seed.now_master_ticks == seed_master_ticks
    });
    let (Some((id, offer)), None) = (matching.next(), matching.next()) else {
        return Err(data_failure(Some(cut), "native Contact ingress identity"));
    };
    if id != offer.source_id
        || offer.seed.boundary != StartBoundary::PrecedingCut
        || !offer.valid_seed()
    {
        return Err(data_failure(Some(cut), "native Contact ingress bracket"));
    }
    offer.permission()?;
    let current = OfferCurrent {
        sounds: offer.sounds,
        demo: offer.demo,
        power_bomb: offer.explosion,
    };
    Ok(ContactIngress {
        seed: offer.seed.decode(cut)?,
        source_id: offer.source_id,
        current,
    })
}

pub(crate) struct ContactFifo {
    pub ingress_prefetch: u64,
    pub service_master_ticks: u64,
    pub queue: VecDeque<CueId>,
    pub progress: SenderProgress,
}

pub(crate) fn contact_fifo(
    path: &Path,
    packet: &SenderPacket,
    source_id: usize,
    cut: u64,
) -> Result<ContactFifo, Outcome> {
    let (offer, fifo) = native_records(
        path,
        packet,
        NativeCut {
            source_id,
            cut,
            scope: ReplayCut::UninterruptedContact,
        },
    )?;
    Ok(ContactFifo {
        ingress_prefetch: offer.prefetch_master_ticks,
        service_master_ticks: fifo.master_ticks,
        queue: fifo.queue,
        progress: fifo.progress.decode()?,
    })
}

fn constructed(control: &SenderOfferControl) -> Window {
    Window {
        seed: SenderState {
            queue: control.seed.clone(),
            progress: SenderProgress::Ready,
        },
        group: control.group,
        offers: control
            .cues
            .iter()
            .map(|&cue| sound::Offer {
                cue,
                allowance: control.allowance,
                permission: control.permission,
            })
            .collect(),
        expected: observations(control.expected.cues(), &SenderProgress::Ready),
    }
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let cut = case.end.cut_inclusive;
    let Window {
        seed,
        group,
        offers,
        expected,
    } = match case.start {
        Start::NativeSenderOffer { source_id } => {
            native(&sources.native, case.sender_packet()?, source_id, cut)?
        }
        Start::ConstructedSenderOffer { ref control } => constructed(control),
        Start::NativeOpportunity { .. }
        | Start::NativeRecord { .. }
        | Start::PlayedContinuation { .. }
        | Start::CacheCut { .. }
        | Start::NativeSeed { .. } => {
            return Err(data_failure(Some(cut), "sender offer start contract"));
        }
    };
    let content = ProductionContent::Audio(Box::new(audio::Content::silent()));
    let rules = ProductionRules::Audio;
    let production = Production::admit(
        ProductionSeed::Audio(Box::new(silent_transport(group, seed))),
        content.clone(),
        rules.clone(),
    )
    .map_err(|_| data_failure(Some(cut), "sender offer production admission"))?;
    Ok(AdmittedCase {
        production,
        content,
        rules,
        inputs: InputReader::SenderOffer(offers),
        expected: ExpectedReader::SenderOffer(expected),
        actual: ActualReader::SenderOffer(group),
        schedule: Vec::from([cut]),
    })
}

pub(crate) fn advance(
    production: &mut Production,
    offers: &[sound::Offer],
    cut: u64,
) -> Result<ProductionOutputs, Outcome> {
    production
        .advance(AdvanceInput::Audio {
            offers,
            cadence: offers_only(),
        })
        .map_err(|fault| production_failure(cut, fault))
}

pub(crate) fn actual(
    production: &Production,
    group: SoundGroup,
) -> Result<Vec<Observation>, Outcome> {
    let state = production
        .transport()
        .ok_or_else(|| data_failure(None, "sender offer projection scope"))?;
    let sender = &state.senders[group];
    Ok(observations(sender.queue.cues(), &sender.progress))
}

pub(crate) const fn cue_tag(cue: CueId) -> u8 {
    match cue {
        CueId::Footstep => 0,
        CueId::Spin => 1,
        CueId::EndSpin => 2,
        CueId::Land => 3,
        CueId::Beam => 4,
        CueId::SamusSilence => 5,
        CueId::BackgroundSilence => 6,
        CueId::Door => 7,
        CueId::ShaftExplosion => 8,
    }
}

fn progress_bytes(progress: &SenderProgress) -> Vec<u8> {
    match *progress {
        SenderProgress::Ready => Vec::from([0]),
        SenderProgress::AwaitCue(cue) => Vec::from([1, cue_tag(cue)]),
        SenderProgress::ClearDelay(turns) => Vec::from([2, turns.get()]),
        SenderProgress::AwaitClear => Vec::from([3]),
        SenderProgress::ResetDelay(turns) => Vec::from([4, turns.get()]),
    }
}

pub(crate) fn observations(queue: &VecDeque<CueId>, progress: &SenderProgress) -> Vec<Observation> {
    Vec::from([
        Observation {
            field: "sender.queue".to_owned(),
            bytes: queue.iter().copied().map(cue_tag).collect(),
        },
        Observation {
            field: "sender.progress".to_owned(),
            bytes: progress_bytes(progress),
        },
    ])
}
