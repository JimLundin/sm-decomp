use crate::intent::SpriteDraw;
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, Oam};
use crate::weapons_projectiles_bridge::{
    Fault, PowerContent, draw_pictures, picture_index, projectile_clip, screen_point,
};
use data::assets::projectile as asset;
use hud::{Ammo, Selectable, Selection};
use projectiles as w1;
use render::sprite::SpriteLayer;
use std::collections::BTreeMap;
use types::supplies::Stock;

const FLIGHT: &str = "cinematic-missile-flight";
const IMPACT: &str = "cinematic-missile-impact";
const EXHAUST: &str = "cinematic-missile-exhaust";

#[derive(serde::Serialize, Clone, Debug)]
pub struct Content {
    art: asset::IntroMissile,
    power: PowerContent,
    #[serde(skip)]
    model: w1::WeaponContent,
}

impl PartialEq for Content {
    fn eq(&self, other: &Self) -> bool {
        self.art == other.art && self.power == other.power
    }
}

impl Eq for Content {}

impl Content {
    pub fn new(art: asset::IntroMissile, power: PowerContent) -> Result<Self, Fault> {
        let asset::ClipEnd::RepeatFrom(_) = art.flight.end else {
            return Err(Fault::Content);
        };
        if art.impact.end != asset::ClipEnd::Remove || art.exhaust.is_empty() {
            return Err(Fault::Content);
        }
        let flight_clip = w1::ClipId(FLIGHT.to_owned());
        let impact_clip = w1::ClipId(IMPACT.to_owned());
        let exhaust_id = w1::TrailAppearanceId(EXHAUST.to_owned());
        let exhaust = art
            .exhaust
            .iter()
            .enumerate()
            .map(|(index, frame)| w1::ExhaustFrame {
                hold: frame.hold,
                picture: w1::PictureId(index.to_string()),
            })
            .collect();
        let missile = w1::MissileContent {
            damage: w1::Damage::new(art.damage.points()).ok_or(Fault::Content)?,
            clips: BTreeMap::from([
                (
                    flight_clip.clone(),
                    projectile_clip(&art.flight, &art.sheet, |_| Ok(Some(exhaust_id.clone())))?,
                ),
                (
                    impact_clip.clone(),
                    projectile_clip(&art.impact, &art.sheet, |_| Ok(None))?,
                ),
            ]),
            flight_clip,
            impact_clip,
            exhaust: BTreeMap::from([(
                exhaust_id,
                w1::ExhaustAppearance {
                    offset: w1::Offset {
                        x: i64::from(art.exhaust_offset.x),
                        y: i64::from(art.exhaust_offset.y),
                    },
                    frames: exhaust,
                },
            )]),
        };
        let model = w1::WeaponContent {
            beam: power.model().clone(),
            missile,
        };
        Ok(Self { art, power, model })
    }

    pub fn muzzle_for(&self, pose: player::pose::Pose) -> Result<w1::Muzzle, Fault> {
        self.power.muzzle_for(pose)
    }
}

pub struct Owners<'a> {
    pub stock: &'a mut Stock,
    pub selection: &'a mut Selection,
    pub protection: &'a mut u16,
}

pub const ITEM: Selectable = Selectable::Ammo(Ammo::Missiles);

pub struct Prepared {
    state: w1::State,
    output: w1::IntroFightUpdate,
}

pub(super) struct SpacedRelease {
    state: w1::State,
    turn: w1::SpacedWeaponsTurn,
}

impl SpacedRelease {
    pub(super) fn begin(state: &w1::State) -> Self {
        let mut state = state.clone();
        let turn = w1::space_discovery_release(&mut state);
        Self { state, turn }
    }

    pub(super) fn prepare<W: w1::World>(
        mut self,
        turn: w1::IntroFightTurn<'_, W>,
        supply: w1::MissileSupply,
    ) -> Result<Prepared, W::Refusal> {
        let output = self
            .turn
            .continue_release(turn, &mut self.state, supply)
            .map_err(w1::ContactRefusal::into_reason)?;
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
    release: w1::MissileRelease,
) -> w1::MissileSupply {
    w1::MissileSupply {
        release,
        selection: w1::MissileSelection::from_selection(selection.item(), selection.one_shot()),
        ammo: stock.count,
    }
}

impl Content {
    pub const fn turn<'a, W: w1::World>(
        &'a self,
        input: &'a w1::UpdateInput,
        rules: w1::Rules,
        world: &'a mut W,
    ) -> w1::IntroFightTurn<'a, W> {
        w1::IntroFightTurn::new(input, &self.model, rules, world)
    }
}

pub fn prepare<W: w1::World>(
    turn: w1::IntroFightTurn<'_, W>,
    state: &w1::State,
    supply: w1::MissileSupply,
) -> Result<Prepared, W::Refusal> {
    let mut state = state.clone();
    let output = turn
        .update(&mut state, supply)
        .map_err(w1::ContactRefusal::into_reason)?;
    Ok(Prepared { state, output })
}

impl Prepared {
    pub fn commit(
        self,
        state: &mut w1::State,
        owners: &mut Owners<'_>,
    ) -> Result<w1::IntroFightUpdate, Fault> {
        let mut stock = *owners.stock;
        let mut selection = *owners.selection;
        let mut protection = *owners.protection;
        for report in &self.output.events {
            apply_supply(report, &mut stock, &mut selection, &mut protection)?;
        }
        *owners.stock = stock;
        *owners.selection = selection;
        *owners.protection = protection;
        *state = self.state;
        Ok(self.output)
    }
}

fn apply_supply(
    report: &w1::Event,
    stock: &mut Stock,
    selection: &mut Selection,
    protection: &mut u16,
) -> Result<(), Fault> {
    match report {
        w1::Event::MissileDebit => *stock = stock.spent_one().ok_or(Fault::Applicability)?,
        w1::Event::ClearSelection => *selection = Selection::None,
        w1::Event::Protection(hold) => *protection = hold.0,
        w1::Event::PendingAimConsumed
        | w1::Event::PuffRequest { .. }
        | w1::Event::Trail { .. }
        | w1::Event::FireSound(_)
        | w1::Event::ImpactSound(_) => {}
    }
    Ok(())
}

pub fn hit(state: &mut w1::State, slot: w1::ShotSlot, content: &Content) -> bool {
    w1::encounter_hit(state, slot, &content.model.missile)
}

#[must_use]
pub const fn slot_id(slot: w1::ShotSlot) -> u8 {
    match slot {
        w1::ShotSlot::Slot0 => 0,
        w1::ShotSlot::Slot1 => 1,
        w1::ShotSlot::Slot2 => 2,
        w1::ShotSlot::Slot3 => 3,
        w1::ShotSlot::Slot4 => 4,
    }
}

#[must_use]
pub const fn slot_from_id(slot: u8) -> Option<w1::ShotSlot> {
    match slot {
        0 => Some(w1::ShotSlot::Slot0),
        1 => Some(w1::ShotSlot::Slot1),
        2 => Some(w1::ShotSlot::Slot2),
        3 => Some(w1::ShotSlot::Slot3),
        4 => Some(w1::ShotSlot::Slot4),
        _ => None,
    }
}

pub type WeaponDraws = [SpriteDraw; w1::INTRO_PRESENTATIONS];

pub fn draw_twice(
    state: &mut w1::State,
    view: w1::ScreenOrigin,
    content: &Content,
) -> Result<WeaponDraws, Fault> {
    let mut next = state.clone();
    let presentation = w1::intro_presentation(&mut next, view, &content.model.missile);
    let first = draw(presentation.first, content)?;
    let second = draw(presentation.second, content)?;
    *state = next;
    Ok([first, second])
}

fn draw(pictures: w1::IntroPictures, content: &Content) -> Result<SpriteDraw, Fault> {
    let mut draw = draw_pictures(&content.art.sheet, &pictures.missiles)?;
    for puff in pictures.exhaust {
        let index = picture_index(&puff.picture)?;
        let frame = content.art.exhaust.get(index).ok_or(Fault::Picture)?;
        draw.lone(screen_point(puff.screen), frame.look);
    }
    Ok(draw)
}

pub fn prepare_sprite_visits(visits: &[SpriteDraw]) -> Result<Oam, Refusal> {
    let mut batch = NmiBatch::default();
    batch.append_archived_visits(visits, SpriteLayer::SamusShots)?;
    batch.finalise_oam();
    Ok(batch.oam)
}
