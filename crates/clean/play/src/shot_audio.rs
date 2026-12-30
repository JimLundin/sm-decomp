use projectiles::Event;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWork<Contacts, Draw> {
    pub contacts: Contacts,
    pub draw: Option<Draw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatedShot<Contacts, Draw> {
    pub events: Vec<Event>,
    pub work: ShotWork<Contacts, Draw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactedShot<ContactReceipt, Draw> {
    pub events: Vec<Event>,
    pub contacts: Vec<ContactReceipt>,
    pub draw: Option<Draw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotWorkReport<ContactReceipt, DrawOutput> {
    pub events: Vec<Event>,
    pub contacts: Vec<ContactReceipt>,
    pub drawing: Option<DrawOutput>,
}

impl<Contacts, Draw> ShotWork<Contacts, Draw> {
    pub fn update<Refusal>(
        self,
        update: impl FnOnce() -> Result<Vec<Event>, Refusal>,
    ) -> Result<UpdatedShot<Contacts, Draw>, Refusal> {
        Ok(UpdatedShot {
            events: update()?,
            work: self,
        })
    }
}

impl<Contacts: IntoIterator, Draw> UpdatedShot<Contacts, Draw> {
    pub fn contact<ContactReceipt>(
        self,
        contact: impl FnMut(Contacts::Item) -> ContactReceipt,
    ) -> ContactedShot<ContactReceipt, Draw> {
        let Self {
            events,
            work: ShotWork { contacts, draw },
        } = self;
        ContactedShot {
            events,
            contacts: contacts.into_iter().map(contact).collect(),
            draw,
        }
    }
}

impl<ContactReceipt, Draw> ContactedShot<ContactReceipt, Draw> {
    pub fn draw<DrawOutput, Refusal>(
        self,
        draw: impl FnOnce(Draw) -> Result<DrawOutput, Refusal>,
    ) -> Result<ShotWorkReport<ContactReceipt, DrawOutput>, Refusal> {
        let Self {
            events,
            contacts,
            draw: requested,
        } = self;
        Ok(ShotWorkReport {
            events,
            contacts,
            drawing: requested.map(draw).transpose()?,
        })
    }
}
