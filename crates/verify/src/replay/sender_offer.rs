use std::collections::VecDeque;
use std::num::NonZeroU8;
use std::path::Path;

use game::production::{AudioFrame, Production, ProductionOutputs, audio};
use serde::{Deserialize, Serialize};
use sound::frame::{AudioFrameReport, EffectCadence, FrameCadence, TurnCount};
use sound::{
    CueAllowance, CueId, CueQueue, DemoPlayback, EffectBank, EffectBankRow, EffectOccasion,
    EffectOffer, EffectWork, ExplosionSuppression, GroupState, Loudness, OfferCurrent,
    OfferPermission, Playback, ReleaseMemory, Request, ResidentMusicReply, SenderCheckpoint,
    SenderProgress, SenderState, SongMix, SongState, SoundGroup, Sounds, State,
};

use super::audio::fixture_cue;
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
    #[serde(deserialize_with = "fixture_cue::cue")]
    cue: CueId,
    allowance: CueAllowance,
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
    let disabled = bool::deserialize(value)?;
    Ok(Sounds::from(!disabled))
}

fn demo<'de, D: serde::Deserializer<'de>>(value: D) -> Result<DemoPlayback, D::Error> {
    bool::deserialize(value).map(DemoPlayback::from)
}

fn explosion<'de, D: serde::Deserializer<'de>>(value: D) -> Result<ExplosionSuppression, D::Error> {
    bool::deserialize(value).map(ExplosionSuppression::from)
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
    #[serde(deserialize_with = "fixture_cue::queue")]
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
    #[serde(deserialize_with = "fixture_cue::queue")]
    queue: VecDeque<CueId>,
    #[serde(flatten)]
    progress: RecordedProgress,
}

#[derive(Deserialize)]
struct RecordedProgress {
    progress: ProgressKind,
    #[serde(default, deserialize_with = "fixture_cue::optional")]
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
    const fn current(&self) -> OfferCurrent {
        OfferCurrent {
            sounds: self.sounds,
            demo: self.demo,
            power_bomb: self.explosion,
        }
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
    work: Vec<EffectWork>,
    expected: Vec<Observation>,
    observed_offer: Option<ObservedOffer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObservedOffer {
    cue: CueId,
    allowance: CueAllowance,
    permission: OfferPermission,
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
    let mut checkpoint = SenderCheckpoint::new(OfferCurrent::ENABLED);
    checkpoint.senders[group] = sender;
    State {
        sender: checkpoint,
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
    Ok(Window {
        group: offer.group,
        work: Vec::from([EffectWork::SampledOffer {
            offer: EffectOffer::usual(offer.cue),
            current: offer.current(),
        }]),
        seed: offer.seed.decode(cut)?,
        expected: observations(&fifo.queue, &fifo.progress.decode()?),
        observed_offer: Some(ObservedOffer {
            cue: offer.cue,
            allowance: offer.allowance,
            permission: offer.permission,
        }),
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
    let current = offer.current();
    if current.permission() != offer.permission {
        return Err(data_failure(Some(cut), "sender offer suppression priority"));
    }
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
    let mut current = OfferCurrent::ENABLED;
    match control.permission {
        OfferPermission::Enabled => {}
        OfferPermission::Disabled => current.sounds = Sounds::Disabled,
        OfferPermission::Demo => current.demo = DemoPlayback::Active,
        OfferPermission::Explosion => current.power_bomb = ExplosionSuppression::Active,
    }
    Window {
        seed: SenderState {
            queue: control.seed.clone(),
            progress: SenderProgress::Ready,
        },
        group: control.group,
        work: control
            .cues
            .iter()
            .map(|&cue| EffectWork::SampledOffer {
                offer: EffectOffer::usual(cue),
                current,
            })
            .collect(),
        expected: observations(control.expected.cues(), &SenderProgress::Ready),
        observed_offer: None,
    }
}

fn native_bank(path: &Path) -> Result<EffectBank, Outcome> {
    Ok(super::cartridge::load(path)?.sound.content.effect_bank)
}

fn constructed_bank(control: &SenderOfferControl, cut: u64) -> Result<EffectBank, Outcome> {
    use std::collections::BTreeSet;

    let cues: BTreeSet<_> = control
        .seed
        .cues()
        .iter()
        .chain(&control.cues)
        .copied()
        .collect();
    let rows = cues.into_iter().map(|cue| {
        EffectBankRow::new(cue, control.group, EffectOccasion::Usual, control.allowance)
    });
    EffectBank::new(rows).map_err(|_| data_failure(Some(cut), "constructed sender effect bank"))
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let cut = case.end.cut_inclusive;
    let (window, bank) = match case.start {
        Start::NativeSenderOffer { source_id } => (
            native(&sources.native, case.sender_packet()?, source_id, cut)?,
            native_bank(&sources.rom)?,
        ),
        Start::ConstructedSenderOffer { ref control } => {
            (constructed(control), constructed_bank(control, cut)?)
        }
        Start::NativeOpportunity { .. }
        | Start::PlayedContinuation { .. }
        | Start::CacheCut { .. }
        | Start::NativeSeed { .. } => {
            return Err(data_failure(Some(cut), "sender offer start contract"));
        }
    };
    let Window {
        seed,
        group,
        work,
        expected,
        observed_offer,
    } = window;
    let production =
        super::admission::admit_audio(silent_transport(group, seed), audio::Content::silent(bank))
            .map_err(|_| data_failure(Some(cut), "sender offer production admission"))?;
    Ok(AdmittedCase {
        production,
        inputs: InputReader::SenderOffer(work),
        expected: ExpectedReader::SenderOffer(expected),
        actual: ActualReader::SenderOffer(group, observed_offer),
        schedule: Vec::from([cut]),
    })
}

pub(crate) fn advance(
    production: &mut Production,
    work: &[EffectWork],
    cut: u64,
) -> Result<ProductionOutputs, Outcome> {
    production
        .advance(
            AudioFrame {
                work,
                cadence: offers_only(),
            }
            .into(),
        )
        .map_err(|fault| production_failure(cut, fault))
}

pub(crate) fn actual(
    production: &Production,
    group: SoundGroup,
) -> Result<Vec<Observation>, Outcome> {
    let state = production
        .transport()
        .ok_or_else(|| data_failure(None, "sender offer projection scope"))?;
    let sender = &state.sender.senders[group];
    Ok(observations(sender.queue.cues(), &sender.progress))
}

impl ObservedOffer {
    fn matches(self, group: SoundGroup, report: &AudioFrameReport) -> bool {
        let [issued] = report.offers.as_slice() else {
            return false;
        };
        let observed = Self {
            cue: issued.cue,
            allowance: issued.allowance,
            permission: issued.permission,
        };
        (issued.queue, issued.occasion, observed) == (group, EffectOccasion::Usual, self)
    }
}

pub(crate) fn verify_report(
    report: Option<AudioFrameReport>,
    group: SoundGroup,
    observed: Option<ObservedOffer>,
    cut: u64,
) -> Result<(), Outcome> {
    let report = report.ok_or_else(|| data_failure(Some(cut), "sender offer output"))?;
    if report.service.values().any(Option::is_some) {
        return Err(Outcome::Difference {
            cut,
            field: "sender.service".to_owned(),
        });
    }
    if matches!(observed, Some(expected) if !expected.matches(group, &report)) {
        return Err(Outcome::Difference {
            cut,
            field: "sender.offer".to_owned(),
        });
    }
    Ok(())
}

pub(crate) const fn cue_tag(cue: CueId) -> u8 {
    match cue {
        CueId::Footstep => 0,
        CueId::PlainSpin => 1,
        CueId::SpinEnded => 2,
        CueId::Land => 3,
        CueId::Beam => 4,
        CueId::SamusSilence => 5,
        CueId::BackgroundSilence => 6,
        CueId::Door => 7,
        CueId::ShaftExplosion => 8,
        CueId::SpaceJump => 9,
        CueId::ScrewAttack => 10,
        CueId::ScrewAttackEnded => 11,
        CueId::ContactSilence => 12,
        CueId::Boosting => 13,
        CueId::Hurt => 14,
        CueId::HardLand => 15,
        CueId::LowEnergyWarning => 16,
        CueId::BeamImpact => 17,
        CueId::MenuCursor => 18,
        CueId::FileChosen => 19,
        CueId::MenuSelected => 20,
        CueId::ItemSwitchClick => 21,
        CueId::IntroClick => 22,
        CueId::DiscoveryHatch => 23,
        CueId::DiscoveryCry => 24,
        CueId::RidleyRoar => 25,
        CueId::CeresBabyCry => 26,
        CueId::TailSwish => 27,
        CueId::RidleyGetaway => 28,
        CueId::WarningStroke => 29,
        CueId::BlockCrumbles => 30,
        CueId::BlockBreaksOnContact => 31,
    }
}

fn progress_bytes(progress: &SenderProgress) -> Vec<u8> {
    match *progress {
        SenderProgress::Ready => Vec::from([0]),
        SenderProgress::AwaitCue(cue) => Vec::from([1, cue_tag(cue)]),
        SenderProgress::ClearDelay(turns) => Vec::from([2, turns.get()]),
        SenderProgress::AwaitClear => Vec::from([3]),
        SenderProgress::ResetDelay(turns) => Vec::from([4, turns.get()]),
        SenderProgress::AwaitInterruptedClear => Vec::from([5]),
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

// The recorded queue stores the native cue number. Resolve the offered group
// and limit from the same admitted sound rows as the live sender.
pub(crate) fn opening(bank: &EffectBank, offer: EffectOffer) -> Result<(u8, u8, u16), Outcome> {
    const NUMBERS: &[(CueId, u8)] = &[
        (CueId::ContactSilence, 0x01),
        (CueId::MenuCursor, 0x37),
        (CueId::FileChosen, 0x2A),
        (CueId::MenuSelected, 0x38),
        (CueId::Footstep, 0x06),
        (CueId::Boosting, 0x03),
        (CueId::PlainSpin, 0x31),
        (CueId::SpaceJump, 0x3e),
        (CueId::ScrewAttack, 0x33),
        (CueId::SpinEnded, 0x32),
        (CueId::SamusSilence, 0x02),
        (CueId::Hurt, 0x35),
        (CueId::DiscoveryHatch, 0x0b),
        (CueId::DiscoveryCry, 0x23),
        (CueId::IntroClick, 0x0D),
    ];
    let (group, allowance) = bank
        .resolve(offer)
        .map_err(|_| data_failure(None, "opening effect bank"))?;
    let queue = match group {
        SoundGroup::Action => 1,
        SoundGroup::Ambient => 2,
        SoundGroup::Contact => 3,
    };
    let &(_, byte) = NUMBERS
        .iter()
        .find(|(cue, _)| *cue == offer.cue)
        .ok_or_else(|| data_failure(None, "unobserved opening cue"))?;
    Ok((queue, byte, u16::from(allowance.cues())))
}
