use projectiles::Event;
use rooms::doors::{Report, RoomSound};
use sound::audio::Request;
use sound::{Offer, RumbleCue, RumbleHold, RumbleRelease, RumbleSender, RumbleTurn};

pub trait ShotOwner {
    type Contact;
    type ContactReceipt;
    type Draw;
    type DrawOutput;
    type Refusal;

    fn update(&mut self) -> Result<Vec<Event>, Self::Refusal>;

    fn contact(&mut self, contact: Self::Contact) -> Self::ContactReceipt;

    fn draw(&mut self, draw: Self::Draw) -> Result<Self::DrawOutput, Self::Refusal>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWork<Contacts, Draw> {
    pub contacts: Contacts,
    pub draw: Option<Draw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWorkReport<ContactReceipt, DrawOutput> {
    pub events: Vec<Event>,
    pub contacts: Vec<ContactReceipt>,
    pub drawing: Option<DrawOutput>,
}

impl<Contacts: IntoIterator, Draw> ShotWork<Contacts, Draw> {
    pub fn run<O>(
        self,
        owner: &mut O,
    ) -> Result<ShotWorkReport<O::ContactReceipt, O::DrawOutput>, O::Refusal>
    where
        O: ShotOwner<Contact = Contacts::Item, Draw = Draw>,
    {
        let events = owner.update()?;
        let mut contacts = Vec::new();
        for contact in self.contacts {
            contacts.push(owner.contact(contact));
        }
        let drawing = match self.draw {
            Some(draw) => Some(owner.draw(draw)?),
            None => None,
        };
        Ok(ShotWorkReport {
            events,
            contacts,
            drawing,
        })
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
