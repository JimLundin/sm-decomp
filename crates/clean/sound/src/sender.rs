use crate::effect_bank::{
    CueAllowance, CueId, EffectBank, EffectOccasion, EffectOffer, EffectRefusal, SoundGroup,
};
use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::num::NonZeroU8;
use types::{bounded::Bounded, bounded_quantity};

const CLEAR_DELAY_TURNS: u8 = 2;
const MAX_WAITING: u16 = u16::from_le_bytes([CueAllowance::Fifteen.cues(), 0]);

bounded_quantity! {
    pub struct SoundsWaiting(Bounded<u8, 0, MAX_WAITING>) as u8;
}

impl SoundsWaiting {
    pub const NONE: Self = Self(Bounded::LOWEST);
    pub const FULL: Self = Self(Bounded::HIGHEST);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Absent,
    Cue(CueId),
}

impl Request {
    pub(crate) fn check(self, bank: &EffectBank, group: SoundGroup) -> Result<(), EffectRefusal> {
        match self {
            Self::Absent => Ok(()),
            Self::Cue(cue) => bank.require_group(group, cue),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfferPermission {
    Enabled,
    Disabled,
    Demo,
    Explosion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sounds {
    Enabled,
    Disabled,
}

types::stored_choice!(Sounds, false => Disabled, true => Enabled);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DemoPlayback {
    Inactive,
    Active,
}

types::stored_choice!(DemoPlayback, false => Inactive, true => Active);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionSuppression {
    Inactive,
    Active,
}

types::stored_choice!(ExplosionSuppression, false => Inactive, true => Active);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferCurrent {
    pub sounds: Sounds,
    pub demo: DemoPlayback,
    pub power_bomb: ExplosionSuppression,
}

impl OfferCurrent {
    pub const ENABLED: Self = Self {
        sounds: Sounds::Enabled,
        demo: DemoPlayback::Inactive,
        power_bomb: ExplosionSuppression::Inactive,
    };

    const fn sampled(self, mut current: Self) -> Self {
        if matches!(self.sounds, Sounds::Disabled) {
            current.sounds = Sounds::Disabled;
        }
        current
    }

    #[must_use]
    pub const fn permission(self) -> OfferPermission {
        match (self.sounds, self.demo, self.power_bomb) {
            (Sounds::Disabled, _, _) => OfferPermission::Disabled,
            (Sounds::Enabled, DemoPlayback::Active, _) => OfferPermission::Demo,
            (Sounds::Enabled, DemoPlayback::Inactive, ExplosionSuppression::Active) => {
                OfferPermission::Explosion
            }
            (Sounds::Enabled, DemoPlayback::Inactive, ExplosionSuppression::Inactive) => {
                OfferPermission::Enabled
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectDisposition {
    Joined,
    AtLimit,
    Disabled,
    Demo,
    Explosion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectOfferResult {
    pub cue: CueId,
    pub occasion: EffectOccasion,
    pub queue: SoundGroup,
    pub allowance: CueAllowance,
    pub waiting: SoundsWaiting,
    pub permission: OfferPermission,
    pub result: EffectDisposition,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SenderProgress {
    Ready,
    AwaitCue(CueId),
    ClearDelay(NonZeroU8),
    AwaitClear,
    ResetDelay(NonZeroU8),
    AwaitInterruptedClear,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "VecDeque<CueId>", into = "VecDeque<CueId>")]
pub struct CueQueue(VecDeque<CueId>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueOverfull;

impl std::fmt::Display for QueueOverfull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a sound queue holds at most fifteen cues")
    }
}

impl TryFrom<VecDeque<CueId>> for CueQueue {
    type Error = QueueOverfull;

    fn try_from(cues: VecDeque<CueId>) -> Result<Self, Self::Error> {
        if waiting_count(cues.len()).is_none() {
            return Err(QueueOverfull);
        }
        Ok(Self(cues))
    }
}

impl From<CueQueue> for VecDeque<CueId> {
    fn from(queue: CueQueue) -> Self {
        queue.0
    }
}

impl CueQueue {
    #[must_use]
    pub const fn cues(&self) -> &VecDeque<CueId> {
        &self.0
    }

    #[must_use]
    pub fn waiting(&self) -> SoundsWaiting {
        waiting_count(self.0.len()).unwrap_or(SoundsWaiting::FULL)
    }
}

fn waiting_count(len: usize) -> Option<SoundsWaiting> {
    SoundsWaiting::new(u8::try_from(len).ok()?)
}

impl EffectDisposition {
    const fn decide(
        waiting: SoundsWaiting,
        allowance: CueAllowance,
        permission: OfferPermission,
    ) -> Self {
        if waiting.get() >= allowance.cues() {
            return Self::AtLimit;
        }
        match permission {
            OfferPermission::Enabled => Self::Joined,
            OfferPermission::Disabled => Self::Disabled,
            OfferPermission::Demo => Self::Demo,
            OfferPermission::Explosion => Self::Explosion,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderState {
    pub queue: CueQueue,
    pub progress: SenderProgress,
}

impl SenderState {
    fn check(&self, bank: &EffectBank, group: SoundGroup) -> Result<(), EffectRefusal> {
        for &cue in self.queue.cues() {
            bank.require_group(group, cue)?;
        }
        if let SenderProgress::AwaitCue(cue) = self.progress {
            bank.require_group(group, cue)?;
        }
        Ok(())
    }

    const fn reset_delay(&mut self, turns: NonZeroU8) {
        let Some(left) = count_down(turns) else {
            self.progress = SenderProgress::Ready;
            return;
        };
        self.progress = SenderProgress::ResetDelay(left);
    }

    const fn interrupt_delivery(&mut self) {
        if matches!(self.progress, SenderProgress::AwaitCue(_)) {
            self.progress = SenderProgress::AwaitInterruptedClear;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderCheckpoint {
    pub senders: EnumMap<SoundGroup, SenderState>,
    pub request_lines: EnumMap<SoundGroup, Request>,
    pub current: OfferCurrent,
}

impl SenderCheckpoint {
    #[must_use]
    pub fn new(current: OfferCurrent) -> Self {
        Self {
            senders: EnumMap::from_fn(|_| SenderState {
                queue: CueQueue::default(),
                progress: SenderProgress::Ready,
            }),
            request_lines: EnumMap::from_fn(|_| Request::Absent),
            current,
        }
    }

    /// Checks the saved queues, delivery progress and request lines for resumption.
    pub fn check(&self, bank: &EffectBank) -> Result<(), EffectRefusal> {
        self.check_senders(bank)?;
        self.check_lines(bank)
    }

    pub(crate) fn check_senders(&self, bank: &EffectBank) -> Result<(), EffectRefusal> {
        for (group, sender) in &self.senders {
            sender.check(bank, group)?;
        }
        Ok(())
    }

    pub(crate) fn check_lines(&self, bank: &EffectBank) -> Result<(), EffectRefusal> {
        for (group, &line) in &self.request_lines {
            self.check_line(bank, group, line)?;
        }
        Ok(())
    }

    fn check_line(
        &self,
        bank: &EffectBank,
        group: SoundGroup,
        line: Request,
    ) -> Result<(), EffectRefusal> {
        line.check(bank, group)?;
        if self.senders[group].progress == SenderProgress::AwaitInterruptedClear
            && line != Request::Absent
        {
            return Err(EffectRefusal::InterruptedLine);
        }
        Ok(())
    }

    pub(crate) fn offer(
        &mut self,
        bank: &EffectBank,
        offer: EffectOffer,
        current: OfferCurrent,
    ) -> Result<EffectOfferResult, EffectRefusal> {
        let (queue, allowance) = bank.resolve(offer)?;
        let pending = &mut self.senders[queue].queue;
        let waiting = pending.waiting();
        let permission = current.permission();
        let result = EffectDisposition::decide(waiting, allowance, permission);
        if result == EffectDisposition::Joined {
            pending.0.push_back(offer.cue);
        }
        Ok(EffectOfferResult {
            cue: offer.cue,
            occasion: offer.occasion,
            queue,
            allowance,
            waiting,
            permission,
            result,
        })
    }

    fn serve(&mut self, group: SoundGroup, reply: Request) -> Option<Request> {
        let write = serve(&mut self.senders[group], reply);
        if let Some(request) = write {
            self.request_lines[group] = request;
        }
        write
    }

    pub(crate) fn service(&mut self, opportunity: EffectService) -> EffectServiceResult {
        let mut writes = EnumMap::from_fn(|_| None);
        for group in SoundGroup::IN_TURN_ORDER {
            writes[group] = self.service_group(group, opportunity);
        }
        writes
    }

    fn service_group(&mut self, group: SoundGroup, opportunity: EffectService) -> Option<Request> {
        match opportunity {
            EffectService::Ordinary(replies) => self.serve(group, replies[group]),
            EffectService::Held => {
                self.senders[group].interrupt_delivery();
                self.request_lines[group] = Request::Absent;
                Some(Request::Absent)
            }
            EffectService::Withheld => None,
        }
    }

    pub(crate) fn apply_effects(
        &mut self,
        bank: &EffectBank,
        work: &[EffectWork],
    ) -> Result<Vec<EffectOfferResult>, EffectRefusal> {
        let mut reports = Vec::new();
        for &step in work {
            reports.extend(self.apply_effect(bank, step)?);
        }
        Ok(reports)
    }

    fn apply_effect(
        &mut self,
        bank: &EffectBank,
        step: EffectWork,
    ) -> Result<Option<EffectOfferResult>, EffectRefusal> {
        match step {
            EffectWork::Offer(offer) => return self.offer(bank, offer, self.current).map(Some),
            EffectWork::SampledOffer { offer, current } => {
                return self
                    .offer(bank, offer, self.current.sampled(current))
                    .map(Some);
            }
            EffectWork::Hold => self.current.sounds = Sounds::Disabled,
            EffectWork::Release => self.current.sounds = Sounds::Enabled,
            EffectWork::Demo(demo) => self.current.demo = demo,
            EffectWork::Explosion(explosion) => self.current.power_bomb = explosion,
        }
        Ok(None)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PopulationSoundOffers {
    pub turns: Vec<EffectOffer>,
    pub picture: Vec<EffectOffer>,
    pub late_room: Vec<EffectOffer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectWork {
    Offer(EffectOffer),
    SampledOffer {
        offer: EffectOffer,
        current: OfferCurrent,
    },
    Hold,
    Release,
    Demo(DemoPlayback),
    Explosion(ExplosionSuppression),
}

pub type EffectServiceResult = EnumMap<SoundGroup, Option<Request>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectService {
    Ordinary(EnumMap<SoundGroup, Request>),
    Held,
    Withheld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SenderWork {
    Effect(EffectWork),
    Service { group: SoundGroup, reply: Request },
    HeldService,
}

impl From<EffectWork> for SenderWork {
    fn from(work: EffectWork) -> Self {
        Self::Effect(work)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectSender {
    bank: EffectBank,
    state: SenderCheckpoint,
}

impl EffectSender {
    #[must_use]
    pub fn new(bank: &EffectBank, current: OfferCurrent) -> Self {
        Self {
            bank: bank.clone(),
            state: SenderCheckpoint::new(current),
        }
    }

    pub fn restore(bank: &EffectBank, state: SenderCheckpoint) -> Result<Self, EffectRefusal> {
        state.check(bank)?;
        Ok(Self {
            bank: bank.clone(),
            state,
        })
    }

    #[must_use]
    pub const fn state(&self) -> &SenderCheckpoint {
        &self.state
    }

    #[must_use]
    pub fn into_state(self) -> SenderCheckpoint {
        self.state
    }

    pub fn waiting(&self, cue: CueId) -> Result<SoundsWaiting, EffectRefusal> {
        let queue = self.bank.queue(cue)?;
        Ok(self.state.senders[queue].queue.waiting())
    }

    pub fn offer(&mut self, offer: EffectOffer) -> Result<EffectOfferResult, EffectRefusal> {
        self.state.offer(&self.bank, offer, self.state.current)
    }

    pub fn service(
        &mut self,
        opportunity: EffectService,
    ) -> Result<EffectServiceResult, EffectRefusal> {
        if let EffectService::Ordinary(replies) = opportunity {
            self.check_replies(replies)?;
        }
        Ok(self.state.service(opportunity))
    }

    fn check_replies(&self, replies: EnumMap<SoundGroup, Request>) -> Result<(), EffectRefusal> {
        for (group, reply) in replies {
            reply.check(&self.bank, group)?;
        }
        Ok(())
    }

    #[must_use]
    /// Stages work on this sender. Clone it first when a refusal must leave a carried sender available.
    pub const fn batch(self) -> EffectBatch {
        EffectBatch {
            sender: self,
            offers: Vec::new(),
        }
    }

    pub fn apply(&mut self, work: &[SenderWork]) -> Result<Vec<EffectOfferResult>, EffectRefusal> {
        let mut batch = self.clone().batch();
        for &step in work {
            match step {
                SenderWork::Effect(effect) => batch.effect(effect)?,
                SenderWork::Service { group, reply } => {
                    batch.service_group(group, reply)?;
                }
                SenderWork::HeldService => {
                    batch.service(EffectService::Held)?;
                }
            }
        }
        let (sender, reports) = batch.finish();
        *self = sender;
        Ok(reports)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EffectBatch {
    sender: EffectSender,
    offers: Vec<EffectOfferResult>,
}

impl EffectBatch {
    pub fn offer(&mut self, offer: EffectOffer) -> Result<EffectOfferResult, EffectRefusal> {
        let result = self.sender.offer(offer)?;
        self.offers.push(result);
        Ok(result)
    }

    pub fn effect(&mut self, work: EffectWork) -> Result<(), EffectRefusal> {
        self.offers
            .extend(self.sender.state.apply_effect(&self.sender.bank, work)?);
        Ok(())
    }

    pub fn service(
        &mut self,
        opportunity: EffectService,
    ) -> Result<EffectServiceResult, EffectRefusal> {
        self.sender.service(opportunity)
    }

    pub fn service_group(
        &mut self,
        group: SoundGroup,
        reply: Request,
    ) -> Result<EffectServiceResult, EffectRefusal> {
        reply.check(&self.sender.bank, group)?;
        let mut writes = EffectServiceResult::default();
        writes[group] = self.sender.state.serve(group, reply);
        Ok(writes)
    }

    #[must_use]
    pub fn finish(self) -> (EffectSender, Vec<EffectOfferResult>) {
        (self.sender, self.offers)
    }
}

fn serve(sender: &mut SenderState, reply: Request) -> Option<Request> {
    match sender.progress {
        SenderProgress::Ready => deliver(sender),
        SenderProgress::AwaitCue(cue) => {
            if reply == Request::Cue(cue) {
                sender.progress = clear_delay();
                None
            } else {
                Some(Request::Cue(cue))
            }
        }
        SenderProgress::AwaitInterruptedClear => {
            if reply == Request::Absent {
                sender.progress = clear_delay();
                None
            } else {
                Some(Request::Absent)
            }
        }
        SenderProgress::ClearDelay(turns) => {
            if let Some(left) = count_down(turns) {
                sender.progress = SenderProgress::ClearDelay(left);
                None
            } else {
                sender.progress = SenderProgress::AwaitClear;
                Some(Request::Absent)
            }
        }
        SenderProgress::AwaitClear => {
            if reply == Request::Absent {
                deliver(sender)
            } else {
                Some(Request::Absent)
            }
        }
        SenderProgress::ResetDelay(turns) => {
            sender.reset_delay(turns);
            None
        }
    }
}

fn deliver(sender: &mut SenderState) -> Option<Request> {
    let Some(cue) = sender.queue.0.pop_front() else {
        sender.progress = SenderProgress::Ready;
        return None;
    };
    sender.progress = SenderProgress::AwaitCue(cue);
    Some(Request::Cue(cue))
}

const fn clear_delay() -> SenderProgress {
    let turns = match NonZeroU8::new(CLEAR_DELAY_TURNS) {
        Some(turns) => turns,
        None => NonZeroU8::MIN,
    };
    SenderProgress::ClearDelay(turns)
}

#[must_use]
pub const fn count_down(count: NonZeroU8) -> Option<NonZeroU8> {
    NonZeroU8::new(count.get().saturating_sub(1))
}
