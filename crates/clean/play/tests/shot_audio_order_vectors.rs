#![cfg(test)]

use play::{ShotOwner, ShotWork, room_sound_work};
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
        self.draw
            .unwrap_or_else(|| self.visits.iter().any(|visit| visit == "Draw"))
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
    visits: Option<Vec<String>>,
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

struct Owner {
    refusal: Option<Refused>,
    visits: Vec<String>,
    consumed: Vec<ShotSlot>,
    drawn_after: Option<Vec<ShotSlot>>,
}

impl ShotOwner for Owner {
    type Contact = AdmittedContact;
    type Draw = ();
    type Refusal = Refused;

    fn update(&mut self) -> Result<Vec<Event>, Refused> {
        self.visits.push("Update".to_owned());
        match self.refusal {
            Some(Refused::Update) => Err(Refused::Update),
            _ => Ok(vec![UPDATE_EVENT]),
        }
    }

    fn contact(&mut self, contact: AdmittedContact) -> Option<ShotSlot> {
        self.visits.push(format!("Contact{}", contact.index));
        self.consumed.extend(contact.consumes);
        contact.consumes
    }

    fn draw(&mut self, (): ()) -> Result<(), Refused> {
        self.visits.push("Draw".to_owned());
        self.drawn_after = Some(self.consumed.clone());
        match self.refusal {
            Some(Refused::Draw) => Err(Refused::Draw),
            _ => Ok(()),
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

fn run_shot(
    contacts: &[u8],
    draw: Option<()>,
    refusal: Option<Refused>,
) -> (Owner, Result<play::ShotWorkReport, Refused>) {
    let mut owner = Owner {
        refusal,
        visits: Vec::new(),
        consumed: Vec::new(),
        drawn_after: None,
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
        let (owner, result) = run_shot(&row.contacts, row.draws().then_some(()), row.refusal);
        assert_eq!(owner.visits, row.visits, "{id}: visits");
        assert_eq!(result.as_ref().err().copied(), row.refusal, "{id}: refusal");
        let Ok(report) = result else { continue };
        assert_eq!(report.events, vec![UPDATE_EVENT], "{id}: update events");
        let consumed: Vec<_> = row.contacts.iter().map(|&index| consumes(index)).collect();
        assert_eq!(report.consumed, consumed, "{id}: contact results in order");
        if row.draws() {
            assert_eq!(
                owner.drawn_after,
                Some(owner.consumed.clone()),
                "{id}: the draw reads the post-contact context"
            );
        }
    }
}

#[test]
fn a_refused_draw_reaches_the_caller_after_the_contacts() {
    let (owner, result) = run_shot(&[0, 1], Some(()), Some(Refused::Draw));
    assert_eq!(owner.visits, ["Update", "Contact0", "Contact1", "Draw"]);
    assert_eq!(result.err(), Some(Refused::Draw));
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
        let reply = row
            .service
            .and_then(|service| service.then_some(Request::Absent));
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
        if let Some(visits) = &row.visits {
            assert_eq!(visits, &["Sender"], "{id}: one sender visit");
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
