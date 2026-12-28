use projectiles::Event;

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
    pub fn run<O: ShotOwner<Contact = Contacts::Item, Draw = Draw>>(
        self,
        owner: &mut O,
    ) -> Result<ShotWorkReport<O::ContactReceipt, O::DrawOutput>, O::Refusal> {
        let events = owner.update()?;
        let contacts = self
            .contacts
            .into_iter()
            .map(|contact| owner.contact(contact))
            .collect();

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
