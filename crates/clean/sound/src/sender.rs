use crate::effect_bank::{
    CueAllowance, CueId, EffectBank, EffectOccasion, EffectOffer, EffectRefusal, OfferRule,
    SoundGroup,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DemoPlayback {
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionSuppression {
    Inactive,
    Active,
}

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

    const fn sampled(self, current: Self) -> Self {
        if matches!(self.sounds, Sounds::Disabled) {
            Self {
                sounds: Sounds::Disabled,
                ..current
            }
        } else {
            current
        }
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
pub enum QueueError {
    Overfull,
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a sound queue holds at most fifteen cues")
    }
}

impl TryFrom<VecDeque<CueId>> for CueQueue {
    type Error = QueueError;

    fn try_from(cues: VecDeque<CueId>) -> Result<Self, Self::Error> {
        let _ = waiting_count(cues.len()).ok_or(QueueError::Overfull)?;
        Ok(Self(cues))
    }
}

impl From<CueQueue> for VecDeque<CueId> {
    fn from(CueQueue(cues): CueQueue) -> Self {
        cues
    }
}

impl CueQueue {
    #[must_use]
    pub const fn cues(&self) -> &VecDeque<CueId> {
        let Self(cues) = self;
        cues
    }

    #[must_use]
    pub fn waiting(&self) -> SoundsWaiting {
        waiting_count(self.cues().len()).unwrap_or(SoundsWaiting::FULL)
    }
}

impl OfferRule {
    fn receive(
        self,
        pending: &mut CueQueue,
        offer: EffectOffer,
        current: OfferCurrent,
    ) -> EffectOfferResult {
        let Self {
            group: queue,
            allowance,
        } = self;
        let waiting = pending.waiting();
        let permission = current.permission();
        let result = EffectDisposition::decide(waiting, allowance, permission);
        if result == EffectDisposition::Joined {
            let CueQueue(cues) = pending;
            cues.push_back(offer.cue);
        }
        EffectOfferResult {
            cue: offer.cue,
            occasion: offer.occasion,
            queue,
            allowance,
            waiting,
            permission,
            result,
        }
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
            Self::AtLimit
        } else {
            match permission {
                OfferPermission::Enabled => Self::Joined,
                OfferPermission::Disabled => Self::Disabled,
                OfferPermission::Demo => Self::Demo,
                OfferPermission::Explosion => Self::Explosion,
            }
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
        self.progress = match count_down(turns) {
            Some(left) => SenderProgress::ResetDelay(left),
            None => SenderProgress::Ready,
        };
    }

    const fn interrupt_delivery(&mut self) {
        if matches!(self.progress, SenderProgress::AwaitCue(_)) {
            self.progress = SenderProgress::AwaitInterruptedClear;
        }
    }

    fn serve(&mut self, reply: Request) -> Option<Request> {
        match self.progress {
            SenderProgress::Ready => self.deliver(),
            SenderProgress::AwaitCue(cue) => self.await_reply(Request::Cue(cue), reply),
            SenderProgress::AwaitInterruptedClear => self.await_reply(Request::Absent, reply),
            SenderProgress::ClearDelay(turns) => self.advance_clear_delay(turns),
            SenderProgress::AwaitClear => self.await_clear(reply),
            SenderProgress::ResetDelay(turns) => {
                self.reset_delay(turns);
                None
            }
        }
    }

    fn await_clear(&mut self, reply: Request) -> Option<Request> {
        match reply {
            Request::Absent => self.deliver(),
            Request::Cue(_) => Some(Request::Absent),
        }
    }

    fn await_reply(&mut self, expected: Request, reply: Request) -> Option<Request> {
        if reply == expected {
            self.progress = clear_delay();
            None
        } else {
            Some(expected)
        }
    }

    const fn advance_clear_delay(&mut self, turns: NonZeroU8) -> Option<Request> {
        match count_down(turns) {
            Some(left) => {
                self.progress = SenderProgress::ClearDelay(left);
                None
            }
            None => {
                self.progress = SenderProgress::AwaitClear;
                Some(Request::Absent)
            }
        }
    }

    fn deliver(&mut self) -> Option<Request> {
        let CueQueue(cues) = &mut self.queue;
        match cues.pop_front() {
            Some(cue) => {
                self.progress = SenderProgress::AwaitCue(cue);
                Some(Request::Cue(cue))
            }
            None => {
                self.progress = SenderProgress::Ready;
                None
            }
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
            senders: EnumMap::from_array(SoundGroup::IN_TURN_ORDER.map(|_| SenderState {
                queue: CueQueue::default(),
                progress: SenderProgress::Ready,
            })),
            request_lines: EnumMap::from_array([Request::Absent, Request::Absent, Request::Absent]),
            current,
        }
    }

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
            Err(EffectRefusal::InterruptedLine)
        } else {
            Ok(())
        }
    }

    pub(crate) fn offer(
        &mut self,
        bank: &EffectBank,
        offer: EffectOffer,
        current: OfferCurrent,
    ) -> Result<EffectOfferResult, EffectRefusal> {
        let rule = bank.resolve(offer)?;
        let pending = &mut self.senders[rule.group].queue;
        Ok(rule.receive(pending, offer, current))
    }

    fn serve(&mut self, group: SoundGroup, reply: Request) -> Option<Request> {
        let write = self.senders[group].serve(reply);
        if let Some(request) = write {
            self.write_line(group, request);
        }
        write
    }

    fn write_line(&mut self, group: SoundGroup, request: Request) {
        self.request_lines = self
            .request_lines
            .map(|key, line| if key == group { request } else { line });
    }

    pub(crate) fn service(&mut self, opportunity: EffectService) -> EffectServiceResult {
        let unwritten = EffectServiceResult::default();
        SoundGroup::IN_TURN_ORDER
            .into_iter()
            .fold(unwritten, |map, key| self.served(map, key, opportunity))
    }

    fn served(
        &mut self,
        writes: EffectServiceResult,
        group: SoundGroup,
        opportunity: EffectService,
    ) -> EffectServiceResult {
        written(writes, group, self.service_group(group, opportunity))
    }

    fn service_group(&mut self, group: SoundGroup, opportunity: EffectService) -> Option<Request> {
        match opportunity {
            EffectService::Ordinary(replies) => self.serve(group, replies[group]),
            EffectService::Held => {
                self.senders[group].interrupt_delivery();
                self.write_line(group, Request::Absent);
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
        work.iter()
            .copied()
            .filter_map(|step| self.apply_effect(bank, step).transpose())
            .collect()
    }

    fn apply_effect(
        &mut self,
        bank: &EffectBank,
        step: EffectWork,
    ) -> Result<Option<EffectOfferResult>, EffectRefusal> {
        let current = self.current;
        match step {
            EffectWork::Offer(offer) => self.offer(bank, offer, current).map(Some),
            EffectWork::SampledOffer {
                offer,
                current: sample,
            } => self.offer(bank, offer, current.sampled(sample)).map(Some),
            EffectWork::Hold => Ok(self.switch_current(OfferCurrent {
                sounds: Sounds::Disabled,
                ..current
            })),
            EffectWork::Release => Ok(self.switch_current(OfferCurrent {
                sounds: Sounds::Enabled,
                ..current
            })),
            EffectWork::Demo(demo) => Ok(self.switch_current(OfferCurrent { demo, ..current })),
            EffectWork::Explosion(power_bomb) => Ok(self.switch_current(OfferCurrent {
                power_bomb,
                ..current
            })),
        }
    }

    const fn switch_current(&mut self, current: OfferCurrent) -> Option<EffectOfferResult> {
        self.current = current;
        None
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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
    pub const fn batch(self) -> EffectBatch {
        EffectBatch {
            sender: self,
            offers: Vec::new(),
        }
    }

    pub fn apply(&mut self, work: &[SenderWork]) -> Result<Vec<EffectOfferResult>, EffectRefusal> {
        let mut batch = self.clone().batch();
        for &step in work {
            batch.apply(step)?;
        }
        let (sender, reports) = batch.finish();
        self.state = sender.state;
        Ok(reports)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EffectBatch {
    sender: EffectSender,
    offers: Vec<EffectOfferResult>,
}

impl EffectBatch {
    fn apply(&mut self, step: SenderWork) -> Result<(), EffectRefusal> {
        match step {
            SenderWork::Effect(effect) => self.effect(effect)?,
            SenderWork::Service { group, reply } => {
                let _ = self.service_group(group, reply)?;
            }
            SenderWork::HeldService => {
                let _ = self.service(EffectService::Held)?;
            }
        }
        Ok(())
    }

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
        let write = self.sender.state.serve(group, reply);
        Ok(written(EffectServiceResult::default(), group, write))
    }

    #[must_use]
    pub fn finish(self) -> (EffectSender, Vec<EffectOfferResult>) {
        (self.sender, self.offers)
    }
}

fn written(
    writes: EffectServiceResult,
    group: SoundGroup,
    write: Option<Request>,
) -> EffectServiceResult {
    writes.map(|key, slot| if key == group { write } else { slot })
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
