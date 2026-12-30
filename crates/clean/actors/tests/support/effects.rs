use std::collections::BTreeMap;

use serde::Deserialize;
use sound::{
    CueAllowance, CueId, CueQueue, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion,
    EffectOffer, EffectOfferResult, EffectSender, EffectWork, OfferCurrent, OfferPermission,
    SenderCheckpoint, SoundGroup, SoundsWaiting,
};

const fn usual(cue: CueId, queue: SoundGroup, allowance: CueAllowance) -> EffectBankRow {
    EffectBankRow::new(cue, queue, EffectOccasion::Usual, allowance)
}

const ROWS: [EffectBankRow; 8] = [
    usual(CueId::Footstep, SoundGroup::Contact, CueAllowance::Six),
    usual(CueId::Door, SoundGroup::Contact, CueAllowance::Six),
    usual(CueId::CeresBabyCry, SoundGroup::Contact, CueAllowance::Six),
    usual(CueId::TailSwish, SoundGroup::Contact, CueAllowance::Six),
    usual(CueId::RidleyRoar, SoundGroup::Ambient, CueAllowance::Six),
    usual(CueId::RidleyGetaway, SoundGroup::Ambient, CueAllowance::Six),
    usual(
        CueId::ShaftExplosion,
        SoundGroup::Ambient,
        CueAllowance::Six,
    ),
    usual(
        CueId::WarningStroke,
        SoundGroup::Ambient,
        CueAllowance::Three,
    ),
];

pub(crate) fn resolve(offer: EffectOffer, cue: CueId) -> EffectOfferResult {
    assert_eq!(offer, EffectOffer::usual(cue));
    let bank = EffectBank::new(&ROWS).unwrap();
    EffectSender::new(&bank, OfferCurrent::ENABLED)
        .offer(offer)
        .unwrap()
}

#[derive(Deserialize)]
pub(crate) struct ReportRow {
    cue: CueId,
    occasion: EffectOccasion,
    queue: SoundGroup,
    allowance: CueAllowance,
    waiting: SoundsWaiting,
    permission: OfferPermission,
    result: EffectDisposition,
}

impl ReportRow {
    const fn receipt(&self) -> EffectOfferResult {
        EffectOfferResult {
            cue: self.cue,
            occasion: self.occasion,
            queue: self.queue,
            allowance: self.allowance,
            waiting: self.waiting,
            permission: self.permission,
            result: self.result,
        }
    }
}

pub(crate) fn check_offers(
    offers: &[EffectOffer],
    reports: &[ReportRow],
    before: &BTreeMap<SoundGroup, CueQueue>,
    after: &BTreeMap<SoundGroup, CueQueue>,
) -> Vec<String> {
    let bank = EffectBank::new(&ROWS).unwrap();
    let mut checkpoint = SenderCheckpoint::new(OfferCurrent::ENABLED);
    for (&group, seeds) in before {
        checkpoint.senders[group].queue.clone_from(seeds);
    }
    let mut sender = EffectSender::restore(&bank, checkpoint).unwrap();
    let work = Vec::from_iter(
        offers
            .iter()
            .copied()
            .map(EffectWork::Offer)
            .map(Into::into),
    );
    let receipts = sender.apply(&work).unwrap();
    let expected = reports.iter().map(ReportRow::receipt).collect();
    let mut checks = crate::Checks {
        id: "Sound".to_owned(),
        failures: Vec::new(),
    };
    checks.compare("receipts", &expected, &receipts);
    for group in SoundGroup::IN_TURN_ORDER {
        let actual = &sender.state().senders[group].queue;
        let field = format!("{group:?} queue");
        match after.get(&group) {
            Some(expected_group) => checks.compare(&field, expected_group, actual),
            None => checks.compare(&field, &CueQueue::default(), actual),
        }
    }
    checks.failures
}
