use std::collections::{BTreeMap, VecDeque};

use serde::Deserialize;
use serde::de::value::{Error, StrDeserializer};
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

pub fn resolve(offer: EffectOffer, cue: CueId) -> EffectOfferResult {
    assert_eq!(offer, EffectOffer::usual(cue));
    let bank = EffectBank::new(ROWS).unwrap();
    EffectSender::new(&bank, OfferCurrent::ENABLED)
        .offer(offer)
        .unwrap()
}

pub type Queues = BTreeMap<SoundGroup, Vec<String>>;

#[derive(Deserialize)]
pub struct ReportRow(
    CueId,
    EffectOccasion,
    SoundGroup,
    u8,
    SoundsWaiting,
    OfferPermission,
    EffectDisposition,
);

impl ReportRow {
    fn receipt(&self) -> EffectOfferResult {
        let Self(cue, occasion, queue, allowance, waiting, permission, result) = *self;
        EffectOfferResult {
            cue,
            occasion,
            queue,
            allowance: CueAllowance::from_count(allowance).unwrap(),
            waiting,
            permission,
            result,
        }
    }
}

fn queue(row: &[String]) -> CueQueue {
    row.iter()
        .flat_map(|cues| {
            let (name, count) = match cues.split_once('*') {
                Some((name, count)) => (name, count.parse().expect("cue count")),
                None => (cues.as_str(), 1),
            };
            let cue = CueId::deserialize(StrDeserializer::<Error>::new(name)).expect(name);
            std::iter::repeat_n(cue, count)
        })
        .collect::<VecDeque<_>>()
        .try_into()
        .unwrap()
}

pub fn check_offers(
    offers: &[EffectOffer],
    reports: &[ReportRow],
    (before, after): (&Queues, &Queues),
) -> Vec<String> {
    let bank = EffectBank::new(ROWS).unwrap();
    let mut checkpoint = SenderCheckpoint::new(OfferCurrent::ENABLED);
    for (&group, seeds) in before {
        checkpoint.senders[group].queue = queue(seeds);
    }
    let mut sender = EffectSender::restore(&bank, checkpoint).unwrap();
    let work: Vec<_> = offers
        .iter()
        .copied()
        .map(EffectWork::Offer)
        .map(Into::into)
        .collect();
    let receipts = sender.apply(&work).unwrap();
    let expected = reports.iter().map(ReportRow::receipt).collect();
    let mut differences = Vec::new();
    crate::compare(
        &mut differences,
        ("Sound", "receipts"),
        &expected,
        &receipts,
    );
    for group in SoundGroup::IN_TURN_ORDER {
        let expected = queue(after.get(&group).map(Vec::as_slice).unwrap_or_default());
        let actual = &sender.state().senders[group].queue;
        let field = format!("{group:?} queue");
        crate::compare(&mut differences, ("Sound", &field), &expected, actual);
    }
    differences
}
