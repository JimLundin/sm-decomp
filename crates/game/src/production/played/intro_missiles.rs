use crate::intent::SpriteDraw;
use crate::weapons_projectiles_bridge::{
    Fault, PowerContent, draw_pictures, picture_index, projectile_clip, screen_point,
};
use data::assets::projectile as asset;
use hud::{Ammo, Selectable, Selection};
use projectiles as w1;
use std::collections::BTreeMap;
use types::supplies::Stock;

const FLIGHT: &str = "cinematic-missile-flight";
const IMPACT: &str = "cinematic-missile-impact";
const EXHAUST: &str = "cinematic-missile-exhaust";

#[derive(Clone, Debug)]
pub struct Content {
    art: asset::IntroMissile,
    power: PowerContent,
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

    pub(super) fn prepare(
        mut self,
        input: &w1::UpdateInput,
        (stock, selected): (Stock, Selection),
        eligible: bool,
        content: &Content,
        world: &mut impl w1::World,
    ) -> Prepared {
        let output = self.turn.continue_release(
            &mut self.state,
            input,
            missile_supply(stock, selected, eligible),
            &content.model,
            w1::Rules::REFERENCE,
            world,
        );
        Prepared {
            state: self.state,
            output,
        }
    }
}

fn missile_supply(stock: Stock, selection: Selection, eligible: bool) -> w1::MissileSupply {
    w1::MissileSupply {
        eligible,
        selected: selection.item() == Some(ITEM),
        ammo: stock.count,
        cancel_after_shot: selection.one_shot().is_some(),
    }
}

pub fn prepare(
    state: &w1::State,
    input: &w1::UpdateInput,
    (stock, selection): (Stock, Selection),
    eligible: bool,
    content: &Content,
    rules: w1::Rules,
    world: &mut impl w1::World,
) -> Prepared {
    let mut state = state.clone();
    let output = w1::update_intro_fight(
        &mut state,
        input,
        missile_supply(stock, selection, eligible),
        &content.model,
        rules,
        world,
    );
    Prepared { state, output }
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
            match report {
                w1::Event::MissileDebit => {
                    stock = stock.spent_one().ok_or(Fault::Applicability)?;
                }
                w1::Event::ClearSelection => selection = Selection::None,
                w1::Event::Protection(hold) => protection = hold.0,
                w1::Event::PendingAimConsumed
                | w1::Event::PuffRequest { .. }
                | w1::Event::Trail { .. }
                | w1::Event::FireSound(_)
                | w1::Event::ImpactSound(_) => {}
            }
        }
        *owners.stock = stock;
        *owners.selection = selection;
        *owners.protection = protection;
        *state = self.state;
        Ok(self.output)
    }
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

pub fn draw_twice(
    state: &mut w1::State,
    view: w1::ScreenOrigin,
    content: &Content,
) -> Result<[SpriteDraw; 2], Fault> {
    let mut next = state.clone();
    let first = draw(&mut next, view, content)?;
    let second = draw(&mut next, view, content)?;
    *state = next;
    Ok([first, second])
}

fn draw(
    state: &mut w1::State,
    view: w1::ScreenOrigin,
    content: &Content,
) -> Result<SpriteDraw, Fault> {
    let pictures = w1::intro_pictures(state, view, &content.model.missile);
    let mut draw = draw_pictures(&content.art.sheet, &pictures.missiles)?;
    for puff in pictures.exhaust {
        let index = picture_index(&puff.picture)?;
        let frame = content.art.exhaust.get(index).ok_or(Fault::Picture)?;
        draw.lone(screen_point(puff.screen), frame.look);
    }
    Ok(draw)
}
