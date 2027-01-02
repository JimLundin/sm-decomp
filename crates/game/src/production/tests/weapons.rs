use super::super::{
    Content, Production, ProductionFault, ProjectileContent, ProjectileFrame, ProjectileOutputs,
    Rules, State, System, Unsupported,
};
use crate::production::weapons::ActorSlotIdentity;
use crate::production::weapons::{ActorOccurrence, DoorOpportunity, Opportunity, QuietBeamWorld};
use flow::modes::OpeningMusicState;

use crate::weapons_projectiles_bridge::PowerContent;
use data::assets::{projectile, samus};
use std::num::Wrapping;
use types::weapons::FiringDirection;

mod door_contacts;
mod power;
mod room;

const NO_OFFSET: projectiles::Offset = projectiles::Offset { x: 0, y: 0 };

fn content() -> PowerContent {
    PowerContent::new(assets()).unwrap()
}

fn assets() -> projectile::Content {
    let clip = clip(projectiles::ClipEnding::RepeatFrom(
        projectiles::ClipFrame::new(0, 1).unwrap(),
    ));
    let flight = enum_map::EnumMap::from_array(std::array::repeat(clip.clone()));
    projectile::Content {
        power: projectile::PowerBeam {
            sheet: sheet(),
            flight,
            impact: projectile::Clip {
                end: projectiles::ClipEnding::Remove,
                ..clip
            },
            damage: projectiles::Damage::try_from(8).unwrap(),
            trails: Vec::from([projectile::TrailAppearance::Inactive]),
            trail_presentation: projectile::TrailPresentation::EndsImmediately,
        },
        muzzles: Vec::new(),
    }
}

#[test]
fn clearance_covers_flight_and_impact_frames_on_each_axis() {
    let mut source = assets();
    let clip = &mut source.power.flight[FiringDirection::Left];
    let first_frame = clip.frames.first_mut().unwrap();
    *first_frame = projectile::Frame {
        radius: types::Pair {
            x: projectiles::Radius(7),
            ..first_frame.radius
        },
        ..*first_frame
    };
    let impact = &mut source.power.impact.frames;
    impact.push(projectile::Frame {
        radius: types::Pair {
            x: projectiles::Radius(1),
            y: projectiles::Radius(11),
        },
        ..impact.first().copied().unwrap()
    });
    let content = PowerContent::new(source.clone()).unwrap();
    assert_eq!(
        content.largest_radius(),
        types::Pair {
            x: projectiles::Radius(7),
            y: projectiles::Radius(11)
        }
    );
    assert_eq!(
        canonical::try_to_bytes(&content).unwrap(),
        canonical::try_to_bytes(&source).unwrap()
    );
}

struct InvalidGeometry {
    width: u16,
    height: u16,
    supplied_cells: usize,
}

const INVALID_GEOMETRY: [InvalidGeometry; 6] = [
    InvalidGeometry {
        width: 0,
        height: 1,
        supplied_cells: 0,
    },
    InvalidGeometry {
        width: 1,
        height: 0,
        supplied_cells: 0,
    },
    InvalidGeometry {
        width: 256,
        height: 1,
        supplied_cells: 256,
    },
    InvalidGeometry {
        width: 1,
        height: 256,
        supplied_cells: 256,
    },
    InvalidGeometry {
        width: 1,
        height: 1,
        supplied_cells: 2,
    },
    InvalidGeometry {
        width: 2,
        height: 1,
        supplied_cells: 1,
    },
];

#[test]
fn the_quiet_grid_accepts_exactly_the_declared_cells_in_each_supported_dimension() {
    let row = Vec::from_iter(std::iter::repeat_n(data::level::BlockKind::default(), 255));
    for (width, height) in [(1, 255), (255, 1)] {
        assert_eq!(
            QuietBeamWorld::new(width, height, &row).err(),
            None,
            "a {width}x{height} grid must be accepted"
        );
    }
    for InvalidGeometry {
        width,
        height,
        supplied_cells,
    } in INVALID_GEOMETRY
    {
        let cells = Vec::from_iter(std::iter::repeat_n(
            data::level::BlockKind::default(),
            supplied_cells,
        ));
        assert_eq!(
            QuietBeamWorld::new(width, height, &cells),
            Err(ProductionFault::Unsupported(Unsupported::BeamWorld))
        );
    }
}

fn clip(end: projectiles::ClipEnding) -> projectile::Clip {
    projectile::Clip {
        frames: Vec::from([projectile::Frame {
            hold: projectiles::FrameHold::try_from(3).unwrap(),
            picture: samus::SpriteId(0),
            radius: types::Pair {
                x: projectiles::Radius(2),
                y: projectiles::Radius(2),
            },
            trail_appearance: projectile::PowerTrailId(0),
        }]),
        end,
    }
}

fn sheet() -> samus::SpriteSheet {
    samus::SpriteSheet {
        sprites: Vec::from([data::spritemap::Spritemap {
            entries: Vec::from([data::spritemap::SpritemapEntry::default()]),
        }]),
        ..Default::default()
    }
}

#[test]
fn shared_directions_name_each_weapons_flight_clip() {
    let content = content();
    for direction in projectile::FLIGHT_HEADINGS {
        let clip = &content.model().flying_clips[direction];
        assert_eq!(
            clip,
            &projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Flight(direction))
        );
        assert_ne!(content.model().clips.get(clip), None, "{clip:?} is a clip");
    }
}

#[test]
fn an_end_cursor_can_finish_a_clip_but_cannot_be_its_repeat_target() {
    use crate::weapons_projectiles_bridge::{Fault, projectile_clip};
    let end = projectiles::ClipFrame::new(1, 1).unwrap();
    let state = holding(projectiles::ShotBody {
        next_frame: end,
        ..flying_body(128, 2)
    });
    assert_eq!(content().validate_state(&state), Ok(()));
    let repeat = clip(projectiles::ClipEnding::RepeatFrom(end));
    assert_eq!(
        projectile_clip(&repeat, &sheet(), |_| Ok(None)),
        Err(Fault::Content)
    );
}

fn state(x: u16, radius: u8) -> projectiles::State {
    holding(flying_body(x, radius))
}

fn holding(body: projectiles::ShotBody) -> projectiles::State {
    let flying = projectiles::ShotState::Flying {
        consumed: projectiles::ShotConsumption::Available,
        body,
    };
    projectiles::State {
        count: projectiles::ShotCount(1),
        slots: enum_map::EnumMap::from_array([
            flying,
            free_slot(),
            free_slot(),
            free_slot(),
            free_slot(),
        ]),
        ..projectiles::State::newly_created()
    }
}

const fn free_slot() -> projectiles::ShotState {
    projectiles::ShotState::Free {
        trail: projectiles::WrappingTimer(0),
        retained_fraction: types::Pair {
            x: projectiles::PixelFraction(0),
            y: projectiles::PixelFraction(0),
        },
    }
}

fn flying_body(x: u16, radius: u8) -> projectiles::ShotBody {
    projectiles::ShotBody {
        kind: projectiles::ShotKind::Beam,
        position: types::Pair {
            x: projectiles::FixedPosition::from_parts(x, projectiles::PixelFraction(0)),
            y: projectiles::FixedPosition::from_parts(128, projectiles::PixelFraction(0)),
        },
        heading: FiringDirection::Right,
        speed: types::Pair {
            x: projectiles::BeamSpeed(1024),
            y: projectiles::BeamSpeed(0),
        },
        radius: types::Pair {
            x: projectiles::Radius(radius),
            y: projectiles::Radius(radius),
        },
        damage: projectiles::Damage::new(8).unwrap(),
        trail: projectiles::WrappingTimer(1),
        clip: flight_clip(),
        next_frame: projectiles::ClipFrame::new(0, 1).unwrap(),
        remaining_hold: projectiles::WrappingTimer(1),
        picture: Some(projectiles::PictureId(0)),
        trail_appearance: None,
    }
}

#[test]
fn flying_shot_retains_the_saved_consumption_tags() {
    use projectiles::ShotConsumption;

    let state = state(128, 2);
    let body = state.slots[projectiles::ShotSlot::Slot0].body().unwrap();
    let body_bytes = canonical::try_to_bytes(body).unwrap();
    for (tag, consumed) in [
        (0, ShotConsumption::Available),
        (1, ShotConsumption::Consumed),
    ] {
        let flying = projectiles::ShotState::Flying {
            body: body.clone(),
            consumed,
        };
        let saved = [[1].as_slice(), body_bytes.as_slice(), [tag].as_slice()].concat();
        assert_eq!(canonical::try_to_bytes(&flying).unwrap().as_slice(), saved);
        assert_eq!(canonical::from_raw_bytes(&saved), Ok(flying));
    }
}

fn input() -> projectiles::UpdateInput {
    update(
        types::weapons::UpdateMode::ShotsOnly,
        cannon(projectiles::MuzzleAim::Forbidden),
    )
}

fn update(
    mode: types::weapons::UpdateMode,
    cannon: projectiles::CannonInput,
) -> projectiles::UpdateInput {
    projectiles::UpdateInput {
        mode,
        clock: projectiles::CannonClock::Running,
        cannon,
        inheritance: projectiles::Inheritance::stationary(),
        camera: projectiles::ScreenOrigin(types::Pair { x: 0, y: 0 }),
        room: projectiles::RoomScreens(types::Pair { x: 1, y: 1 }),
    }
}

fn cannon(aim: projectiles::MuzzleAim) -> projectiles::CannonInput {
    projectiles::CannonInput {
        shoot: projectiles::ShootButton::Up,
        new_press: projectiles::ShootPress::None,
        previous_new_press: projectiles::ShootPress::None,
        muzzle: projectiles::Muzzle {
            aim,
            lift: 0,
            stationary: enum_map::EnumMap::from_array(std::array::repeat(NO_OFFSET)),
            moving: enum_map::EnumMap::from_array(std::array::repeat(NO_OFFSET)),
        },
        previous_muzzle: projectiles::MuzzleAim::Forbidden,
        muzzle_motion: projectiles::MuzzleMotion::Stationary,
        pending_aim: None,
        centre: centre(128),
    }
}

const fn centre(x: u16) -> projectiles::SamusCentre {
    projectiles::SamusCentre(types::Pair { x, y: 128 })
}

fn firing(cannon: projectiles::CannonInput) -> projectiles::UpdateInput {
    update(types::weapons::UpdateMode::WithCannon, cannon)
}

fn world() -> QuietBeamWorld {
    QuietBeamWorld::new(
        16,
        16,
        &Vec::from_iter(std::iter::repeat_n(data::level::BlockKind::default(), 256)),
    )
    .unwrap()
}

fn ordinary_world(bottom: data::level::BlockKind) -> QuietBeamWorld {
    use data::level::{BlockKind, Bts};
    let cells = (0..256)
        .map(|index| match index {
            0 => BlockKind::new(0x9, 0),
            120 => BlockKind::Solid(Bts(0)),
            136 => bottom,
            _ => BlockKind::default(),
        })
        .collect::<Vec<BlockKind>>();
    QuietBeamWorld::new(16, 16, &cells).unwrap()
}

fn check_contact(
    response: projectiles::ContactResponse,
    first: &projectiles::ShotState,
    events: &[projectiles::Event],
) {
    use projectiles::{ContactResponse, ShotState};
    let trail = projectiles::Event::Trail {
        slot: projectiles::ShotSlot::Slot0,
        position: at_centre(128, 0),
        picture: Some(projectiles::PictureId(0)),
        appearance: None,
    };
    if response == ContactResponse::Blocks {
        assert_eq!(
            first,
            &ShotState::Impact {
                body: advanced_body(at_centre(134, 0x1000), 1040, impact_clip()),
            }
        );
        assert_eq!(
            events,
            Vec::from([
                trail,
                projectiles::Event::ImpactSound {
                    slot: projectiles::ShotSlot::Slot0,
                    offer: sound::EffectOffer::usual(sound::CueId::BeamImpact),
                }
            ])
        );
    } else {
        assert_eq!(
            first,
            &ShotState::Flying {
                body: advanced_body(at_centre(132, 0x1000), 1040, flight_clip()),
                consumed: projectiles::ShotConsumption::Available,
            }
        );
        assert_eq!(events, Vec::from([trail]));
    }
}

#[test]
fn actual_solid_cells_block_only_when_every_contact_cell_blocks() {
    use data::level::{BlockKind, Bts};
    use projectiles::ContactResponse;
    for (bottom, response) in [
        (BlockKind::default(), ContactResponse::Passes),
        (BlockKind::Solid(Bts(0)), ContactResponse::Blocks),
    ] {
        let world = ordinary_world(bottom);
        let input = input();
        let ProjectileFixture { mut production, .. } = admit(state(128, 2));
        let bus = quiet_turn(&mut production, &input, &world).unwrap();
        let output = bus
            .projectiles
            .and_then(ProjectileOutputs::contact)
            .expect("projectile contact");
        let held = production.projectiles().unwrap();
        let first = &held.slots[projectiles::ShotSlot::Slot0];
        check_contact(response, first, &output.events);
    }
}

fn quiet_turn(
    production: &mut Production,
    input: &projectiles::UpdateInput,
    world: &QuietBeamWorld,
) -> Result<super::super::Bus, ProductionFault> {
    production.advance(
        Opportunity {
            input,
            world,
            contacts: &[],
        }
        .into(),
    )
}

fn at_centre(x: u16, fraction: u16) -> types::Pair<projectiles::FixedPosition> {
    types::Pair {
        x: projectiles::FixedPosition::from_parts(x, projectiles::PixelFraction(fraction)),
        y: projectiles::FixedPosition::from_parts(128, projectiles::PixelFraction(0)),
    }
}

const fn flight_clip() -> projectiles::ClipId {
    projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Flight(FiringDirection::Right))
}

const fn impact_clip() -> projectiles::ClipId {
    projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Impact)
}

fn advanced_body(
    position: types::Pair<projectiles::FixedPosition>,
    speed: i16,
    clip: projectiles::ClipId,
) -> projectiles::ShotBody {
    projectiles::ShotBody {
        kind: projectiles::ShotKind::Beam,
        position,
        heading: FiringDirection::Right,
        speed: types::Pair {
            x: projectiles::BeamSpeed(speed),
            y: projectiles::BeamSpeed(0),
        },
        radius: types::Pair {
            x: projectiles::Radius(2),
            y: projectiles::Radius(2),
        },
        damage: projectiles::Damage::new(8).unwrap(),
        trail: projectiles::WrappingTimer(4),
        clip,
        next_frame: projectiles::ClipFrame::new(1, 1).unwrap(),
        remaining_hold: projectiles::WrappingTimer(3),
        picture: Some(projectiles::PictureId(0)),
        trail_appearance: None,
    }
}

fn open_cells() -> Vec<data::level::BlockKind> {
    std::iter::repeat_n(data::level::BlockKind::default(), 256).collect()
}

fn with_block(
    cells: &[data::level::BlockKind],
    at: usize,
    kind: data::level::BlockKind,
) -> Vec<data::level::BlockKind> {
    cells
        .iter()
        .enumerate()
        .map(|(index, &cell)| if index == at { kind } else { cell })
        .collect()
}

#[test]
fn terrain_refusal_rolls_back_firing_and_a_staged_muzzle_impact_before_retry() {
    use data::level::{BlockKind, Bts};

    let muzzle_top = 7 * 16 + 10;
    let flight_bottom = 8 * 16 + 8;
    let cells = muzzle_cells(muzzle_top);
    let accepted_world = QuietBeamWorld::new(16, 16, &cells).unwrap();

    for refused_cell in [muzzle_top, flight_bottom] {
        let refused = with_block(&cells, refused_cell, BlockKind::SpecialAir(Bts(0)));
        let refused_world = QuietBeamWorld::new(16, 16, &refused).unwrap();
        let fixture = admit(projectiles::State {
            cooldown: projectiles::ShotCooldown(1),
            ..state(128, 2)
        });
        let mut production = fixture.production;
        let before = production.clone();
        let saved = production.save().unwrap();
        assert_eq!(
            muzzle_advance(&mut production, &refused_world),
            Err(REACTIVE_WORLD)
        );
        assert_eq!(production, before);
        assert_eq!(production.save().unwrap(), saved);

        let mut restored = Production::restore(&saved, fixture.content, fixture.rules).unwrap();
        let retry = muzzle_advance(&mut production, &accepted_world).unwrap();
        assert_eq!(
            muzzle_advance(&mut restored, &accepted_world),
            Ok(retry.clone())
        );
        assert_eq!(production, restored);
        assert_eq!(production.save().unwrap(), restored.save().unwrap());
        assert_muzzle_retry(retry.projectiles);
        assert_impact_held(production.projectiles().unwrap());
    }
}

fn muzzle_advance(
    production: &mut Production,
    world: &QuietBeamWorld,
) -> Result<crate::production::Bus, ProductionFault> {
    let input = firing(projectiles::CannonInput {
        shoot: projectiles::ShootButton::Held,
        pending_aim: Some(FiringDirection::Right),
        centre: centre(160),
        ..cannon(projectiles::MuzzleAim::Forbidden)
    });
    let contacts = [opportunity(0, door(132))];
    production.advance(
        Opportunity {
            input: &input,
            world,
            contacts: &contacts,
        }
        .into(),
    )
}

fn muzzle_cells(muzzle_top: usize) -> Vec<data::level::BlockKind> {
    use data::level::{BlockKind, Bts};
    let muzzle_bottom = 8 * 16 + 10;
    let muzzle = with_block(&open_cells(), muzzle_top, BlockKind::Solid(Bts(0)));
    with_block(&muzzle, muzzle_bottom, BlockKind::Solid(Bts(0)))
}

fn assert_muzzle_retry(projectiles: Option<ProjectileOutputs>) {
    let output = projectiles
        .and_then(ProjectileOutputs::contact)
        .expect("projectile contact");
    assert_eq!(output.events, muzzle_retry_events());
    assert_eq!(output.contacts.len(), 1);
    assert_eq!(
        output.contacts.first().map(|contact| contact.consumed),
        Some(Some(projectiles::ShotSlot::Slot0))
    );
}

fn muzzle_retry_events() -> Vec<projectiles::Event> {
    Vec::from([
        projectiles::Event::FireSound {
            slot: projectiles::ShotSlot::Slot1,
            offer: sound::EffectOffer::usual(sound::CueId::Beam),
        },
        projectiles::Event::Protection(collision::ProtectionFrames(10)),
        projectiles::Event::PendingAimConsumed,
        projectiles::Event::ImpactSound {
            slot: projectiles::ShotSlot::Slot1,
            offer: sound::EffectOffer::usual(sound::CueId::BeamImpact),
        },
        projectiles::Event::Trail {
            slot: projectiles::ShotSlot::Slot0,
            position: at_centre(128, 0),
            picture: Some(projectiles::PictureId(0)),
            appearance: None,
        },
    ])
}

fn assert_impact_held(held: &projectiles::State) {
    assert_eq!(held.count, projectiles::ShotCount(2));
    assert_eq!(held.cooldown, projectiles::ShotCooldown(25));
    assert_eq!(
        held.slots[projectiles::ShotSlot::Slot1],
        projectiles::ShotState::Impact {
            body: advanced_body(at_centre(162, 0), 0, impact_clip()),
        }
    );
}

#[test]
fn intro_missile_point_refusal_keeps_stock_protection_and_picture_until_retry() {
    use crate::production::intro_missile_scope;

    let content = intro_missile_content();
    let rules = Rules::default();
    let start = one_missile_start();
    let mut production = admit_missiles(&start, content.clone(), rules.clone());
    let input = left_missile_input();
    let refused_world = refused_missile_world();
    let turn = intro_missile_scope::Turn {
        update: &input,
        release: projectiles::MissileRelease::Allowed,
        contact: projectiles::EncounterContact::Inactive,
    };
    let attempt = intro_missile_scope::Input {
        world: &refused_world,
        turn: Some(turn),
        presentation: intro_missile_scope::Presentation::Present(input.camera),
    };
    let saved = production.save().unwrap();
    assert_eq!(production.advance(attempt.into()), Err(REACTIVE_WORLD));
    assert_eq!(
        saved.state,
        crate::exact::checkpoint::save_world(&start).unwrap()
    );
    assert_eq!(production.save().unwrap(), saved);

    let good_world = world();
    let retry = intro_missile_scope::Input {
        world: &good_world,
        ..attempt
    };
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    let output = production.advance(retry.into()).unwrap();
    assert_eq!(restored.advance(retry.into()), Ok(output.clone()));
    assert_eq!(production, restored);
    assert_point_contact(output.projectiles);
    assert_missile_spent(&production);
}

const REACTIVE_WORLD: ProductionFault =
    ProductionFault::Unsupported(Unsupported::ReactiveBeamWorld);

fn refused_missile_world() -> QuietBeamWorld {
    use data::level::{BlockKind, Bts};
    let cells = with_block(&open_cells(), 8 * 16 + 7, BlockKind::SpecialAir(Bts(0)));
    QuietBeamWorld::new(16, 16, &cells).unwrap()
}

fn assert_point_contact(projectiles: Option<ProjectileOutputs>) {
    let report = projectiles
        .and_then(ProjectileOutputs::intro_missiles)
        .expect("intro missile turn");
    assert_eq!(report.point_contacts, 1);
    assert_ne!(report.sprites, None, "report.sprites must not be None");
}

fn intro_missile_content() -> Content {
    missile_content(render::budget::Rules::REFERENCE)
}

fn missile_content(sprites: render::budget::Rules) -> Content {
    use crate::production::played::intro_missiles;
    let art = projectile::IntroMissile {
        sheet: sheet(),
        flight: clip(projectiles::ClipEnding::RepeatFrom(
            projectiles::ClipFrame::new(0, 1).unwrap(),
        )),
        impact: clip(projectiles::ClipEnding::Remove),
        damage: projectiles::Damage::try_from(37).unwrap(),
        exhaust_offset: projectile::Offset { x: 0, y: 0 },
        exhaust: Vec::from([projectile::ExhaustFrame {
            hold: 1.try_into().unwrap(),
            look: data::spritemap::SpriteAttributes::default(),
        }]),
    };
    Content {
        projectiles: Some(ProjectileContent::IntroMissiles(Box::new(
            intro_missiles::Content::new(art, content())
                .unwrap()
                .with_sprites(sprites),
        ))),
        ..Content::default()
    }
}

fn one_missile_start() -> State<OpeningMusicState> {
    use crate::production::intro_missile_scope;
    use crate::production::played::intro_missiles;
    use crate::{IntroState, ModeState};
    use types::supplies::Stock;
    State {
        projectiles: Some(Box::new(projectiles::State::newly_created())),
        mode: Some(ModeState::Intro(IntroState::Missiles(Box::new(
            intro_missile_scope::State {
                stock: Stock {
                    count: 1,
                    capacity: 3,
                },
                selection: ::hud::Selection::OneShot(intro_missiles::ITEM),
                protection: 2,
                pending: Some(crate::state::video::Oam::default()),
            },
        )))),
        ..State::default()
    }
}

fn admit_missiles(start: &State<OpeningMusicState>, content: Content, rules: Rules) -> Production {
    Production::admit(
        Box::new(start.clone()),
        types::set_of([System::Projectiles]),
        content,
        rules,
    )
    .unwrap()
}

fn left_missile_input() -> projectiles::UpdateInput {
    firing(projectiles::CannonInput {
        shoot: projectiles::ShootButton::Held,
        new_press: projectiles::ShootPress::New,
        ..cannon(projectiles::MuzzleAim::Aimed(FiringDirection::Left))
    })
}

fn assert_missile_spent(production: &Production) {
    let held = production.intro_missiles().expect("intro missile state");
    assert_eq!(held.stock.count, 0);
    assert_eq!(held.selection, ::hud::Selection::None);
    assert_eq!(held.protection, 20);
    assert_eq!(held.pending, None);
}

struct ProjectileFixture {
    production: Production,
    content: Content,
    rules: Rules,
}

fn admit(state: projectiles::State) -> ProjectileFixture {
    let content = Content {
        projectiles: Some(ProjectileContent::Ordinary(Box::new(content()))),
        ..Content::default()
    };
    let rules = Rules::default();
    ProjectileFixture {
        production: Production::admit(
            Box::new(State {
                projectiles: Some(Box::new(state)),
                ..State::default()
            }),
            types::set_of([System::Projectiles]),
            content.clone(),
            rules.clone(),
        )
        .unwrap(),
        content,
        rules,
    }
}

fn opportunity(occurrence: usize, door: collision::DoorContact) -> DoorOpportunity {
    DoorOpportunity {
        occurrence: ActorOccurrence(occurrence),
        actor: ActorSlotIdentity(u8::try_from(occurrence).unwrap()),
        conditions: collision::ContactConditions {
            actor_updates: collision::ActorUpdates::Enabled,
            interactions: collision::Interactions::Enabled,
            samus_time: collision::ContactTime::Running,
            enemies_time: collision::ContactTime::Running,
            processing_membership: collision::ProcessingMembership::Present,
            protection_remaining: collision::ProtectionFrames(0),
        },
        door,
    }
}

fn door(x: u16) -> collision::DoorContact {
    collision::DoorContact::Box(types::Hitbox {
        centre: types::Pair {
            x: Wrapping(x),
            y: Wrapping(128),
        },
        radius: types::Pair {
            x: Wrapping(16),
            y: Wrapping(16),
        },
    })
}

#[test]
fn late_contacts_use_actual_moved_shot_and_keep_complete_events_and_bodies() {
    let fixture = admit(state(128, 2));
    let mut production = fixture.production;
    let input = input();
    let world = world();
    let contacts = late_contacts();
    let bus = production
        .advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &contacts,
            }
            .into(),
        )
        .unwrap();
    let output = bus
        .projectiles
        .and_then(ProjectileOutputs::contact)
        .expect("projectile contact");
    assert_late_receipts(&output, &contacts);
    let held = production.projectiles().unwrap();
    assert_eq!(
        held.slots[projectiles::ShotSlot::Slot0],
        projectiles::ShotState::Flying {
            body: advanced_body(at_centre(132, 0x1000), 1040, flight_clip()),
            consumed: projectiles::ShotConsumption::Consumed,
        }
    );
    let mut restored =
        Production::restore(&production.save().unwrap(), fixture.content, fixture.rules).unwrap();
    let next = quiet_turn(&mut production, &input, &world).unwrap();
    assert_eq!(quiet_turn(&mut restored, &input, &world), Ok(next));
    assert_eq!(production, restored);
    let shots = production.projectiles().unwrap();
    assert_eq!(shots.slots[projectiles::ShotSlot::Slot0], freed_shot());
    assert_eq!(shots.count.0, 0);
}

fn late_contacts() -> [DoorOpportunity; 4] {
    [
        opportunity(0, collision::DoorContact::Passable),
        opportunity(1, door(132)),
        opportunity(2, door(200)),
        opportunity(3, door(132)),
    ]
}

fn assert_late_receipts(
    output: &crate::production::weapons::WeaponsOutputs,
    contacts: &[DoorOpportunity],
) {
    assert_eq!(
        output
            .contacts
            .iter()
            .map(|receipt| receipt.opportunity)
            .collect::<Vec<_>>(),
        contacts
    );
    assert_eq!(
        output
            .contacts
            .iter()
            .map(|receipt| receipt.consumed)
            .collect::<Vec<_>>(),
        [
            None,
            Some(projectiles::ShotSlot::Slot0),
            None,
            Some(projectiles::ShotSlot::Slot0)
        ]
    );
    assert_eq!(
        output.events,
        Vec::from([projectiles::Event::Trail {
            slot: projectiles::ShotSlot::Slot0,
            position: types::Pair {
                x: projectiles::FixedPosition::from_parts(128, projectiles::PixelFraction(0)),
                y: projectiles::FixedPosition::from_parts(128, projectiles::PixelFraction(0))
            },
            picture: Some(projectiles::PictureId(0)),
            appearance: None
        }])
    );
}

fn freed_shot() -> projectiles::ShotState {
    projectiles::ShotState::Free {
        trail: projectiles::WrappingTimer(4),
        retained_fraction: types::Pair {
            x: projectiles::PixelFraction(0),
            y: projectiles::PixelFraction(0),
        },
    }
}

#[test]
fn callback_suppressed_outside_and_oversized_spans_refuse_before_any_publication() {
    let input = input();
    let world = world();
    for (x, radius, reason) in [
        (260, 2, Unsupported::BeamContinuation),
        (128, 200, Unsupported::BeamSpan),
    ] {
        assert_eq!(
            Some(projectiles::edge_geometry(
                types::Pair { x, y: 128 },
                types::Pair {
                    x: projectiles::Radius(radius),
                    y: projectiles::Radius(radius)
                },
                projectiles::BeamSpeed(1024),
                projectiles::Axis::Horizontal,
            ))
            .filter(|geometry| geometry.is_requested(1)),
            None
        );
        let ProjectileFixture { mut production, .. } = admit(state(x, radius));
        let saved = production.save().unwrap();
        assert_eq!(
            quiet_turn(&mut production, &input, &world),
            Err(ProductionFault::Unsupported(reason))
        );
        assert_eq!(production.save().unwrap(), saved);
    }
}

#[test]
fn post_update_continuation_failure_discards_movement_and_trail_publication() {
    let ProjectileFixture { mut production, .. } = admit(state(244, 2));
    let input = input();
    let world = world();
    let saved = production.save().unwrap();
    assert_eq!(
        quiet_turn(&mut production, &input, &world),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(production.save().unwrap(), saved);
}

fn held_right(x: u16) -> projectiles::UpdateInput {
    firing(projectiles::CannonInput {
        shoot: projectiles::ShootButton::Held,
        centre: centre(x),
        ..cannon(projectiles::MuzzleAim::Aimed(FiringDirection::Right))
    })
}

#[test]
fn muzzle_clearance_waits_for_spacing_and_rolls_back_only_a_real_launch() {
    let cooling = projectiles::State {
        cooldown: projectiles::ShotCooldown(2),
        ..projectiles::State::newly_created()
    };
    let world = world();
    let mut edge = admit(cooling.clone()).production;
    let mut inside = admit(cooling).production;
    let turn = quiet_turn(&mut edge, &held_right(255), &world).unwrap();
    assert_eq!(
        quiet_turn(&mut inside, &held_right(128), &world),
        Ok(turn.clone())
    );
    let output = turn
        .projectiles
        .and_then(ProjectileOutputs::contact)
        .unwrap();
    assert_eq!(output.events, []);
    let held = edge.projectiles().unwrap();
    assert_eq!(held.count, projectiles::ShotCount(0));
    assert_eq!(held.cooldown, projectiles::ShotCooldown(1));

    let saved = edge.save().unwrap();
    assert_eq!(saved, inside.save().unwrap());
    assert_eq!(
        quiet_turn(&mut edge, &held_right(255), &world),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(edge.save().unwrap(), saved);
    let retry = quiet_turn(&mut edge, &held_right(128), &world).unwrap();
    assert_eq!(quiet_turn(&mut inside, &held_right(128), &world), Ok(retry));
    assert_eq!(edge.save().unwrap(), inside.save().unwrap());
    assert_eq!(edge.projectiles().unwrap().count, projectiles::ShotCount(1));
}

#[test]
fn launch_clearance_precedes_the_first_reactive_muzzle_cell() {
    use data::level::{BlockKind, Bts};

    let cells = with_block(&open_cells(), 7 * 16 + 15, BlockKind::SpecialAir(Bts(0)));
    let terrain = QuietBeamWorld::new(16, 16, &cells).unwrap();
    let mut production = admit(projectiles::State::newly_created()).production;
    let saved = production.save().unwrap();
    assert_eq!(
        quiet_turn(&mut production, &held_right(250), &terrain),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(
        quiet_turn(&mut production, &held_right(240), &terrain),
        Err(REACTIVE_WORLD)
    );
    assert_eq!(production.save().unwrap(), saved);
}

#[test]
fn full_slots_fly_without_checking_an_ineligible_muzzle() {
    let flying = projectiles::ShotState::Flying {
        body: flying_body(128, 2),
        consumed: projectiles::ShotConsumption::Available,
    };
    let full = projectiles::State {
        slots: enum_map::EnumMap::from_array(std::array::repeat(flying)),
        count: projectiles::ShotCount(5),
        ..projectiles::State::newly_created()
    };
    let mut production = admit(full).production;
    let _ = quiet_turn(&mut production, &held_right(255), &world()).unwrap();
    let held = production.projectiles().unwrap();
    assert_eq!(held.count, projectiles::ShotCount(5));
    for shot in held.slots.values() {
        assert_eq!(
            shot.body().unwrap().centre(),
            types::Pair { x: 132, y: 128 }
        );
    }
}

#[test]
fn room_mismatch_and_outside_muzzle_cannot_create_shots_or_requests() {
    let ProjectileFixture { mut production, .. } = admit(state(128, 2));
    let world = world();
    let input = projectiles::UpdateInput {
        room: projectiles::RoomScreens(types::Pair { x: 2, y: 1 }),
        ..input()
    };
    let saved = production.save().unwrap();
    let advance =
        |run: &mut Production, given: &projectiles::UpdateInput| quiet_turn(run, given, &world);
    assert_eq!(
        advance(&mut production, &input),
        Err(ProductionFault::Unsupported(Unsupported::BeamWorld))
    );
    assert_eq!(production.save().unwrap(), saved);
    let outside = held_right(255);
    assert_eq!(
        advance(&mut production, &outside),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(production.save().unwrap(), saved);
}

#[test]
fn wrapping_flying_picture_refuses_the_entire_opportunity() {
    for slots in [16, 128] {
        last_slot(render::budget::TableSize::new(slots).unwrap());
    }
}

fn last_slot(slots: render::budget::TableSize) {
    use crate::production::weapons::FlyingDraw;
    use crate::state::video::NmiBatch;

    let ProjectileFixture { mut production, .. } = admit(state(128, 2));
    let previous = production.save().unwrap();
    let batch = NmiBatch {
        sprites: render::budget::Cursor::restore(
            render::budget::Rules { slots },
            slots.slots().strict_sub(1),
        )
        .unwrap(),
        ..NmiBatch::default()
    };
    let result = production.advance(
        ProjectileFrame::Ordinary {
            shot: Opportunity {
                input: &input(),
                world: &world(),
                contacts: &[opportunity(0, door(132))],
            },
            drawing: Some(FlyingDraw {
                phase: projectiles::FlickerPhase::Odd,
                view: &projectiles::DrawView::Normal(projectiles::ScreenOrigin(types::Pair {
                    x: 0,
                    y: 0,
                })),
                batch: &batch,
            }),
        }
        .into(),
    );
    assert_eq!(
        result,
        Err(ProductionFault::Unsupported(Unsupported::BeamDrawing))
    );
    assert_eq!(production.save().unwrap(), previous);
}

#[test]
fn an_unencodable_missile_picture_keeps_the_pending_picture_and_projectile_state() {
    use crate::production::intro_missile_scope::{Input, Presentation};
    use crate::production::sprite_budget::Refusal;
    let sprites = render::budget::Rules {
        slots: render::budget::TableSize::new(256).unwrap(),
    };
    let expanded = missile_content(sprites);
    let initial = one_missile_start();
    let mut game = admit_missiles(&initial, expanded, Rules::default());
    let saved = game.save().unwrap();
    let input = Input {
        world: &world(),
        turn: None,
        presentation: Presentation::Hidden,
    };
    let limit = crate::exact::sprites::Unencodable::OutsideTheTable;
    assert_eq!(
        game.advance(input.into()),
        Err(ProductionFault::Unsupported(Unsupported::Sprites(
            Refusal::Unencodable(limit)
        )))
    );
    assert_eq!(game.save().unwrap(), saved);
    assert_eq!(
        Production::restore(&saved, intro_missile_content(), Rules::default()).err(),
        Some(crate::production::AdmissionFault::ContentChanged)
    );
}

fn paired_shots() -> Production {
    let fixture = admit(room::flying());
    let seed = State {
        projectiles: fixture.production.projectiles().cloned().map(Box::new),
        progress: Some(session::progress::Progress::default()),
        ..State::default()
    };
    let bytes = crate::exact::checkpoint::save_world(&seed).unwrap();
    let live = Production::admit_world(
        seed,
        types::set_of([System::Progress, System::Projectiles]),
        fixture.content,
        fixture.rules,
    )
    .unwrap();
    assert_eq!(live.save().unwrap().state, bytes);
    live
}

#[test]
fn a_missing_shot_rolls_back_progress_before_the_retry() {
    use crate::production::FrameInput;
    let mut live = paired_shots();
    let saved = live.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        live.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Projectiles)
        ))
    );
    assert_eq!(live.save().unwrap(), saved);
    let mut restored =
        Production::restore(&saved, live.checkpoint_content(), Rules::default()).unwrap();
    let shot = input();
    let terrain = world();
    let frame = FrameInput {
        progress: Some(&reports),
        ..Opportunity {
            input: &shot,
            world: &terrain,
            contacts: &[],
        }
        .into()
    };
    let turn = live.advance(frame).unwrap();
    assert_ne!(turn.projectiles, None);
    assert_eq!(live.progress().unwrap().zebetites.get(), 1);
    assert_eq!(restored.advance(frame), Ok(turn));
    assert_eq!(live, restored);
}
