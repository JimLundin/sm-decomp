use super::{ProductionFault, Unsupported, played::intro_missiles, weapons::QuietBeamWorld};
use crate::{state::video::Oam, weapons_projectiles_bridge::Fault};
use hud::Selection;
use serde::{Deserialize, Serialize};
use types::supplies::Stock;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub stock: Stock,
    pub selection: Selection,
    pub protection: u16,
    pub pending: Option<Oam>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Hold,
    Prepare(projectiles::ScreenOrigin),
    Present(projectiles::ScreenOrigin),
    Publish,
    Hidden,
}

#[derive(Clone, Copy, Debug)]
pub struct Turn<'a> {
    pub update: &'a projectiles::UpdateInput,
    pub release: projectiles::MissileRelease,
    pub contact: projectiles::EncounterContact,
}

#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub world: &'a QuietBeamWorld,
    pub turn: Option<Turn<'a>>,
    pub presentation: Presentation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub turn: Option<projectiles::IntroFightUpdate>,
    pub impact: Option<projectiles::ShotSlot>,
    pub point_contacts: usize,
    pub sprites: Option<Oam>,
}

#[derive(Clone, Copy)]
struct Terrain<'a> {
    grid: &'a QuietBeamWorld,
    point_contacts: usize,
}

impl projectiles::World for Terrain<'_> {
    type Refusal = ProductionFault;

    fn contact_cell(
        &mut self,
        _: &projectiles::Contact,
        _: u16,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    }

    fn contact_point(
        &mut self,
        _: projectiles::ShotSlot,
        centre: types::Pair<u16>,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        let response = self.grid.missile_point(centre)?;
        self.point_contacts = self.point_contacts.saturating_add(1);
        Ok(response)
    }
}

pub(super) struct Fight<'a> {
    pub weapons: &'a mut projectiles::State,
    pub state: &'a mut State,
}

const UNFOUGHT: Output = Output {
    turn: None,
    impact: None,
    point_contacts: 0,
    sprites: None,
};

pub(super) fn advance(
    Fight { weapons, state }: Fight<'_>,
    input: Input<'_>,
    content: &intro_missiles::Content,
    rules: projectiles::Rules,
) -> Result<Output, ProductionFault> {
    let output = input
        .turn
        .map(|turn| {
            fight_turn(
                Engagement {
                    turn,
                    world: input.world,
                },
                Fight { weapons, state },
                content,
                rules,
            )
        })
        .transpose()?
        .unwrap_or(UNFOUGHT);
    let sprites = state.present(input.presentation, weapons, content)?;
    Ok(Output { sprites, ..output })
}

struct Engagement<'a> {
    turn: Turn<'a>,
    world: &'a QuietBeamWorld,
}

fn fight_turn(
    Engagement { turn, world }: Engagement<'_>,
    Fight { weapons, state }: Fight<'_>,
    content: &intro_missiles::Content,
    rules: projectiles::Rules,
) -> Result<Output, ProductionFault> {
    let mut terrain = Terrain {
        grid: world,
        point_contacts: 0,
    };
    let supply = intro_missiles::missile_supply(state.stock, state.selection, turn.release);
    let prepared = intro_missiles::prepare(weapons, |next| {
        projectiles::IntroFightTurn::new(
            turn.update.clone(),
            content.weapons(),
            rules,
            &mut terrain,
        )
        .update(next, supply)
    })?;
    let committed = prepared
        .commit(weapons, state.supply())
        .map_err(ProductionFault::Weapons)?;
    let result = state.keep_supply(committed);
    let impact = turn.contact.slot(&result.candidates);
    if let Some(slot) = impact {
        intro_missiles::hit(weapons, slot, content)
            .map_err(|_| ProductionFault::Weapons(Fault::Applicability))?;
    }
    Ok(Output {
        turn: Some(result),
        impact,
        point_contacts: terrain.point_contacts,
        sprites: None,
    })
}

impl State {
    const fn supply(&self) -> intro_missiles::Supply {
        intro_missiles::Supply {
            stock: self.stock,
            selection: self.selection,
            protection: self.protection,
        }
    }

    fn keep_supply(
        &mut self,
        intro_missiles::Committed {
            update,
            supply:
                intro_missiles::Supply {
                    stock,
                    selection,
                    protection,
                },
        }: intro_missiles::Committed,
    ) -> projectiles::IntroFightUpdate {
        self.stock = stock;
        self.selection = selection;
        self.protection = protection;
        update
    }

    fn present(
        &mut self,
        presentation: Presentation,
        weapons: &mut projectiles::State,
        content: &intro_missiles::Content,
    ) -> Result<Option<Oam>, ProductionFault> {
        Ok(match presentation {
            Presentation::Hold => None,
            Presentation::Prepare(view) => {
                self.pending = Some(prepare(weapons, view, content)?);
                None
            }
            Presentation::Present(view) => {
                self.pending = None;
                Some(prepare(weapons, view, content)?)
            }
            Presentation::Hidden => {
                self.pending = None;
                Some(
                    intro_missiles::prepare_sprite_visits(&[], content.sprites)
                        .map_err(sprite_refusal)?,
                )
            }
            Presentation::Publish => Some(self.pending.take().ok_or(
                ProductionFault::Unsupported(Unsupported::MissingMissilePicture),
            )?),
        })
    }
}

fn prepare(
    weapons: &mut projectiles::State,
    view: projectiles::ScreenOrigin,
    content: &intro_missiles::Content,
) -> Result<Oam, ProductionFault> {
    let visits =
        intro_missiles::draw_twice(weapons, view, content).map_err(ProductionFault::Weapons)?;
    intro_missiles::prepare_sprite_visits(&visits, content.sprites).map_err(sprite_refusal)
}

const fn sprite_refusal(refusal: super::sprite_budget::Refusal) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::Sprites(refusal))
}
