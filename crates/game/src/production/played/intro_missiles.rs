use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, Oam};
use crate::weapons_projectiles_bridge::{
    Fault, PowerContent, draw_pictures, projectile_clip, screen_point,
};
use data::assets::projectile;
use hud::{Ammo, Selectable, Selection};
use render::sprite::SpriteLayer;
use std::collections::BTreeMap;
use types::supplies::Stock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub(in crate::production) sprites: render::budget::Rules,
    art: projectile::IntroMissile,
    power: PowerContent,
    model: projectiles::WeaponContent,
}

#[derive(serde::Serialize)]
struct ContentWire<'content> {
    sprites: render::budget::Rules,
    art: &'content projectile::IntroMissile,
    power: &'content PowerContent,
}

impl serde::Serialize for Content {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ContentWire {
            sprites: self.sprites,
            art: &self.art,
            power: &self.power,
        }
        .serialize(serializer)
    }
}

fn exhaust_frame(
    index: usize,
    frame: projectile::ExhaustFrame,
) -> Result<projectiles::ExhaustFrame, Fault> {
    Ok(projectiles::ExhaustFrame {
        hold: frame.hold,
        picture: projectiles::PictureId(u16::try_from(index).map_err(|_| Fault::Picture)?),
    })
}

fn missile_content(art: &projectile::IntroMissile) -> Result<projectiles::MissileContent, Fault> {
    let flight_clip = projectiles::ClipId::CinematicMissileFlight;
    let impact_clip = projectiles::ClipId::CinematicMissileImpact;
    let exhaust_id = projectiles::TrailAppearanceId::CinematicMissileExhaust;
    let exhaust = Result::from_iter(
        art.exhaust
            .iter()
            .copied()
            .enumerate()
            .map(|(index, frame)| exhaust_frame(index, frame)),
    )?;
    let flight = projectile_clip(&art.flight, &art.sheet, |_| Ok(Some(exhaust_id)))?;
    let impact = projectile_clip(&art.impact, &art.sheet, |_| Ok(None))?;
    Ok(projectiles::MissileContent {
        damage: art.damage,
        clips: BTreeMap::from([
            (projectiles::ClipId::CinematicMissileFlight, flight),
            (projectiles::ClipId::CinematicMissileImpact, impact),
        ]),
        flight_clip,
        impact_clip,
        exhaust: BTreeMap::from([(
            projectiles::TrailAppearanceId::CinematicMissileExhaust,
            projectiles::ExhaustAppearance {
                offset: projectiles::Offset {
                    x: i64::from(art.exhaust_offset.x),
                    y: i64::from(art.exhaust_offset.y),
                },
                frames: exhaust,
            },
        )]),
    })
}

impl Content {
    pub fn new(art: projectile::IntroMissile, power: PowerContent) -> Result<Self, Fault> {
        let projectiles::ClipEnding::RepeatFrom(_) = art.flight.end else {
            return Err(Fault::Content);
        };
        if art.impact.end == projectiles::ClipEnding::Remove && !art.exhaust.is_empty() {
            let missile = missile_content(&art)?;
            let model = projectiles::WeaponContent {
                beam: power.model().clone(),
                missile,
            };
            Ok(Self {
                sprites: render::budget::Rules::REFERENCE,
                art,
                power,
                model,
            })
        } else {
            Err(Fault::Content)
        }
    }

    #[must_use]
    pub fn with_sprites(self, sprites: render::budget::Rules) -> Self {
        Self { sprites, ..self }
    }

    pub fn muzzle_for(&self, pose: player::pose::Pose) -> Result<projectiles::Muzzle, Fault> {
        self.power.muzzle_for(pose)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    pub stock: Stock,
    pub selection: Selection,
    pub protection: u16,
}

pub struct Committed {
    pub update: projectiles::IntroFightUpdate,
    pub supply: Supply,
}

pub const ITEM: Selectable = Selectable::Ammo(Ammo::Missiles);

pub struct Prepared {
    state: projectiles::State,
    output: projectiles::IntroFightUpdate,
}

#[derive(Clone, Copy)]
pub(super) struct NoTerrain;

impl projectiles::World for NoTerrain {
    type Refusal = super::intro::Fault;

    fn contact_cell(
        &mut self,
        _: &projectiles::Contact,
        _: u16,
    ) -> Result<projectiles::ContactResponse, super::intro::Fault> {
        Err(super::intro::Fault::IntroShotContact)
    }
    fn contact_point(
        &mut self,
        _: projectiles::ShotSlot,
        _: types::Pair<u16>,
    ) -> Result<projectiles::ContactResponse, super::intro::Fault> {
        Err(super::intro::Fault::IntroShotContact)
    }
}

pub(super) struct SpacedRelease {
    state: projectiles::State,
    turn: projectiles::SpacedWeaponsTurn,
}

impl SpacedRelease {
    pub(super) fn begin(state: &projectiles::State) -> Self {
        let mut updated = state.clone();
        let turn = projectiles::space_discovery_release(&mut updated);
        Self {
            state: updated,
            turn,
        }
    }

    pub(super) fn prepare(
        mut self,
        turn: projectiles::IntroFightTurn<'_, NoTerrain>,
        supply: projectiles::MissileSupply,
    ) -> Result<Prepared, super::intro::Fault> {
        let output = self
            .turn
            .continue_release(turn, &mut self.state, supply)
            .map_err(projectiles::ContactRefusal::into_reason)?;
        Ok(Prepared {
            state: self.state,
            output,
        })
    }
}

#[must_use]
pub const fn missile_supply(
    stock: Stock,
    selection: Selection,
    release: projectiles::MissileRelease,
) -> projectiles::MissileSupply {
    projectiles::MissileSupply {
        release,
        selection: selection.missile_selection(),
        ammo: stock.count,
    }
}

impl Content {
    pub const fn weapons(&self) -> &projectiles::WeaponContent {
        &self.model
    }
}

pub fn prepare<Refusal>(
    state: &projectiles::State,
    update: impl FnOnce(
        &mut projectiles::State,
    )
        -> Result<projectiles::IntroFightUpdate, projectiles::ContactRefusal<Refusal>>,
) -> Result<Prepared, Refusal> {
    let mut next_state = state.clone();
    let output = update(&mut next_state).map_err(projectiles::ContactRefusal::into_reason)?;
    Ok(Prepared {
        state: next_state,
        output,
    })
}

impl Prepared {
    pub fn commit(self, state: &mut projectiles::State, held: Supply) -> Result<Committed, Fault> {
        let supply = self.output.events.iter().try_fold(held, Supply::apply)?;
        state.commit(self.state);
        Ok(Committed {
            update: self.output,
            supply,
        })
    }
}

impl Supply {
    fn apply(self, event: &projectiles::Event) -> Result<Self, Fault> {
        Ok(match event {
            projectiles::Event::MissileDebit => Self {
                stock: self.stock.spent_one().ok_or(Fault::Applicability)?,
                ..self
            },
            projectiles::Event::ClearSelection => Self {
                selection: Selection::None,
                ..self
            },
            &projectiles::Event::Protection(collision::ProtectionFrames(hold)) => Self {
                protection: hold,
                ..self
            },
            projectiles::Event::PendingAimConsumed
            | projectiles::Event::PuffRequest { .. }
            | projectiles::Event::Trail { .. }
            | projectiles::Event::FireSound { .. }
            | projectiles::Event::ImpactSound { .. } => self,
        })
    }
}

pub fn hit(
    state: &mut projectiles::State,
    slot: projectiles::ShotSlot,
    content: &Content,
) -> Result<(), projectiles::BurstRefusal> {
    projectiles::encounter_hit(state, slot, &content.model.missile)
}

#[must_use]
pub const fn slot_id(slot: projectiles::ShotSlot) -> u8 {
    match slot {
        projectiles::ShotSlot::Slot0 => 0,
        projectiles::ShotSlot::Slot1 => 1,
        projectiles::ShotSlot::Slot2 => 2,
        projectiles::ShotSlot::Slot3 => 3,
        projectiles::ShotSlot::Slot4 => 4,
    }
}

#[must_use]
pub const fn slot_from_id(slot: u8) -> Option<projectiles::ShotSlot> {
    match slot {
        0 => Some(projectiles::ShotSlot::Slot0),
        1 => Some(projectiles::ShotSlot::Slot1),
        2 => Some(projectiles::ShotSlot::Slot2),
        3 => Some(projectiles::ShotSlot::Slot3),
        4 => Some(projectiles::ShotSlot::Slot4),
        _ => None,
    }
}

pub fn draw_twice(
    state: &mut projectiles::State,
    view: projectiles::ScreenOrigin,
    content: &Content,
) -> Result<[Vec<render::sprite::SpriteDrawRequest>; projectiles::INTRO_PRESENTATIONS], Fault> {
    let mut next = state.clone();
    let presentation = projectiles::intro_presentation(&mut next, view, &content.model.missile);
    let first = draw(presentation.first, content)?;
    let second = draw(presentation.second, content)?;
    state.commit(next);
    Ok([first, second])
}

fn draw(
    pictures: projectiles::IntroPictures,
    content: &Content,
) -> Result<Vec<render::sprite::SpriteDrawRequest>, Fault> {
    let mut draw = draw_pictures(&content.art.sheet, &pictures.missiles)?;
    for puff in pictures.exhaust {
        let projectiles::PictureId(picture) = puff.picture;
        let index = usize::from(picture);
        let frame = content.art.exhaust.get(index).ok_or(Fault::Picture)?;
        draw.push(
            crate::exact::sprites::requests::lone(
                SpriteLayer::SamusShots,
                screen_point(puff.screen),
                frame.look,
            )
            .ok_or(Fault::Picture)?,
        );
    }
    Ok(draw)
}

pub fn prepare_sprite_visits(
    visits: &[Vec<render::sprite::SpriteDrawRequest>],
    rules: render::budget::Rules,
) -> Result<Oam, Refusal> {
    let mut batch = NmiBatch {
        sprites: render::budget::Cursor::start(rules),
        ..NmiBatch::default()
    };
    let requests = visits.iter().flatten().cloned().collect::<Vec<_>>();
    let order = render::sprite::SpriteFrameOrder::only(SpriteLayer::SamusShots);
    let _ = batch.compose_frame(&data::assets::actors::BASE_COLOURS, &order, &requests)?;
    Ok(batch.oam)
}
