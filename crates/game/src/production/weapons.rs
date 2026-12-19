use super::{ProductionFault, Unsupported};
use crate::{state::video::NmiBatch, weapons_projectiles_bridge::PowerContent};
use projectiles as beam;
use render::budget::{Pieces, Placing, Rules as SpriteRules};
use render::sprite::{self, SpriteDrawRequest, SpriteFrameOrder, SpriteLayer};
use serde::{Deserialize, Serialize};

const BLOCK_PIXELS: u16 = 16;
const BLOCKS_PER_SCREEN: u16 = 16;
const MAX_GRID_DIMENSION: u16 = 255;
const MAX_SAFE_RADIUS: u8 = 120;
const SPEED_UNITS_PER_PIXEL: u32 = 256;
const MAX_SPEED_MAGNITUDE: u32 = 32768;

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
    pub consumed: Option<beam::ShotSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponsOutputs {
    pub events: Vec<beam::Event>,
    pub contacts: Vec<DoorReceipt>,
}

#[derive(Clone, Copy, Debug)]
pub struct Opportunity<'a> {
    pub input: &'a beam::UpdateInput,
    pub world: &'a QuietBeamWorld,
    pub contacts: &'a [DoorOpportunity],
}

#[derive(Clone, Copy, Debug)]
pub struct FlyingDraw<'a> {
    pub phase: beam::FlickerPhase,
    pub view: &'a beam::DrawView,
    pub batch: &'a NmiBatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotDrawingOutputs {
    pub weapons: WeaponsOutputs,
    pub pictures: Vec<beam::PictureIntent>,
    pub first_sprite: u16,
    pub batch: NmiBatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuietBeamWorld {
    width: u16,
    height: u16,
    cells: Vec<data::level::BlockKind>,
}

impl QuietBeamWorld {
    pub fn new(
        width: u16,
        height: u16,
        cells: &[data::level::BlockKind],
    ) -> Result<Self, ProductionFault> {
        let expected = usize::from(width).checked_mul(usize::from(height));
        if width == 0
            || height == 0
            || width > MAX_GRID_DIMENSION
            || height > MAX_GRID_DIMENSION
            || expected != Some(cells.len())
        {
            return Err(unsupported(Unsupported::BeamWorld));
        }
        Ok(Self {
            width,
            height,
            cells: cells.to_vec(),
        })
    }

    pub fn missile_point(
        &self,
        centre: types::Pair<u16>,
    ) -> Result<beam::ContactResponse, ProductionFault> {
        self.response(centre.y / BLOCK_PIXELS, centre.x / BLOCK_PIXELS)
    }

    fn response(&self, row: u16, column: u16) -> Result<beam::ContactResponse, ProductionFault> {
        if row >= self.height || column >= self.width {
            return Err(unsupported(Unsupported::BeamContinuation));
        }
        let cell = usize::from(row)
            .checked_mul(usize::from(self.width))
            .and_then(|start| start.checked_add(usize::from(column)))
            .and_then(|index| self.cells.get(index))
            .ok_or_else(|| unsupported(Unsupported::BeamContinuation))?;
        match cell {
            data::level::BlockKind::Air(_) => Ok(beam::ContactResponse::Passes),
            data::level::BlockKind::Solid(_) => Ok(beam::ContactResponse::Blocks),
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

    fn validate_room(&self, room: beam::RoomScreens) -> Result<(), ProductionFault> {
        if room.0.x.checked_mul(BLOCKS_PER_SCREEN) != Some(self.width)
            || room.0.y.checked_mul(BLOCKS_PER_SCREEN) != Some(self.height)
        {
            return Err(unsupported(Unsupported::BeamWorld));
        }
        Ok(())
    }

    fn envelope(
        &self,
        centre: types::Pair<u16>,
        radius: types::Pair<beam::Radius>,
        travel: types::Pair<u32>,
    ) -> Result<(), ProductionFault> {
        if radius.x.0 > MAX_SAFE_RADIUS || radius.y.0 > MAX_SAFE_RADIUS {
            return Err(unsupported(Unsupported::BeamSpan));
        }
        let axes = [
            (centre.x, radius.x, travel.x, self.width),
            (centre.y, radius.y, travel.y, self.height),
        ];
        for (position, radius, travel, blocks) in axes {
            let margin = u32::from(radius.0).saturating_add(travel).max(1);
            let position = u32::from(position);
            let end = u32::from(blocks)
                .checked_mul(u32::from(BLOCK_PIXELS))
                .ok_or_else(|| unsupported(Unsupported::BeamWorld))?;
            let low = position.checked_sub(margin);
            let high = position.checked_add(margin).filter(|&high| high < end);
            low.zip(high)
                .ok_or_else(|| unsupported(Unsupported::BeamContinuation))?;
        }
        Ok(())
    }
}

fn travel(speed: types::Pair<beam::BeamSpeed>, acceleration: beam::BeamSpeed) -> types::Pair<u32> {
    let pixels = |axis: beam::BeamSpeed| {
        u32::from(axis.0.unsigned_abs())
            .saturating_add(u32::from(acceleration.0.unsigned_abs()))
            .min(MAX_SPEED_MAGNITUDE)
            .div_ceil(SPEED_UNITS_PER_PIXEL)
            .saturating_add(1)
    };
    types::Pair {
        x: pixels(speed.x),
        y: pixels(speed.y),
    }
}

const fn unsupported(reason: Unsupported) -> ProductionFault {
    ProductionFault::Unsupported(reason)
}

fn largest_radius(content: &PowerContent) -> types::Pair<beam::Radius> {
    content
        .model()
        .clips
        .values()
        .flat_map(|clip| &clip.frames)
        .fold(
            types::Pair {
                x: beam::Radius(0),
                y: beam::Radius(0),
            },
            |largest, frame| types::Pair {
                x: beam::Radius(largest.x.0.max(frame.radius.x.0)),
                y: beam::Radius(largest.y.0.max(frame.radius.y.0)),
            },
        )
}

fn validate_coverage(
    state: &beam::State,
    world: &QuietBeamWorld,
    coverage: BeamCoverage,
) -> Result<(), ProductionFault> {
    let BeamCoverage {
        largest,
        acceleration,
    } = coverage;
    for body in state.slots.values().filter_map(beam::ShotState::body) {
        let radius = types::Pair {
            x: beam::Radius(largest.x.0.max(body.radius.x.0)),
            y: beam::Radius(largest.y.0.max(body.radius.y.0)),
        };
        world.envelope(body.centre(), radius, travel(body.speed, acceleration))?;
    }
    Ok(())
}

fn validate_muzzle(
    input: &beam::UpdateInput,
    world: &QuietBeamWorld,
    coverage: BeamCoverage,
) -> Result<(), ProductionFault> {
    if input.mode == types::weapons::UpdateMode::CannonAndShots
        && input.clock.running()
        && input.cannon.is_firing()
        && let Some((heading, centre)) = beam::cannon_origin(&input.cannon)
    {
        world.envelope(
            centre.0,
            coverage.largest,
            travel(
                beam::inherited_motion(heading, input.inheritance),
                coverage.acceleration,
            ),
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct BeamCoverage {
    largest: types::Pair<beam::Radius>,
    acceleration: beam::BeamSpeed,
}

impl beam::World for &QuietBeamWorld {
    type Refusal = ProductionFault;

    fn contact_point(
        &mut self,
        _slot: beam::ShotSlot,
        _centre: types::Pair<u16>,
    ) -> Result<beam::ContactResponse, ProductionFault> {
        Err(unsupported(Unsupported::BeamContinuation))
    }

    fn contact_cell(
        &mut self,
        contact: &beam::Contact,
        ordinal: u16,
    ) -> Result<beam::ContactResponse, ProductionFault> {
        let perpendicular = (contact.perpendicular_start / BLOCK_PIXELS)
            .checked_add(ordinal)
            .filter(|_| ordinal < contact.cell_count)
            .ok_or_else(|| unsupported(Unsupported::BeamContinuation))?;
        let along = contact.leading_boundary / BLOCK_PIXELS;
        let (row, column) = match contact.axis {
            beam::Axis::Horizontal => (perpendicular, along),
            beam::Axis::Vertical => (along, perpendicular),
        };
        self.response(row, column)
    }
}

pub(super) fn advance(
    state: &mut beam::State,
    (shot, drawing): (Opportunity<'_>, Option<FlyingDraw<'_>>),
    content: &PowerContent,
    rules: beam::Rules,
) -> Result<(WeaponsOutputs, Option<FlyingPicture>), ProductionFault> {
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
    Ok((
        WeaponsOutputs {
            events: report.events,
            contacts: report.contacts,
        },
        report.drawing,
    ))
}

pub(super) struct FlyingPicture {
    pub pictures: Vec<beam::PictureIntent>,
    pub first_sprite: u16,
    pub batch: NmiBatch,
}

struct ShotOwner<'state, 'input> {
    state: &'state mut beam::State,
    shot: Opportunity<'input>,
    content: &'state PowerContent,
    rules: beam::Rules,
}

impl<'input> play::ShotOwner for ShotOwner<'_, 'input> {
    type Contact = DoorOpportunity;
    type Draw = FlyingDraw<'input>;
    type ContactReceipt = DoorReceipt;
    type DrawOutput = FlyingPicture;
    type Refusal = ProductionFault;

    fn update(&mut self) -> Result<Vec<beam::Event>, Self::Refusal> {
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
    state: &mut beam::State,
    shot: Opportunity<'_>,
    content: &PowerContent,
    rules: beam::Rules,
) -> Result<Vec<beam::Event>, ProductionFault> {
    let Opportunity {
        input, mut world, ..
    } = shot;
    let coverage = BeamCoverage {
        largest: largest_radius(content),
        acceleration: rules.acceleration,
    };
    content
        .validate_state(state)
        .map_err(ProductionFault::Weapons)?;
    world.validate_room(input.room)?;
    validate_coverage(state, world, coverage)?;
    validate_muzzle(input, world, coverage)?;
    let events = beam::BeamTurn::new(input, content.model(), rules, &mut world)
        .update(state)
        .map_err(beam::ContactRefusal::into_reason)?;
    content
        .validate_state(state)
        .map_err(ProductionFault::Weapons)?;
    validate_coverage(state, world, coverage)?;
    Ok(events)
}

pub(super) fn contact(state: &mut beam::State, opportunity: DoorOpportunity) -> DoorReceipt {
    DoorReceipt {
        opportunity,
        consumed: state.contact_door(opportunity.conditions, opportunity.door),
    }
}

fn draw_flying(
    state: &beam::State,
    content: &PowerContent,
    drawing: FlyingDraw<'_>,
) -> Result<FlyingPicture, ProductionFault> {
    let beam::PictureIntents { flying, impact } =
        beam::pictures(state, drawing.phase, drawing.view);
    if !impact.is_empty() {
        return Err(unsupported(Unsupported::BeamDrawing));
    }
    let art = content
        .flying_art(&flying)
        .map_err(ProductionFault::Weapons)?;
    let mut batch = drawing.batch.clone();
    let first_sprite = batch.sprites.0;
    let pieces = art
        .iter()
        .try_fold(0_u16, |count, (map, _)| {
            count.checked_add(u16::try_from(map.entries.len()).ok()?)
        })
        .map(Pieces)
        .ok_or_else(|| unsupported(Unsupported::BeamDrawing))?;
    if SpriteRules::REFERENCE
        .slots
        .reaches_the_end(batch.sprites, pieces)
    {
        return Err(unsupported(Unsupported::BeamDrawing));
    }
    let figures = art
        .into_iter()
        .map(|(map, screen)| Some((map.wrapping_figure()?, screen.0)))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| unsupported(Unsupported::BeamDrawing))?;
    let layer = SpriteLayer::SamusShots;
    let requests: Vec<_> = figures
        .iter()
        .map(|(figure, screen)| {
            let place = types::Pair {
                x: screen.x.cast_signed(),
                y: screen.y.cast_signed(),
            };
            SpriteDrawRequest::unclipped(layer, figure, place, Placing::Wrapping)
        })
        .collect();
    let placed = sprite::contribution(
        SpriteRules::REFERENCE,
        &SpriteFrameOrder::only(layer),
        batch.sprites,
        &requests,
    )
    .map_err(|_| {
        unsupported(Unsupported::Sprites(
            super::sprite_budget::Refusal::PastTheReach,
        ))
    })?;
    batch
        .append_sprite_writes(&placed)
        .map_err(|refusal| unsupported(Unsupported::Sprites(refusal)))?;
    Ok(FlyingPicture {
        pictures: flying,
        first_sprite,
        batch,
    })
}
