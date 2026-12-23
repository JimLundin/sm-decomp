use hud::HudEvent;
use player::appearance::{
    AppearanceContent, ButtonHold, Charge, PassageSpinOpportunity, PassageSpinRefusal, at_the_door,
    passage_spin_restart,
};
use player::{PlayerReport, PlayerSoundOffers, State};
use rooms::doors::{HerSound, PassageSoundPermission, Report};
use sound::{
    EffectBatch, EffectOffer, EffectOfferResult, EffectRefusal, EffectSender, EffectService,
    EffectServiceResult, EffectWork, PopulationSoundOffers, Request, SoundGroup,
};

pub struct PassageSoundAppearance<'a, A> {
    pub held: &'a State,
    pub shoot_held: ButtonHold,
    pub charge: Charge,
    pub content: &'a A,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomSoundRefusal {
    MissingAppearance(HerSound),
    SpinRestart(PassageSpinRefusal),
    Sender(EffectRefusal),
}

impl From<EffectRefusal> for RoomSoundRefusal {
    fn from(refusal: EffectRefusal) -> Self {
        Self::Sender(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, types::serde::Deserialize)]
#[serde(crate = "types::serde")]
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
    ) -> impl Iterator<Item = EffectOffer> + '_ {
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
        population.into_iter().flat_map(|sounds| {
            sounds
                .turns
                .into_iter()
                .chain(sounds.picture)
                .chain(sounds.late_room)
        })
    }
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

    pub(crate) fn population(
        &mut self,
        sounds: PopulationSoundOffers,
    ) -> Result<(), EffectRefusal> {
        offer_all(&mut self.sender, sounds.turns)?;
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
        let hud_clicks = hud.iter().filter_map(|event| match *event {
            HudEvent::Click(offer) => Some(offer),
            HudEvent::Switched { .. } => None,
        });
        offer_all(
            &mut self.sender,
            OrdinarySoundOffers::before_actor_picture(player, offers.warning, offers.held_drawing)
                .chain(self.picture)
                .chain(hud_clicks)
                .chain(self.late_room)
                .chain(OrdinarySoundOffers::late_population_offers(
                    offers.late_population,
                )),
        )?;
        service_room(self.sender, offers.service)
    }
}

fn offer_all(
    sender: &mut EffectBatch,
    offers: impl IntoIterator<Item = EffectOffer>,
) -> Result<(), EffectRefusal> {
    for offer in offers {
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
    let (finished_sender, offers) = sender.finish();
    Ok(RoomSoundReport {
        sender: finished_sender,
        offers,
        writes,
    })
}

pub struct PassageRoomSound<'a, A> {
    pub room: &'a Report,
    pub actors: &'a PopulationSoundOffers,
    pub drawing: Option<EffectOffer>,
    pub appearance: Option<PassageSoundAppearance<'a, A>>,
}

impl<A: AppearanceContent> PassageRoomSound<'_, A> {
    pub fn run(
        self,
        sender: EffectSender,
        service: RoomSoundService,
    ) -> Result<RoomSoundReport, RoomSoundRefusal> {
        let mut batch = sender.batch();
        if self.room.her_sound == Some(HerSound::AtTheDoor) {
            let at_entry = self
                .appearance
                .as_ref()
                .ok_or(RoomSoundRefusal::MissingAppearance(HerSound::AtTheDoor))?;
            offer_all(
                &mut batch,
                at_the_door(at_entry.held.figure, at_entry.shoot_held, at_entry.charge),
            )?;
        }
        offer_all(&mut batch, self.room.sound_offer)?;
        if self.room.sound_permission == Some(PassageSoundPermission::Hold) {
            batch.effect(EffectWork::Hold)?;
        }
        offer_all(
            &mut batch,
            self.actors
                .turns
                .iter()
                .copied()
                .chain(self.drawing)
                .chain(self.actors.picture.iter().copied())
                .chain(self.actors.late_room.iter().copied()),
        )?;
        if self.room.sound_permission == Some(PassageSoundPermission::Release) {
            batch.effect(EffectWork::Release)?;
        }
        if self.room.her_sound == Some(HerSound::SpinAgain) {
            let at_release = self
                .appearance
                .ok_or(RoomSoundRefusal::MissingAppearance(HerSound::SpinAgain))?;
            let restart = at_release
                .restart()
                .map_err(RoomSoundRefusal::SpinRestart)?;
            offer_all(&mut batch, restart)?;
        }
        Ok(service_room(batch, service)?)
    }
}

impl<A: AppearanceContent> PassageSoundAppearance<'_, A> {
    fn restart(&self) -> Result<Option<EffectOffer>, PassageSpinRefusal> {
        passage_spin_restart(
            PassageSpinOpportunity::Restart,
            self.held.figure,
            self.held.appearance.animation.progress,
            self.content,
        )
    }
}
