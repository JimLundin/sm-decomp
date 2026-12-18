use projectiles::{Event, ShotSlot};
use rooms::doors::{Report, RoomSound};
use sound::audio::Request;
use sound::{Offer, RumbleCue, RumbleHold, RumbleRelease, RumbleSender, RumbleTurn};

pub trait ShotOwner {
    type Contact;
    type Draw;
    type Refusal;

    fn update(&mut self) -> Result<Vec<Event>, Self::Refusal>;

    fn contact(&mut self, contact: Self::Contact) -> Option<ShotSlot>;

    fn draw(&mut self, draw: Self::Draw) -> Result<(), Self::Refusal>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWork<Contacts, Draw> {
    pub contacts: Contacts,
    pub draw: Option<Draw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWorkReport {
    pub events: Vec<Event>,
    pub consumed: Vec<Option<ShotSlot>>,
}

impl<Contacts: IntoIterator, Draw> ShotWork<Contacts, Draw> {
    pub fn run<O>(self, owner: &mut O) -> Result<ShotWorkReport, O::Refusal>
    where
        O: ShotOwner<Contact = Contacts::Item, Draw = Draw>,
    {
        let events = owner.update()?;
        let consumed = self
            .contacts
            .into_iter()
            .map(|contact| owner.contact(contact))
            .collect();
        if let Some(draw) = self.draw {
            owner.draw(draw)?;
        }
        Ok(ShotWorkReport { events, consumed })
    }
}

pub fn room_sound_work(
    sender: &mut RumbleSender,
    report: &Report,
    cue: RumbleCue,
    reply: Option<Request>,
) -> Option<Offer> {
    sender.turn(RumbleTurn {
        hold: RumbleHold::from(report.room_sounds[RoomSound::Held]),
        cue,
        release: RumbleRelease::from(report.room_sounds[RoomSound::LetThrough]),
        reply,
    })
}
