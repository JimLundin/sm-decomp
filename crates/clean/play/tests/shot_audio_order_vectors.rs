#![cfg(test)]

use play::{ShotOwner, ShotWork, ShotWorkReport, room_sound_work};
use projectiles::{Event, FrameWord, ShotSlot};
use rooms::doors::{Report, RoomSound};
use serde::Deserialize;
use sound::audio::Request;
use sound::{CueId, RumbleCue, RumbleSender, Sounds};
use types::set_of;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    shot_work: Vec<ShotVector>,
    room_sound_work: Vec<RoomSoundVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Source {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Refused {
    Update,
    Draw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "actor_consumed_shot")]
    _actor_consumed_shot: Option<bool>,
    #[serde(rename = "flying_picture")]
    _flying_picture: Option<bool>,
    #[serde(default)]
    contacts: Vec<u8>,
    draw: Option<bool>,
    refusal: Option<Refused>,
    #[serde(default)]
    visits: Vec<String>,
}

impl ShotVector {
    fn draws(&self) -> bool {
        if let Some(draw) = self.draw {
            return draw;
        }
        self.visits.iter().any(|visit| visit == "Draw")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomSoundVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "permission_restored")]
    _permission_restored: Option<u32>,
    #[serde(rename = "first_presentation")]
    _first_presentation: Option<u32>,
    permission_before: Option<bool>,
    cue: Option<bool>,
    release: Option<bool>,
    service: Option<bool>,
    offer_admitted: Option<bool>,
    permission_after: Option<bool>,
    #[serde(rename = "visits")]
    _visits: Option<Vec<String>>,
}

fn vectors() -> VectorFile {
    let text = vector_file::read("shot-audio-order").expect("expected the shot and sound vectors");
    toml::from_str(&text).expect("expected the vectors to parse")
}

const UPDATE_EVENT: Event = Event::Protection(FrameWord(1));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AdmittedContact {
    index: u8,
    consumes: Option<ShotSlot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContactReceipt {
    index: u8,
    consumed: Option<ShotSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Drawing {
    after: Vec<ShotSlot>,
}

struct Owner {
    refusal: Option<Refused>,
    visits: Vec<String>,
    consumed: Vec<ShotSlot>,
}

impl ShotOwner for Owner {
    type Contact = AdmittedContact;
    type ContactReceipt = ContactReceipt;
    type Draw = ();
    type DrawOutput = Drawing;
    type Refusal = Refused;

    fn update(&mut self) -> Result<Vec<Event>, Refused> {
        self.visits.push("Update".to_owned());
        match self.refusal {
            Some(Refused::Update) => Err(Refused::Update),
            Some(Refused::Draw) | None => Ok(vec![UPDATE_EVENT]),
        }
    }

    fn contact(&mut self, contact: AdmittedContact) -> ContactReceipt {
        self.visits.push(format!("Contact{}", contact.index));
        self.consumed.extend(contact.consumes);
        ContactReceipt {
            index: contact.index,
            consumed: contact.consumes,
        }
    }

    fn draw(&mut self, (): ()) -> Result<Drawing, Refused> {
        self.visits.push("Draw".to_owned());
        match self.refusal {
            Some(Refused::Draw) => Err(Refused::Draw),
            Some(Refused::Update) | None => Ok(Drawing {
                after: self.consumed.clone(),
            }),
        }
    }
}

fn consumes(index: u8) -> Option<ShotSlot> {
    if index == 0 {
        Some(ShotSlot::Slot0)
    } else {
        None
    }
}

type ShotResult = Result<ShotWorkReport<ContactReceipt, Drawing>, Refused>;

fn run_shot(contacts: &[u8], draw: Option<()>, refusal: Option<Refused>) -> (Owner, ShotResult) {
    let mut owner = Owner {
        refusal,
        visits: Vec::new(),
        consumed: Vec::new(),
    };
    let work = ShotWork {
        contacts: contacts.iter().map(|&index| AdmittedContact {
            index,
            consumes: consumes(index),
        }),
        draw,
    };
    let result = work.run(&mut owner);
    (owner, result)
}

#[test]
fn each_constructed_shot_visits_update_contacts_in_order_then_draw() {
    let file = vectors();
    for row in file
        .shot_work
        .iter()
        .filter(|row| row.source == Source::Constructed)
    {
        let id = &row.id;
        let draw = if row.draws() { Some(()) } else { None };
        let (owner, result) = run_shot(&row.contacts, draw, row.refusal);
        assert_eq!(owner.visits, row.visits, "{id}: visits");
        assert_eq!(result.as_ref().err().copied(), row.refusal, "{id}: refusal");
        let Ok(report) = result else { continue };
        assert_eq!(report.events, vec![UPDATE_EVENT], "{id}: update events");
        let receipts: Vec<_> = row
            .contacts
            .iter()
            .map(|&index| ContactReceipt {
                index,
                consumed: consumes(index),
            })
            .collect();
        assert_eq!(report.contacts, receipts, "{id}: contact receipts in order");
        let drawing = if row.draws() {
            Some(Drawing {
                after: owner.consumed.clone(),
            })
        } else {
            None
        };
        assert_eq!(report.drawing, drawing, "{id}: drawing after the contacts");
    }
}

#[test]
fn a_refused_draw_reaches_the_caller_after_the_contacts() {
    let (owner, result) = run_shot(&[1, 0], Some(()), Some(Refused::Draw));
    assert_eq!(owner.visits, ["Update", "Contact1", "Contact0", "Draw"]);
    assert_eq!(owner.consumed, [ShotSlot::Slot0]);
    assert_eq!(result.err(), Some(Refused::Draw));
}

fn service_reply(row: &RoomSoundVector) -> Option<Request> {
    match row.service {
        Some(true) => Some(Request::Absent),
        Some(false) | None => None,
    }
}

fn sender_before(row: &RoomSoundVector) -> RumbleSender {
    let mut sender = RumbleSender::ready(Sounds::from(row.permission_before.unwrap_or(true)));
    if row.service == Some(true) {
        sender.sender.queue = std::iter::once(CueId::ShaftExplosion)
            .collect::<std::collections::VecDeque<_>>()
            .try_into()
            .expect("one cue fits the queue");
    }
    sender
}

fn rooms_report(row: &RoomSoundVector) -> Report {
    let mut report = Report::play();
    if row.release == Some(true) {
        report.room_sounds = set_of([RoomSound::LetThrough]);
    }
    report
}

#[test]
fn each_constructed_room_sound_turn_goes_to_the_carried_sender() {
    let file = vectors();
    for row in file
        .room_sound_work
        .iter()
        .filter(|row| row.source == Source::Constructed)
    {
        let id = &row.id;
        let mut sender = sender_before(row);
        let queued_before = sender.sender.queue.len();
        let cue = RumbleCue::from(row.cue.unwrap_or(false));
        let reply = service_reply(row);
        let offer = room_sound_work(&mut sender, &rooms_report(row), cue, reply);
        assert_eq!(
            offer.is_some(),
            cue == RumbleCue::Burst,
            "{id}: offer generated"
        );
        if let Some(admitted) = row.offer_admitted {
            let queued = sender.sender.queue.cues().contains(&CueId::ShaftExplosion);
            assert_eq!(queued, admitted, "{id}: offer admitted");
        }
        if let Some(after) = row.permission_after {
            assert_eq!(
                sender.permission,
                Sounds::from(after),
                "{id}: permission after"
            );
        }
        if reply.is_some() {
            assert_eq!(
                sender.request,
                Request::Cue(CueId::ShaftExplosion),
                "{id}: served"
            );
            assert_eq!(
                sender.sender.queue.len(),
                queued_before - 1,
                "{id}: served once"
            );
        }
    }
}

#[test]
fn a_hold_disables_the_offer_of_the_same_turn() {
    let mut sender = RumbleSender::ready(Sounds::Enabled);
    let mut report = Report::play();
    report.room_sounds = set_of([RoomSound::Silence, RoomSound::Held]);
    let offer = room_sound_work(&mut sender, &report, RumbleCue::Burst, None);
    assert!(offer.is_some());
    assert!(sender.sender.queue.is_empty());
    assert_eq!(sender.permission, Sounds::Disabled);
}
