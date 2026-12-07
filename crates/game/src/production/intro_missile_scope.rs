use super::{ProductionFault, Scope, Unsupported, played::intro_missiles, weapons::QuietBeamWorld};
use crate::{
    state::video::{NmiBatch, Oam},
    weapons_projectiles_bridge::Fault,
};
use interface_hud::Selection;
use render::sprite_budget::Placing;
use serde::{Deserialize, Serialize};
use types::supplies::Stock;
use weapons_projectiles as w1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub weapons: Box<weapons_projectiles::State>,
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

pub struct Turn<'a> {
    pub update: &'a w1::UpdateInput,
    pub eligible: bool,
    pub world: &'a QuietBeamWorld,
    pub contact: &'a dyn Fn(&[w1::MissileCandidate]) -> Option<w1::ShotSlot>,
}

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

    fn contact_point(&mut self, _: w1::ShotSlot, centre: w1::Axes<u16>) -> w1::ContactResponse {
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
    state: &mut State,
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
            &state.weapons,
            turn.update,
            (state.stock, state.selection),
            turn.eligible,
            content,
            rules,
            &mut terrain,
        );
        if let Some(fault) = terrain.fault {
            return Err(fault);
        }
        let result = prepared
            .commit(
                &mut state.weapons,
                &mut intro_missiles::Owners {
                    stock: &mut state.stock,
                    selection: &mut state.selection,
                    protection: &mut state.protection,
                },
            )
            .map_err(ProductionFault::Weapons)?;
        output.impact = (turn.contact)(&result.candidates);
        if let Some(slot) = output.impact
            && !intro_missiles::hit(&mut state.weapons, slot, content)
        {
            return Err(ProductionFault::Weapons(Fault::Applicability));
        }
        output.point_contacts = terrain.point_contacts;
        output.turn = Some(result);
    }
    output.sprites = match input.presentation {
        Presentation::Hold => None,
        Presentation::Prepare(view) => {
            state.pending = Some(prepare(state, view, content)?);
            None
        }
        Presentation::DrawAndPublish(view) => {
            state.pending = None;
            Some(prepare(state, view, content)?)
        }
        Presentation::Hidden => {
            state.pending = None;
            let mut batch = NmiBatch::default();
            batch.finalise_oam();
            Some(batch.oam)
        }
        Presentation::Publish => Some(state.pending.take().ok_or(ProductionFault::Unsupported(
            Unsupported::MissingInput(Scope::IntroMissiles),
        ))?),
    };
    Ok(output)
}

fn prepare(
    state: &mut State,
    view: w1::ScreenOrigin,
    content: &intro_missiles::Content,
) -> Result<Oam, ProductionFault> {
    let visits = intro_missiles::draw_twice(&mut state.weapons, view, content)
        .map_err(ProductionFault::Weapons)?;
    let mut batch = NmiBatch::default();
    for visit in &visits {
        batch
            .draw_sprites(Placing::Wrapping, visit)
            .map_err(|refusal| ProductionFault::Unsupported(Unsupported::Sprites(refusal)))?;
    }
    batch.finalise_oam();
    Ok(batch.oam)
}
