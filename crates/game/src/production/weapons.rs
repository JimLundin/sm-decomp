use super::{ProductionFault, Unsupported};
use crate::{state::video::NmiBatch, weapons_projectiles_bridge::PowerContent};
use render::budget::{self, Pieces, Placing};
use render::sprite::{self, SpriteDrawRequest, SpriteFrameOrder, SpriteLayer};
use serde::{Deserialize, Serialize};

const BLOCK_PIXELS: u16 = 16;
const BLOCKS_PER_SCREEN: u16 = 16;
const MAX_GRID_DIMENSION: u16 = 255;
const MAX_SAFE_RADIUS: u8 = 120;
const SPEED_PER_PIXEL: u32 = 256;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorSlotIdentity(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorOpportunity {
    pub occurrence: ActorOccurrence,
    pub actor: ActorSlotIdentity,
    pub conditions: collision::ContactConditions,
    pub door: collision::DoorContact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorOccurrence(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorReceipt {
    pub opportunity: DoorOpportunity,
    pub consumed: Option<projectiles::ShotSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponsOutputs {
    pub events: Vec<projectiles::Event>,
    pub contacts: Vec<DoorReceipt>,
}

#[derive(Clone, Copy, Debug)]
pub struct Opportunity<'a> {
    pub input: &'a projectiles::UpdateInput,
    pub world: &'a QuietBeamWorld,
    pub contacts: &'a [DoorOpportunity],
}

#[derive(Clone, Copy, Debug)]
pub struct FlyingDraw<'a> {
    pub phase: projectiles::FlickerPhase,
    pub view: &'a projectiles::DrawView,
    pub batch: &'a NmiBatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotDrawingOutputs {
    pub weapons: WeaponsOutputs,
    pub pictures: Vec<projectiles::PictureIntent>,
    pub first_sprite: u16,
    pub batch: NmiBatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuietBeamWorld {
    width: u16,
    height: u16,
    cells: Vec<data::level::BlockKind>,
}

struct ClearanceMotion {
    velocity: types::Pair<projectiles::BeamSpeed>,
    acceleration: projectiles::BeamSpeed,
}

struct ClearanceAxis {
    centre: u16,
    radius: projectiles::Radius,
    speed: projectiles::BeamSpeed,
    blocks: u16,
}

impl ClearanceAxis {
    fn is_clear(&self, projectiles::BeamSpeed(acceleration): projectiles::BeamSpeed) -> bool {
        let projectiles::BeamSpeed(speed) = self.speed;
        let projectiles::Radius(radius) = self.radius;
        let travel = u32::from(speed.unsigned_abs())
            .saturating_add(u32::from(acceleration.unsigned_abs()))
            .min(u32::from(i16::MIN.unsigned_abs()))
            .div_ceil(SPEED_PER_PIXEL);
        let margin = u32::from(radius).saturating_add(travel).saturating_add(1);
        let end = u32::from(self.blocks).saturating_mul(u32::from(BLOCK_PIXELS));
        (margin..end.saturating_sub(margin)).contains(&u32::from(self.centre))
    }
}

impl QuietBeamWorld {
    pub fn new(
        width: u16,
        height: u16,
        cells: &[data::level::BlockKind],
    ) -> Result<Self, ProductionFault> {
        let expected = usize::from(width).checked_mul(usize::from(height));
        let dimensions = 1..=MAX_GRID_DIMENSION;
        if !dimensions.contains(&width)
            || !dimensions.contains(&height)
            || expected != Some(cells.len())
        {
            Err(unsupported(Unsupported::BeamWorld))
        } else {
            Ok(Self {
                width,
                height,
                cells: cells.to_vec(),
            })
        }
    }

    pub fn missile_point(
        &self,
        centre: types::Pair<u16>,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        self.response(types::Pair {
            x: centre.x / BLOCK_PIXELS,
            y: centre.y / BLOCK_PIXELS,
        })
    }

    fn response(
        &self,
        cell: types::Pair<u16>,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        let block = Some(cell)
            .filter(|inside| inside.y < self.height && inside.x < self.width)
            .and_then(|inside| usize::from(inside.y).checked_mul(usize::from(self.width)))
            .and_then(|start| start.checked_add(usize::from(cell.x)))
            .and_then(|index| self.cells.get(index))
            .ok_or_else(|| unsupported(Unsupported::BeamContinuation))?;
        match block {
            data::level::BlockKind::Air(_) => Ok(projectiles::ContactResponse::Passes),
            data::level::BlockKind::Solid(_) => Ok(projectiles::ContactResponse::Blocks),
            data::level::BlockKind::Slope(_)
            | data::level::BlockKind::SpikeAir(_)
            | data::level::BlockKind::SpecialAir(_)
            | data::level::BlockKind::ShootableAir(_)
            | data::level::BlockKind::HorizontalExtension(_)
            | data::level::BlockKind::UnusedAir(_)
            | data::level::BlockKind::BombableAir(_)
            | data::level::BlockKind::Door(_)
            | data::level::BlockKind::Spike(_)
            | data::level::BlockKind::Special(_)
            | data::level::BlockKind::Shootable(_)
            | data::level::BlockKind::VerticalExtension(_)
            | data::level::BlockKind::Grapple(_)
            | data::level::BlockKind::Bombable(_) => {
                Err(unsupported(Unsupported::ReactiveBeamWorld))
            }
        }
    }

    fn validate_room(
        &self,
        projectiles::RoomScreens(room): projectiles::RoomScreens,
    ) -> Result<(), ProductionFault> {
        if room.x.checked_mul(BLOCKS_PER_SCREEN) != Some(self.width)
            || room.y.checked_mul(BLOCKS_PER_SCREEN) != Some(self.height)
        {
            Err(unsupported(Unsupported::BeamWorld))
        } else {
            Ok(())
        }
    }

    fn check_clearance(
        &self,
        centre: types::Pair<u16>,
        radius: types::Pair<projectiles::Radius>,
        ClearanceMotion {
            velocity,
            acceleration,
        }: ClearanceMotion,
    ) -> Result<(), ProductionFault> {
        safe_span(largest_radius(radius.x, radius.y))?;
        let axes = [
            ClearanceAxis {
                centre: centre.x,
                radius: radius.x,
                speed: velocity.x,
                blocks: self.width,
            },
            ClearanceAxis {
                centre: centre.y,
                radius: radius.y,
                speed: velocity.y,
                blocks: self.height,
            },
        ];
        if axes.iter().all(|axis| axis.is_clear(acceleration)) {
            Ok(())
        } else {
            Err(unsupported(Unsupported::BeamContinuation))
        }
    }

    fn check_shots(
        &self,
        state: &projectiles::State,
        largest: types::Pair<projectiles::Radius>,
        acceleration: projectiles::BeamSpeed,
    ) -> Result<(), ProductionFault> {
        for body in state
            .slots
            .values()
            .filter_map(projectiles::ShotState::body)
        {
            let radius = types::Pair {
                x: largest_radius(largest.x, body.radius.x),
                y: largest_radius(largest.y, body.radius.y),
            };
            self.check_clearance(
                body.centre(),
                radius,
                ClearanceMotion {
                    velocity: body.speed,
                    acceleration,
                },
            )?;
        }
        Ok(())
    }
}

fn largest_radius(
    projectiles::Radius(a): projectiles::Radius,
    projectiles::Radius(b): projectiles::Radius,
) -> projectiles::Radius {
    projectiles::Radius(a.max(b))
}

const PAST_THE_REACH: ProductionFault = unsupported(Unsupported::Sprites(
    super::sprite_budget::Refusal::PastTheReach,
));

const fn unsupported(reason: Unsupported) -> ProductionFault {
    ProductionFault::Unsupported(reason)
}

impl projectiles::World for &QuietBeamWorld {
    type Refusal = ProductionFault;

    fn contact_point(
        &mut self,
        _slot: projectiles::ShotSlot,
        _centre: types::Pair<u16>,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        Err(unsupported(Unsupported::BeamContinuation))
    }

    fn contact_cell(
        &mut self,
        contact: &projectiles::Contact,
        ordinal: u16,
    ) -> Result<projectiles::ContactResponse, ProductionFault> {
        let perpendicular = (contact.perpendicular_start / BLOCK_PIXELS)
            .checked_add(ordinal)
            .filter(|_| ordinal < contact.cell_count)
            .ok_or_else(|| unsupported(Unsupported::BeamContinuation))?;
        let along = contact.leading_boundary / BLOCK_PIXELS;
        let cell = match contact.axis {
            projectiles::Axis::Horizontal => types::Pair {
                x: along,
                y: perpendicular,
            },
            projectiles::Axis::Vertical => types::Pair {
                x: perpendicular,
                y: along,
            },
        };
        self.response(cell)
    }
}

pub(super) struct PowerModel<'content> {
    pub content: &'content PowerContent,
    pub rules: projectiles::Rules,
}

pub(super) fn advance(
    state: &mut projectiles::State,
    shot: Opportunity<'_>,
    drawing: Option<FlyingDraw<'_>>,
    PowerModel { content, rules }: PowerModel<'_>,
) -> Result<ShotTurn, ProductionFault> {
    let mut owner = ShotOwner {
        state,
        shot,
        content,
        rules,
    };
    let report = play::ShotWork {
        contacts: shot.contacts.iter().copied(),
        draw: drawing,
    }
    .run(&mut owner)?;
    Ok(ShotTurn {
        weapons: WeaponsOutputs {
            events: report.events,
            contacts: report.contacts,
        },
        drawing: report.drawing,
    })
}

pub(super) struct ShotTurn {
    pub weapons: WeaponsOutputs,
    pub drawing: Option<FlyingPicture>,
}

pub(super) struct FlyingPicture {
    pub pictures: Vec<projectiles::PictureIntent>,
    pub first_sprite: u16,
    pub batch: NmiBatch,
}

struct ShotOwner<'state, 'input> {
    state: &'state mut projectiles::State,
    shot: Opportunity<'input>,
    content: &'state PowerContent,
    rules: projectiles::Rules,
}

impl<'input> play::ShotOwner for ShotOwner<'_, 'input> {
    type Contact = DoorOpportunity;
    type Draw = FlyingDraw<'input>;
    type ContactReceipt = DoorReceipt;
    type DrawOutput = FlyingPicture;
    type Refusal = ProductionFault;

    fn update(&mut self) -> Result<Vec<projectiles::Event>, Self::Refusal> {
        update(self.state, self.shot, self.content, self.rules)
    }

    fn contact(&mut self, opportunity: DoorOpportunity) -> DoorReceipt {
        contact(self.state, opportunity)
    }

    fn draw(&mut self, drawing: FlyingDraw<'input>) -> Result<FlyingPicture, Self::Refusal> {
        draw_flying(self.state, self.content, drawing)
    }
}

fn update(
    state: &mut projectiles::State,
    shot: Opportunity<'_>,
    content: &PowerContent,
    rules: projectiles::Rules,
) -> Result<Vec<projectiles::Event>, ProductionFault> {
    let Opportunity {
        input, mut world, ..
    } = shot;
    let largest = content.largest_radius();
    content
        .validate_state(state)
        .map_err(ProductionFault::Weapons)?;
    world.validate_room(input.room)?;
    world.check_shots(state, largest, rules.acceleration)?;
    let origin = Some(input)
        .filter(|launch| is_launching(launch))
        .and_then(|launch| projectiles::cannon_origin(&launch.cannon));
    if let Some(muzzle) = origin {
        let projectiles::SamusCentre(centre) = muzzle.centre;
        world.check_clearance(
            centre,
            largest,
            ClearanceMotion {
                velocity: projectiles::inherited_motion(muzzle.heading, input.inheritance),
                acceleration: rules.acceleration,
            },
        )?;
    }
    let events = projectiles::BeamTurn::new(input.clone(), content.model(), rules, &mut world)
        .update(state)
        .map_err(projectiles::ContactRefusal::into_reason)?;
    content
        .validate_state(state)
        .map_err(ProductionFault::Weapons)?;
    world.check_shots(state, largest, rules.acceleration)?;
    Ok(events)
}

pub(super) fn contact(state: &mut projectiles::State, opportunity: DoorOpportunity) -> DoorReceipt {
    DoorReceipt {
        opportunity,
        consumed: state.contact_door(opportunity.conditions, opportunity.door),
    }
}

fn is_launching(input: &projectiles::UpdateInput) -> bool {
    input.mode == types::weapons::UpdateMode::CannonAndShots
        && input.clock.is_running()
        && input.cannon.is_firing()
}

const fn shots_fit(used: render::budget::SlotsUsed, pieces: Pieces) -> Result<(), ProductionFault> {
    if budget::Rules::REFERENCE.slots.can_reach_end(used, pieces) {
        Err(unsupported(Unsupported::BeamDrawing))
    } else {
        Ok(())
    }
}

const fn safe_span(projectiles::Radius(limit): projectiles::Radius) -> Result<(), ProductionFault> {
    if limit > MAX_SAFE_RADIUS {
        Err(unsupported(Unsupported::BeamSpan))
    } else {
        Ok(())
    }
}

fn add_pieces(
    count: u16,
    placed: &crate::weapons_projectiles_bridge::PlacedSprite<'_>,
) -> Option<u16> {
    count.checked_add(u16::try_from(placed.map.entries.len()).ok()?)
}

struct ShotFigure {
    figure: sprite::SpriteFigure,
    place: types::Pair<i16>,
}

impl ShotFigure {
    fn of(placed: &crate::weapons_projectiles_bridge::PlacedSprite<'_>) -> Option<Self> {
        Some(Self {
            figure: placed.map.wrapping_figure()?,
            place: placed.screen,
        })
    }

    fn request(&self, layer: SpriteLayer) -> SpriteDrawRequest {
        SpriteDrawRequest::unclipped(layer, self.figure.clone(), self.place, Placing::Wrapping)
    }
}

fn draw_flying(
    state: &projectiles::State,
    content: &PowerContent,
    drawing: FlyingDraw<'_>,
) -> Result<FlyingPicture, ProductionFault> {
    let projectiles::PictureIntents { flying, impact } =
        projectiles::pictures(state, drawing.phase, drawing.view);
    match impact.as_slice() {
        [] => Ok(()),
        [_, ..] => Err(unsupported(Unsupported::BeamDrawing)),
    }?;
    let art = content
        .flying_art(&flying)
        .map_err(ProductionFault::Weapons)?;
    let used = drawing.batch.sprites;
    let pieces = art
        .iter()
        .try_fold(0_u16, add_pieces)
        .map(Pieces)
        .ok_or_else(|| unsupported(Unsupported::BeamDrawing))?;
    shots_fit(used, pieces)?;
    let figures = art
        .iter()
        .map(ShotFigure::of)
        .collect::<Option<Vec<ShotFigure>>>()
        .ok_or_else(|| unsupported(Unsupported::BeamDrawing))?;
    place_shots(&figures, used, drawing.batch, flying)
}

fn place_shots(
    figures: &[ShotFigure],
    used: render::budget::SlotsUsed,
    drawn: &NmiBatch,
    flying: Vec<projectiles::PictureIntent>,
) -> Result<FlyingPicture, ProductionFault> {
    let layer = SpriteLayer::SamusShots;
    let requests = Vec::from_iter(figures.iter().map(|shot| shot.request(layer)));
    let placed = sprite::contribution(
        budget::Rules::REFERENCE,
        &SpriteFrameOrder::only(layer),
        used,
        &requests,
    )
    .map_err(|_| PAST_THE_REACH)?;
    let mut batch = drawn.clone();
    batch
        .append_sprite_writes(&placed)
        .map_err(|refusal| unsupported(Unsupported::Sprites(refusal)))?;
    let render::budget::SlotsUsed(first_sprite) = used;
    Ok(FlyingPicture {
        pictures: flying,
        first_sprite,
        batch,
    })
}
