use hud::HudEvent;
use player::appearance::{
    AppearanceContent, ButtonHold, Charge, ClipProgress, Figure, PassageSpinOpportunity,
    PassageSpinRefusal, at_the_door, passage_spin_restart,
};
use player::{PlayerReport, PlayerSoundOffers};
use rooms::doors::{PassageSoundPermission, Report, SamusSound};
use serde::Deserialize;
use sound::{
    EffectBatch, EffectOffer, EffectOfferResult, EffectRefusal, EffectSender, EffectService,
    EffectServiceResult, EffectWork, PopulationSoundOffers, Request, SoundGroup,
};

pub struct PassageSoundAppearance<'a> {
    pub figure: Figure,
    pub progress: ClipProgress,
    pub shoot_held: ButtonHold,
    pub charge: Charge,
    pub content: AppearanceContent<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomSoundRefusal {
    MissingAppearance(SamusSound),
    SpinRestart(PassageSpinRefusal),
    Sender(EffectRefusal),
}

impl From<EffectRefusal> for RoomSoundRefusal {
    fn from(refusal: EffectRefusal) -> Self {
        Self::Sender(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum RoomSoundService {
    All(EffectService),
    Ambient(Request),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RoomSoundReport {
    pub sender: EffectSender,
    pub offers: Vec<EffectOfferResult>,
    pub writes: EffectServiceResult,
}

pub struct OrdinarySoundOffers {
    pub warning: Option<EffectOffer>,
    pub held_drawing: Option<EffectOffer>,
    pub late_population: Option<PopulationSoundOffers>,
    pub service: RoomSoundService,
}

impl OrdinarySoundOffers {
    fn before_actor_picture(
        player: Option<&PlayerReport>,
        warning: Option<EffectOffer>,
        held_drawing: Option<EffectOffer>,
    ) -> impl Iterator<Item = EffectOffer> {
        let sounds = match player {
            Some(report) => report.sound_offers,
            None => PlayerSoundOffers::NONE,
        };
        let touchdown = player
            .and_then(|report| report.outcome.as_ref())
            .into_iter()
            .flat_map(|motion| motion.touchdown_requests.iter().copied());
        sounds
            .selected_figure
            .into_iter()
            .chain(touchdown)
            .chain(sounds.palette)
            .chain(warning)
            .chain(sounds.drawing.or(held_drawing))
    }

    fn late_population_offers(
        population: Option<PopulationSoundOffers>,
    ) -> impl Iterator<Item = EffectOffer> {
        population.into_iter().flat_map(all_population_offers)
    }
}

fn all_population_offers(sounds: PopulationSoundOffers) -> Vec<EffectOffer> {
    [sounds.turns, sounds.picture, sounds.late_room].concat()
}

#[derive(Debug, PartialEq, Eq)]
pub struct RoomSound {
    sender: EffectBatch,
    picture: Vec<EffectOffer>,
    late_room: Vec<EffectOffer>,
}

impl RoomSound {
    #[must_use]
    pub const fn new(sender: EffectSender) -> Self {
        Self {
            sender: sender.batch(),
            picture: Vec::new(),
            late_room: Vec::new(),
        }
    }

    pub(crate) fn weapons(&mut self, events: &[projectiles::Event]) -> Result<(), EffectRefusal> {
        for offer in events.iter().filter_map(weapon_offer) {
            let _ = self.sender.offer(offer)?;
        }
        Ok(())
    }

    pub(crate) fn population(
        &mut self,
        sounds: PopulationSoundOffers,
    ) -> Result<(), EffectRefusal> {
        offer_all(&mut self.sender, &sounds.turns)?;
        self.picture = sounds.picture;
        self.late_room = sounds.late_room;
        Ok(())
    }

    pub(crate) const fn player(&mut self) -> &mut EffectBatch {
        &mut self.sender
    }

    pub fn finish(
        mut self,
        player: Option<&PlayerReport>,
        hud: &[HudEvent],
        offers: OrdinarySoundOffers,
    ) -> Result<RoomSoundReport, EffectRefusal> {
        let hud_clicks = hud.iter().filter_map(|event| match event {
            &HudEvent::Click(offer) => Some(offer),

            HudEvent::Switched { .. } => None,
        });
        let room_offers: Vec<EffectOffer> =
            OrdinarySoundOffers::before_actor_picture(player, offers.warning, offers.held_drawing)
                .chain(self.picture)
                .chain(hud_clicks)
                .chain(self.late_room)
                .chain(OrdinarySoundOffers::late_population_offers(
                    offers.late_population,
                ))
                .collect();
        offer_all(&mut self.sender, &room_offers)?;
        service_room(self.sender, offers.service)
    }
}

const fn weapon_offer(event: &projectiles::Event) -> Option<EffectOffer> {
    use projectiles::Event;
    match event {
        Event::FireSound { offer, .. } | Event::ImpactSound { offer, .. } => Some(*offer),
        Event::Protection(_)
        | Event::PendingAimConsumed
        | Event::Trail { .. }
        | Event::MissileDebit
        | Event::ClearSelection
        | Event::PuffRequest { .. } => None,
    }
}

fn offer_all(sender: &mut EffectBatch, offers: &[EffectOffer]) -> Result<(), EffectRefusal> {
    for &offer in offers {
        let _ = sender.offer(offer)?;
    }
    Ok(())
}

fn service_room(
    mut sender: EffectBatch,
    service: RoomSoundService,
) -> Result<RoomSoundReport, EffectRefusal> {
    let writes = match service {
        RoomSoundService::All(opportunity) => sender.service(opportunity)?,
        RoomSoundService::Ambient(reply) => sender.service_group(SoundGroup::Ambient, reply)?,
    };
    Ok(RoomSoundReport {
        sender: sender.sender,
        offers: sender.offers,
        writes,
    })
}

pub struct PassageRoomSound {
    pub actors: PopulationSoundOffers,
    pub drawing: Option<EffectOffer>,
    pub service: RoomSoundService,
}

impl PassageRoomSound {
    pub fn run(
        self,
        sender: EffectSender,
        room: &Report,
        appearance: Option<PassageSoundAppearance<'_>>,
    ) -> Result<RoomSoundReport, RoomSoundRefusal> {
        let mut batch = sender.batch();
        if room.samus_sound == Some(SamusSound::AtTheDoor) {
            let at_entry = appearance
                .as_ref()
                .ok_or(RoomSoundRefusal::MissingAppearance(SamusSound::AtTheDoor))?;
            offer_all(
                &mut batch,
                at_the_door(at_entry.figure, at_entry.shoot_held, at_entry.charge).as_slice(),
            )?;
        }
        let Self {
            actors,
            drawing,
            service,
        } = self;
        offer_passage_room(&mut batch, room, actors, drawing)?;
        if room.samus_sound == Some(SamusSound::SpinAgain) {
            let at_release =
                appearance.ok_or(RoomSoundRefusal::MissingAppearance(SamusSound::SpinAgain))?;
            let restart = passage_spin_restart(
                PassageSpinOpportunity::Restart,
                at_release.figure,
                at_release.progress,
                &at_release.content,
            )
            .map_err(RoomSoundRefusal::SpinRestart)?;
            offer_all(&mut batch, restart.as_slice())?;
        }
        Ok(service_room(batch, service)?)
    }
}

fn offer_passage_room(
    batch: &mut EffectBatch,
    room: &Report,
    actors: PopulationSoundOffers,
    drawing: Option<EffectOffer>,
) -> Result<(), EffectRefusal> {
    offer_all(batch, room.sound_offer.as_slice())?;
    if room.sound_permission == Some(PassageSoundPermission::Hold) {
        batch.effect(EffectWork::Hold)?;
    }
    let room_offers: Vec<EffectOffer> = actors
        .turns
        .into_iter()
        .chain(drawing)
        .chain(actors.picture)
        .chain(actors.late_room)
        .collect();
    offer_all(batch, &room_offers)?;
    if room.sound_permission == Some(PassageSoundPermission::Release) {
        batch.effect(EffectWork::Release)?;
    }
    Ok(())
}
