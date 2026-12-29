use std::collections::VecDeque;
use std::num::NonZeroU8;
use std::path::Path;

use game::production::{AudioFrame, Production, ProductionOutputs, audio};
use serde::{Deserialize, Serialize};
use sound::frame::{AudioFrameReport, EffectCadence, FrameCadence, TurnCount};
use sound::{
    CueAllowance, CueId, CueQueue, DemoPlayback, EffectBank, EffectBankRow, EffectOccasion,
    EffectOffer, EffectWork, ExplosionSuppression, GroupState, Loudness, OfferCurrent,
    OfferPermission, OfferRule, Playback, ReleaseMemory, Request, ResidentMusicReply,
    SenderCheckpoint, SenderProgress, SenderState, SongMix, SongState, SoundGroup, Sounds, State,
};

use super::audio::fixture_cue;
use super::compare::Observation;
use super::index::{Case, FixtureFile, SenderOfferControl, Start, is_valid_hash};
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
    offers: Vec<OrderedOffer>,
}

impl OfferOrder {
    const fn is_before(&self, later: &Self) -> bool {
        self.cut < later.cut
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OrderedOffer {
    group: SoundGroup,
    cue: CueId,
}

impl OfferOrder {
    fn is_kept_by(&self, offers: &[NativeOffer]) -> bool {
        offers
            .iter()
            .filter(|offer| offer.cut == self.cut)
            .map(|offer| OrderedOffer {
                group: offer.group,
                cue: offer.cue,
            })
            .eq(self.offers.iter().copied())
    }
}

impl SenderPacket {
    pub(crate) fn input_path(&self) -> &str {
        &self.inputs.path
    }

    pub(crate) fn is_valid(&self) -> bool {
        !self.row.is_empty()
            && is_valid_hash(&self.capture_sha256)
            && self.windows > 0
            && self.inputs.is_valid()
            && self.expected.is_valid()
            && self.inputs.path != self.expected.path
            && self.inputs.sha256 != self.expected.sha256
            && self.simultaneous.is_sorted_by(OfferOrder::is_before)
            && self
                .simultaneous
                .iter()
                .all(|order| order.offers.len() >= 2)
    }

    fn is_order_consistent(&self, offers: &[NativeOffer]) -> bool {
        self.simultaneous
            .iter()
            .all(|order| order.is_kept_by(offers))
            && !offers.windows(2).any(|pair| self.is_unordered_pair(pair))
    }

    fn is_unordered_pair(&self, pair: &[NativeOffer]) -> bool {
        matches!(pair, [first, second] if first.cut == second.cut && first.group != second.group
            && !self.simultaneous.iter().any(|order| order.cut == first.cut))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recording {
    schema: u8,
    source_row: String,
    source_ciphertext_sha256: String,
    time_unit: String,
    origin: String,
    scope: String,
    offer: Option<Vec<NativeOffer>>,
    fifo: Option<Vec<Fifo>>,
}

impl Recording {
    fn offers(self) -> Result<Vec<NativeOffer>, Outcome> {
        match (self.offer, self.fifo) {
            (Some(rows), None) => Ok(rows),
            _ => Err(data_failure(None, "sender fixture schema")),
        }
    }
    fn fifos(self) -> Result<Vec<Fifo>, Outcome> {
        match (self.offer, self.fifo) {
            (None, Some(rows)) => Ok(rows),
            _ => Err(data_failure(None, "sender fixture schema")),
        }
    }

    fn is_valid(&self, packet: &SenderPacket) -> bool {
        self.schema == 1
            && self.source_row == packet.row
            && self.source_ciphertext_sha256 == packet.capture_sha256
            && self.time_unit == "CpuMasterTicks"
            && self.origin == "LockedRoomEntry"
            && self.scope == "ScopedSingleOffer"
    }
}

impl SenderPacket {
    fn offers(&self, path: &Path) -> Result<Vec<NativeOffer>, Outcome> {
        let header: Recording = self.inputs.read(path)?;
        if header.is_valid(self) {
            header.offers().and_then(|offers| self.windowed(offers))
        } else {
            Err(data_failure(None, "native Contact ingress header"))
        }
    }

    fn windowed(&self, offers: Vec<NativeOffer>) -> Result<Vec<NativeOffer>, Outcome> {
        if offers.len() == self.windows {
            Ok(offers)
        } else {
            Err(data_failure(None, "native Contact ingress header"))
        }
    }
}

#[derive(Deserialize)]
#[serde(remote = "OfferCurrent", deny_unknown_fields)]
struct RecordedCurrent {
    sounds: Sounds,
    demo: DemoPlayback,
    power_bomb: ExplosionSuppression,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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
    #[serde(with = "RecordedCurrent")]
    current: OfferCurrent,
    previous_group_service_id: Option<u64>,
    previous_group_service_end_master_ticks: Option<u64>,
    seed: Seed,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum Service {
    Pending,
    Idle,
}

#[derive(Deserialize, PartialEq)]
enum StartBoundary {
    LockedLoad,
    PrecedingCut,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    now_master_ticks: u64,
    boundary: StartBoundary,
    cut: Option<u64>,
    service: Service,
    #[serde(deserialize_with = "fixture_cue::queue")]
    queue: VecDeque<CueId>,
    #[serde(with = "RecordedProgress")]
    progress: SenderProgress,
}

#[derive(Deserialize)]
enum FifoBoundary {
    NextSelectedGroupServiceEntry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fifo {
    source_id: usize,
    #[serde(rename = "boundary")]
    _boundary: FifoBoundary,
    group_service_id: u64,
    master_ticks: u64,
    #[serde(deserialize_with = "fixture_cue::queue")]
    queue: VecDeque<CueId>,
    #[serde(with = "RecordedProgress")]
    progress: SenderProgress,
}

#[derive(Deserialize)]
#[serde(remote = "SenderProgress")]
pub(super) enum RecordedProgress {
    Ready,
    AwaitCue(#[serde(deserialize_with = "fixture_cue::cue")] CueId),
    ClearDelay(NonZeroU8),
    AwaitClear,
    ResetDelay(NonZeroU8),
    AwaitInterruptedClear,
}

impl NativeOffer {
    fn is_intervening_contact(&self, offer: &Self, fifo: &Fifo) -> bool {
        self.group == SoundGroup::Contact
            && self.exec_master_ticks > offer.exec_master_ticks
            && self.prefetch_master_ticks < fifo.master_ticks
    }

    fn is_contact_seed(&self, cut: u64, seed_master_ticks: u64) -> bool {
        self.group == SoundGroup::Contact
            && self.cut == cut
            && self.seed.now_master_ticks == seed_master_ticks
    }

    fn checked_current(&self, cut: u64) -> Result<OfferCurrent, Outcome> {
        if self.current.permission() == self.permission {
            Ok(self.current)
        } else {
            Err(data_failure(Some(cut), "sender offer suppression priority"))
        }
    }

    fn has_valid_seed(&self) -> bool {
        let seed = &self.seed;
        (matches!(seed.boundary, StartBoundary::LockedLoad)
            && self.source_id == 0
            && seed.now_master_ticks == 0
            && self.cut == 0
            && seed.cut.is_none()
            || matches!(seed.boundary, StartBoundary::PrecedingCut)
                && self.source_id != 0
                && seed.cut.and_then(|cut| cut.checked_add(1)) == Some(self.cut))
            && seed.service == Service::Idle
            && seed.now_master_ticks < self.prefetch_master_ticks
            && self.prefetch_master_ticks.checked_add(2) == Some(self.exec_master_ticks)
    }

    fn has_valid_bracket(&self, after: &Fifo) -> bool {
        self.has_valid_seed()
            && self.has_prior_service(after)
            && self.exec_master_ticks < after.master_ticks
    }

    const fn has_prior_service(&self, after: &Fifo) -> bool {
        matches!(
            (
                self.previous_group_service_id,
                self.previous_group_service_end_master_ticks,
            ),
            (Some(id), Some(time)) if id < after.group_service_id && time <= self.seed.now_master_ticks
        ) || self.previous_group_service_id.is_none()
            && self.previous_group_service_end_master_ticks.is_none()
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

struct OfferBracket {
    offer: NativeOffer,
    fifo: Fifo,
}

fn native_records(
    path: &Path,
    packet: &SenderPacket,
    selected: NativeCut,
) -> Result<OfferBracket, Outcome> {
    let NativeCut { source_id, cut, .. } = selected;
    let offers = packet.offers(path)?;
    let header: Recording = packet.expected.read(path)?;
    let fifos = ordered_fifos(packet, header, &offers)?;
    uninterrupted_contact(&offers, &fifos, selected)?;
    offers
        .into_iter()
        .zip(fifos)
        .nth(source_id)
        .filter(|(offer, _)| offer.cut == cut)
        .map(|(offer, fifo)| OfferBracket { offer, fifo })
        .ok_or_else(|| data_failure(Some(cut), "sender offer source identity"))
}

fn ordered_fifos(
    packet: &SenderPacket,
    header: Recording,
    offers: &[NativeOffer],
) -> Result<Vec<Fifo>, Outcome> {
    if header.is_valid(packet) {
        let fifos = header.fifos()?;
        if is_bracketed(packet, offers, &fifos) {
            Ok(fifos)
        } else {
            Err(data_failure(None, "sender offer source order or bracket"))
        }
    } else {
        Err(data_failure(None, "sender offer source order or bracket"))
    }
}

fn is_bracketed(packet: &SenderPacket, offers: &[NativeOffer], fifos: &[Fifo]) -> bool {
    fifos.len() == packet.windows
        && !offers.windows(2).any(|pair| matches!(pair, [first, second] if first.exec_master_ticks >= second.exec_master_ticks || first.cut > second.cut))
        && offers.iter().zip(fifos).enumerate().all(|(id, (offer, fifo))| id == offer.source_id
            && id == fifo.source_id
            && offer.has_valid_bracket(fifo))
        && packet.is_order_consistent(offers)
}

fn uninterrupted_contact(
    offers: &[NativeOffer],
    fifos: &[Fifo],
    selected: NativeCut,
) -> Result<(), Outcome> {
    match selected.scope {
        ReplayCut::SingleOffer => Ok(()),
        ReplayCut::UninterruptedContact => {
            let NativeCut { source_id, cut, .. } = selected;
            let (offer, fifo) = offers
                .get(source_id)
                .zip(fifos.get(source_id))
                .ok_or_else(|| data_failure(Some(cut), "native Contact offer bracket"))?;
            if offer.group != SoundGroup::Contact
                || offers
                    .iter()
                    .any(|later| later.is_intervening_contact(offer, fifo))
            {
                Err(data_failure(
                    Some(cut),
                    "intervening Contact offer before FIFO observation",
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn native(
    path: &Path,
    packet: &SenderPacket,
    source_id: usize,
    cut: u64,
) -> Result<Window, Outcome> {
    let OfferBracket { offer, fifo } = native_records(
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
            current: offer.checked_current(cut)?,
        }]),
        seed: offer.seed.decode(cut)?,
        expected: observations(&fifo.queue, &fifo.progress)?,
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
            progress: self.progress,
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
    let mut matching = packet
        .offers(path)?
        .into_iter()
        .enumerate()
        .filter(|(_, offer)| offer.is_contact_seed(cut, seed_master_ticks));
    let (Some((id, offer)), None) = (matching.next(), matching.next()) else {
        return Err(data_failure(Some(cut), "native Contact ingress identity"));
    };
    if id != offer.source_id
        || offer.seed.boundary != StartBoundary::PrecedingCut
        || !offer.has_valid_seed()
    {
        Err(data_failure(Some(cut), "native Contact ingress bracket"))
    } else {
        let current = offer.checked_current(cut)?;
        Ok(ContactIngress {
            seed: offer.seed.decode(cut)?,
            source_id: offer.source_id,
            current,
        })
    }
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
    let OfferBracket { offer, fifo } = native_records(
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
        progress: fifo.progress,
    })
}

fn constructed(control: &SenderOfferControl) -> Result<Window, Outcome> {
    let current = match control.permission {
        OfferPermission::Enabled => OfferCurrent::ENABLED,
        OfferPermission::Disabled => OfferCurrent {
            sounds: Sounds::Disabled,
            ..OfferCurrent::ENABLED
        },
        OfferPermission::Demo => OfferCurrent {
            demo: DemoPlayback::Active,
            ..OfferCurrent::ENABLED
        },
        OfferPermission::Explosion => OfferCurrent {
            power_bomb: ExplosionSuppression::Active,
            ..OfferCurrent::ENABLED
        },
    };
    Ok(Window {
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
        expected: observations(control.expected.cues(), &SenderProgress::Ready)?,
        observed_offer: None,
    })
}

fn native_bank(path: &Path) -> Result<EffectBank, Outcome> {
    Ok(super::cartridge::load(path)?.sound.content.effect_bank)
}

fn constructed_bank(control: &SenderOfferControl, cut: u64) -> Result<EffectBank, Outcome> {
    use std::collections::BTreeSet;

    let cues: BTreeSet<CueId> = control
        .seed
        .cues()
        .iter()
        .chain(&control.cues)
        .copied()
        .collect();
    let &SenderOfferControl {
        group, allowance, ..
    } = control;
    let rows = cues
        .into_iter()
        .map(|cue| EffectBankRow::new(cue, group, EffectOccasion::Usual, allowance));
    EffectBank::new(rows).map_err(|_| data_failure(Some(cut), "constructed sender effect bank"))
}

struct StartedOffer {
    window: Window,
    bank: EffectBank,
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let cut = case.end.cut_inclusive;
    let StartedOffer { window, bank } = match &case.start {
        &Start::NativeSenderOffer { source_id } => Ok(StartedOffer {
            window: native(&sources.native, case.sender_packet()?, source_id, cut)?,
            bank: native_bank(&sources.rom)?,
        }),
        Start::ConstructedSenderOffer { control } => Ok(StartedOffer {
            window: constructed(control)?,
            bank: constructed_bank(control, cut)?,
        }),
        Start::NativeOpportunity { .. }
        | Start::PlayedContinuation { .. }
        | Start::CacheCut { .. }
        | Start::NativeSeed { .. } => Err(data_failure(Some(cut), "sender offer start contract")),
    }?;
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
    observations(sender.queue.cues(), &sender.progress)
}

impl ObservedOffer {
    fn is_expected_offer(self, group: SoundGroup, report: &AudioFrameReport) -> bool {
        matches!(
            report.offers.as_slice(),
            [issued] if issued.queue == group
                && issued.occasion == EffectOccasion::Usual
                && Self {
                    cue: issued.cue,
                    allowance: issued.allowance,
                    permission: issued.permission,
                } == self
        )
    }
}

pub(crate) fn verify_report(
    report: Option<AudioFrameReport>,
    group: SoundGroup,
    observed: Option<ObservedOffer>,
    cut: u64,
) -> Result<(), Outcome> {
    let summary = report.ok_or_else(|| data_failure(Some(cut), "sender offer output"))?;
    if summary.service.values().any(Option::is_some) {
        Err(Outcome::Difference {
            cut,
            field: "sender.service".to_owned(),
        })
    } else {
        verify_offer(&summary, group, observed, cut)
    }
}

fn verify_offer(
    summary: &AudioFrameReport,
    group: SoundGroup,
    observed: Option<ObservedOffer>,
    cut: u64,
) -> Result<(), Outcome> {
    if matches!(observed, Some(expected) if !expected.is_expected_offer(group, summary)) {
        Err(Outcome::Difference {
            cut,
            field: "sender.offer".to_owned(),
        })
    } else {
        Ok(())
    }
}

pub(crate) fn observations(
    queue: &VecDeque<CueId>,
    progress: &SenderProgress,
) -> Result<Vec<Observation>, Outcome> {
    Ok(Vec::from([
        Observation::encoded("sender.queue", queue)?,
        Observation::encoded("sender.progress", progress)?,
    ]))
}

const fn opening_number(cue: CueId) -> Option<u8> {
    match cue {
        CueId::ContactSilence => Some(0x01),
        CueId::MenuCursor => Some(0x37),
        CueId::FileChosen => Some(0x2A),
        CueId::MenuSelected => Some(0x38),
        CueId::Footstep => Some(0x06),
        CueId::Boosting => Some(0x03),
        CueId::PlainSpin => Some(0x31),
        CueId::SpaceJump => Some(0x3e),
        CueId::ScrewAttack => Some(0x33),
        CueId::SpinEnded => Some(0x32),
        CueId::SamusSilence => Some(0x02),
        CueId::Hurt => Some(0x35),
        CueId::DiscoveryHatch => Some(0x0b),
        CueId::DiscoveryCry => Some(0x23),
        CueId::IntroClick => Some(0x0D),
        CueId::Land
        | CueId::Beam
        | CueId::BackgroundSilence
        | CueId::Door
        | CueId::ShaftExplosion
        | CueId::ScrewAttackEnded
        | CueId::HardLand
        | CueId::LowEnergyWarning
        | CueId::BeamImpact
        | CueId::ItemSwitchClick
        | CueId::RidleyRoar
        | CueId::CeresBabyCry
        | CueId::TailSwish
        | CueId::RidleyGetaway
        | CueId::WarningStroke
        | CueId::BlockCrumbles
        | CueId::BlockBreaksOnContact => None,
    }
}

#[derive(Serialize)]
pub(super) struct OpeningCue {
    pub(super) group: SoundGroup,
    pub(super) byte: u8,
    pub(super) allowance: CueAllowance,
}

pub(crate) fn opening(bank: &EffectBank, offer: EffectOffer) -> Result<OpeningCue, Outcome> {
    let OfferRule { group, allowance } = bank
        .resolve(offer)
        .map_err(|_| data_failure(None, "opening effect bank"))?;
    let byte =
        opening_number(offer.cue).ok_or_else(|| data_failure(None, "unobserved opening cue"))?;
    Ok(OpeningCue {
        group,
        byte,
        allowance,
    })
}

#[test]
fn named_sender_permission_rejects_a_legacy_disable_flag() {
    #[derive(Deserialize)]
    struct Offer {
        #[serde(with = "RecordedCurrent")]
        current: OfferCurrent,
    }
    let input = r#"
        [current]
        sounds = "Enabled"
        demo = "Inactive"
        power_bomb = "Inactive"
    "#;
    assert_eq!(
        toml::from_str::<Offer>(input).unwrap().current,
        OfferCurrent::ENABLED
    );
    assert_ne!(
        toml::from_str::<Offer>(&format!("{input}\ndisabled = true")).err(),
        None,
        "obsolete sender flag"
    );
}

#[test]
fn both_sender_recordings_reject_extra_header_fields() {
    let header = r#"
        schema = 1
        source_row = "row"
        source_ciphertext_sha256 = "capture"
        time_unit = "CpuMasterTicks"
        origin = "LockedRoomEntry"
        scope = "ScopedSingleOffer"
    "#;
    for member in ["offer", "fifo"] {
        let read = |extra: &str| {
            let text = format!("{header}\n{member} = []\n{extra}");
            toml::from_str::<Recording>(&text)
        };
        assert_eq!(
            read("").err(),
            None,
            "{member} with no extra key must be accepted"
        );
        assert_ne!(
            read("disabled = true").err(),
            None,
            "{member} disabled must be refused"
        );
        assert_ne!(
            read("unknown = 0").err(),
            None,
            "{member} unknown must be refused"
        );
    }
    let mixed = format!("{header}\noffer = []\nfifo = []");
    let tape = || toml::from_str::<Recording>(&mixed).unwrap();
    let schema = Outcome::DataFailure {
        cut: None,
        source: "sender fixture schema".to_owned(),
    };
    assert_eq!(tape().offers().err(), Some(schema.clone()));
    assert_eq!(tape().fifos().err(), Some(schema));
}
