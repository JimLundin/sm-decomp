use super::{ProductionFault, Unsupported, played::intro_missiles, weapons::QuietBeamWorld};
use crate::{
    state::video::{NmiBatch, Oam},
    weapons_projectiles_bridge::Fault,
};
use hud::Selection;
use projectiles as w1;
use render::budget::Placing;
use serde::{Deserialize, Serialize};
use types::supplies::Stock;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub stock: Stock,
    pub selection: Selection,
    pub protection: u16,
    pub pending: Option<Oam>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Hold,
    Prepare(w1::ScreenOrigin),
    DrawAndPublish(w1::ScreenOrigin),
    Publish,
    Hidden,
}

#[derive(Clone, Copy)]
pub struct Turn<'a> {
    pub update: &'a w1::UpdateInput,
    pub release: w1::MissileRelease,
    pub world: &'a QuietBeamWorld,
    pub contact: &'a dyn Fn(&[w1::MissileCandidate]) -> Option<w1::ShotSlot>,
}

impl std::fmt::Debug for Turn<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Turn")
            .field("update", self.update)
            .field("release", &self.release)
            .field("world", self.world)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub turn: Option<Turn<'a>>,
    pub presentation: Presentation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub turn: Option<w1::IntroFightUpdate>,
    pub impact: Option<w1::ShotSlot>,
    pub point_contacts: usize,
    pub sprites: Option<Oam>,
}

struct Terrain<'a> {
    grid: &'a QuietBeamWorld,
    fault: Option<ProductionFault>,
    point_contacts: usize,
}

impl w1::World for Terrain<'_> {
    fn contact_cell(&mut self, _: &w1::Contact, _: u16) -> w1::ContactResponse {
        self.fault
            .get_or_insert(ProductionFault::Unsupported(Unsupported::BeamContinuation));
        w1::ContactResponse::Passes
    }

    fn contact_point(&mut self, _: w1::ShotSlot, centre: types::Pair<u16>) -> w1::ContactResponse {
        self.point_contacts = self.point_contacts.saturating_add(1);
        match self.grid.missile_point(centre) {
            Ok(response) => response,
            Err(fault) => {
                self.fault.get_or_insert(fault);
                w1::ContactResponse::Passes
            }
        }
    }
}

pub(super) fn advance(
    (weapons, state): (&mut projectiles::State, &mut State),
    input: Input<'_>,
    content: &intro_missiles::Content,
    rules: w1::Rules,
) -> Result<Output, ProductionFault> {
    let mut output = Output {
        turn: None,
        impact: None,
        point_contacts: 0,
        sprites: None,
    };
    if let Some(turn) = input.turn {
        let mut terrain = Terrain {
            grid: turn.world,
            fault: None,
            point_contacts: 0,
        };
        let prepared = intro_missiles::prepare(
            content.turn(turn.update, rules, &mut terrain),
            weapons,
            intro_missiles::missile_supply(state.stock, state.selection, turn.release),
        );
        if let Some(fault) = terrain.fault {
            return Err(fault);
        }
        let result = prepared
            .commit(
                weapons,
                &mut intro_missiles::Owners {
                    stock: &mut state.stock,
                    selection: &mut state.selection,
                    protection: &mut state.protection,
                },
            )
            .map_err(ProductionFault::Weapons)?;
        output.impact = (turn.contact)(&result.candidates);
        if let Some(slot) = output.impact
            && !intro_missiles::hit(weapons, slot, content)
        {
            return Err(ProductionFault::Weapons(Fault::Applicability));
        }
        output.point_contacts = terrain.point_contacts;
        output.turn = Some(result);
    }
    output.sprites = match input.presentation {
        Presentation::Hold => None,
        Presentation::Prepare(view) => {
            state.pending = Some(prepare(weapons, view, content)?);
            None
        }
        Presentation::DrawAndPublish(view) => {
            state.pending = None;
            Some(prepare(weapons, view, content)?)
        }
        Presentation::Hidden => {
            state.pending = None;
            let mut batch = NmiBatch::default();
            batch.finalise_oam();
            Some(batch.oam)
        }
        Presentation::Publish => Some(state.pending.take().ok_or(ProductionFault::Unsupported(
            Unsupported::MissingIntroMissilePicture,
        ))?),
    };
    Ok(output)
}

fn prepare(
    weapons: &mut projectiles::State,
    view: w1::ScreenOrigin,
    content: &intro_missiles::Content,
) -> Result<Oam, ProductionFault> {
    let visits =
        intro_missiles::draw_twice(weapons, view, content).map_err(ProductionFault::Weapons)?;
    let mut batch = NmiBatch::default();
    for visit in &visits {
        batch
            .draw_sprites(Placing::Wrapping, visit)
            .map_err(|refusal| ProductionFault::Unsupported(Unsupported::Sprites(refusal)))?;
    }
    batch.finalise_oam();
    Ok(batch.oam)
}
