use super::super::*;
use crate::production::weapons::ActorSlotIdentity;
use crate::production::weapons::{ActorOccurrence, DoorOpportunity, Opportunity, QuietBeamWorld};

use crate::weapons_projectiles_bridge::{PowerContent, clip_id, firing_direction, heading};
use data::assets::{projectile as asset, samus};
use player::pose::FiringDirection;
use projectiles as beam;
use std::num::Wrapping;

fn content() -> PowerContent {
    let clip = asset::Clip {
        frames: vec![asset::Frame {
            hold: asset::Hold::try_from(3).unwrap(),
            picture: samus::SpriteId(0),
            radius: asset::Radius { x: 2, y: 2 },
            trail_appearance: asset::TrailAppearanceId(0),
        }],
        end: asset::ClipEnd::RepeatFrom(samus::FrameNumber(0)),
    };
    let flight = asset::Headings {
        up_facing_right: clip.clone(),
        up_right: clip.clone(),
        right: clip.clone(),
        down_right: clip.clone(),
        down_facing_right: clip.clone(),
        down_facing_left: clip.clone(),
        down_left: clip.clone(),
        left: clip.clone(),
        up_left: clip.clone(),
        up_facing_left: clip.clone(),
    };
    PowerContent::new(asset::Content {
        power: asset::PowerBeam {
            sheet: samus::SpriteSheet {
                sprites: vec![data::spritemap::Spritemap {
                    entries: vec![data::spritemap::SpritemapEntry::default()],
                }],
                ..Default::default()
            },
            flight,
            impact: asset::Clip {
                end: asset::ClipEnd::Remove,
                ..clip
            },
            damage: asset::Damage::try_from(8).unwrap(),
            trails: vec![asset::TrailAppearance::Inactive],
            trail_presentation: asset::TrailPresentation::EndsImmediately,
        },
        muzzles: vec![],
    })
    .unwrap()
}

#[test]
fn shared_directions_name_each_weapons_flight_clip() {
    let content = content();
    for direction in asset::FLIGHT_HEADINGS {
        let model_heading = heading(direction);
        assert_eq!(format!("{model_heading:?}"), format!("{direction:?}"));
        assert_eq!(firing_direction(model_heading), direction);
        let clip = &content.model().flying_clips[model_heading];
        assert_eq!(*clip, clip_id(asset::ClipId::Flight(direction)));
        assert!(content.model().clips.contains_key(clip));
    }
}

fn state(x: u16, radius: u8) -> beam::State {
    let mut state = beam::State::reset(enum_map::EnumMap::from_fn(|_| types::Pair {
        x: beam::PixelFraction(0),
        y: beam::PixelFraction(0),
    }));
    state.count = beam::ShotCount(1);
    state.slots[beam::ShotSlot::Slot0] = beam::ShotState::Flying {
        consumed: beam::ShotConsumption::Available,
        body: beam::ShotBody {
            kind: beam::ShotKind::Beam,
            position: types::Pair {
                x: beam::FixedPosition::from_parts(x, beam::PixelFraction(0)),
                y: beam::FixedPosition::from_parts(128, beam::PixelFraction(0)),
            },
            heading: beam::Heading::Right,
            speed: types::Pair {
                x: beam::BeamSpeed(1024),
                y: beam::BeamSpeed(0),
            },
            radius: types::Pair {
                x: beam::Radius(radius),
                y: beam::Radius(radius),
            },
            damage: beam::Damage::new(8).unwrap(),
            trail: beam::FrameWord(1),
            clip: clip_id(asset::ClipId::Flight(FiringDirection::Right)),
            next_frame: beam::ClipFrame::new(0, 1).unwrap(),
            remaining_hold: beam::FrameWord(1),
            picture: Some(crate::weapons_projectiles_bridge::picture(0)),
            trail_appearance: None,
        },
    };
    state
}

#[test]
fn flying_shot_retains_the_saved_consumption_byte() {
    #[derive(serde::Serialize)]
    enum SavedShot<'a> {
        Free,
        Flying {
            body: &'a beam::ShotBody,
            consumed: bool,
        },
    }

    let _ = SavedShot::Free;
    let state = state(128, 2);
    let body = state.slots[beam::ShotSlot::Slot0].body().unwrap();
    for consumed in [false, true] {
        let saved = canonical::to_bytes(&SavedShot::Flying { body, consumed });
        let flying = beam::ShotState::Flying {
            body: body.clone(),
            consumed: beam::ShotConsumption::from(consumed),
        };
        assert_eq!(canonical::to_bytes(&flying), saved);
        assert_eq!(canonical::from_bytes(&saved), Ok(flying));
    }
}

fn input() -> beam::UpdateInput {
    beam::UpdateInput {
        mode: types::weapons::UpdateMode::ShotsOnly,
        clock: beam::CannonClock::Running,
        cannon: beam::CannonInput {
            shoot: beam::ShootButton::Up,
            new_press: beam::ShootPress::None,
            previous_new_press: beam::ShootPress::None,
            muzzle: beam::Muzzle {
                aim: beam::MuzzleAim::Forbidden,
                lift: 0,
                stationary: enum_map::EnumMap::from_fn(|_| beam::Offset { x: 0, y: 0 }),
                moving: enum_map::EnumMap::from_fn(|_| beam::Offset { x: 0, y: 0 }),
            },
            previous_muzzle: beam::MuzzleAim::Forbidden,
            muzzle_motion: beam::MuzzleMotion::Stationary,
            pending_aim: None,
            centre: beam::SamusCentre(types::Pair { x: 128, y: 128 }),
        },
        inheritance: beam::Inheritance::stationary(),
        camera: beam::ScreenOrigin(types::Pair { x: 0, y: 0 }),
        room: beam::RoomScreens(types::Pair { x: 1, y: 1 }),
    }
}

fn world() -> QuietBeamWorld {
    QuietBeamWorld::new(16, 16, &vec![data::level::BlockKind::default(); 256]).unwrap()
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
        .collect::<Vec<_>>();
    QuietBeamWorld::new(16, 16, &cells).unwrap()
}

#[test]
fn actual_solid_cells_block_only_when_every_contact_cell_blocks() {
    use data::level::{BlockKind, Bts};
    for (bottom, impact) in [
        (BlockKind::default(), false),
        (BlockKind::Solid(Bts(0)), true),
    ] {
        let world = ordinary_world(bottom);
        let input = input();
        let (mut production, _, _) = admit(state(128, 2));
        let ProductionOutputs::Systems(bus) = production
            .advance(
                Opportunity {
                    input: &input,
                    world: &world,
                    contacts: &[],
                }
                .into(),
            )
            .unwrap()
        else {
            panic!("weapons output")
        };
        let Some(ProjectileOutputs::Contact(output)) = bus.projectiles else {
            panic!("projectile contact")
        };
        let held = production.world().unwrap().projectiles.as_deref().unwrap();
        assert_eq!(
            matches!(
                held.slots[beam::ShotSlot::Slot0],
                beam::ShotState::Impact { .. }
            ),
            impact
        );
        if impact {
            assert!(matches!(
                output.events.as_slice(),
                [
                    beam::Event::Trail { .. },
                    beam::Event::ImpactSound(beam::ShotSlot::Slot0)
                ]
            ));
        } else {
            assert!(matches!(
                output.events.as_slice(),
                [beam::Event::Trail { .. }]
            ));
        }
    }
}

#[test]
fn reached_unsupported_cell_discards_prior_query_motion_and_trail() {
    let world = ordinary_world(data::level::BlockKind::new(0x9, 0));
    let input = input();
    let (mut production, _, _) = admit(state(128, 2));
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[]
            }
            .into()
        ),
        Err(ProductionFault::Unsupported(Unsupported::ReactiveBeamWorld))
    );
    assert_eq!(production.save().unwrap(), saved);
}

fn admit(state: beam::State) -> (Production, ProductionContent, ProductionRules) {
    let content = ProductionContent::Systems(Box::new(Content {
        projectiles: Some(ProjectileContent::Ordinary(Box::new(content()))),
        ..Content::default()
    }));
    let rules = ProductionRules::Systems(Box::default());
    (
        Production::admit(
            OwnedState::Systems {
                world: Box::new(State {
                    projectiles: Some(Box::new(state)),
                    ..State::default()
                }),
                selection: Selection::from_fn(|system| system == System::Projectiles),
            },
            content.clone(),
            rules.clone(),
        )
        .unwrap(),
        content,
        rules,
    )
}

fn opportunity(occurrence: usize, door: collision::DoorContact) -> DoorOpportunity {
    DoorOpportunity {
        occurrence: ActorOccurrence(occurrence),
        actor: ActorSlotIdentity(u8::try_from(occurrence).unwrap()),
        conditions: collision::ContactConditions {
            actor_updates_enabled: true,
            interactions_enabled: true,
            samus_time_stopped: false,
            enemies_stopped_in_time: false,
            processing_membership: true,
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
    let (mut production, content, rules) = admit(state(128, 2));
    let input = input();
    let world = world();
    let contacts = [
        opportunity(0, collision::DoorContact::Passable),
        opportunity(1, door(132)),
        opportunity(2, door(200)),
        opportunity(3, door(132)),
    ];
    let ProductionOutputs::Systems(bus) = production
        .advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &contacts,
            }
            .into(),
        )
        .unwrap()
    else {
        panic!("weapons output");
    };
    let Some(ProjectileOutputs::Contact(output)) = bus.projectiles else {
        panic!("projectile contact")
    };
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
            Some(beam::ShotSlot::Slot0),
            None,
            Some(beam::ShotSlot::Slot0)
        ]
    );
    assert_eq!(
        output.events,
        vec![beam::Event::Trail {
            slot: beam::ShotSlot::Slot0,
            position: types::Pair {
                x: beam::FixedPosition::from_parts(128, beam::PixelFraction(0)),
                y: beam::FixedPosition::from_parts(128, beam::PixelFraction(0))
            },
            picture: Some(crate::weapons_projectiles_bridge::picture(0)),
            appearance: None
        }]
    );
    let held = production.world().unwrap().projectiles.as_deref().unwrap();
    let beam::ShotState::Flying { body, consumed } = &held.slots[beam::ShotSlot::Slot0] else {
        panic!("retained shot");
    };
    assert_eq!(*consumed, beam::ShotConsumption::Consumed);
    assert_eq!(body.position.x.integer(), 132);
    let mut restored = Production::restore(&production.save().unwrap(), content, rules).unwrap();
    let next = production
        .advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[],
            }
            .into(),
        )
        .unwrap();
    assert_eq!(
        restored.advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[]
            }
            .into()
        ),
        Ok(next)
    );
    assert_eq!(production.state(), restored.state());
    let held = production.world().unwrap().projectiles.as_deref().unwrap();
    assert!(matches!(
        held.slots[beam::ShotSlot::Slot0],
        beam::ShotState::Free { .. }
    ));
    assert_eq!(held.count.0, 0);
}

#[test]
fn callback_suppressed_outside_and_oversized_spans_refuse_before_any_publication() {
    let input = input();
    let world = world();
    for (x, radius, reason) in [
        (260, 2, Unsupported::BeamContinuation),
        (128, 200, Unsupported::BeamSpan),
    ] {
        assert!(
            !beam::edge_geometry(
                types::Pair { x, y: 128 },
                types::Pair {
                    x: beam::Radius(radius),
                    y: beam::Radius(radius)
                },
                beam::BeamSpeed(1024),
                beam::Axis::Horizontal,
            )
            .requested(1)
        );
        let (mut production, _, _) = admit(state(x, radius));
        let saved = production.save().unwrap();
        assert_eq!(
            production.advance(
                Opportunity {
                    input: &input,
                    world: &world,
                    contacts: &[]
                }
                .into()
            ),
            Err(ProductionFault::Unsupported(reason))
        );
        assert_eq!(production.save().unwrap(), saved);
    }
}

#[test]
fn post_update_continuation_failure_discards_movement_and_trail_publication() {
    let (mut production, _, _) = admit(state(244, 2));
    let input = input();
    let world = world();
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[],
            }
            .into()
        ),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(production.save().unwrap(), saved);
}

#[test]
fn room_mismatch_and_outside_muzzle_cannot_create_shots_or_requests() {
    let (mut production, _, _) = admit(state(128, 2));
    let world = world();
    let mut input = input();
    input.room.0.x = 2;
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[]
            }
            .into()
        ),
        Err(ProductionFault::Unsupported(Unsupported::BeamWorld))
    );
    assert_eq!(production.save().unwrap(), saved);
    input.room.0.x = 1;
    input.mode = types::weapons::UpdateMode::CannonAndShots;
    input.cannon.shoot = beam::ShootButton::Held;
    input.cannon.muzzle.aim = beam::MuzzleAim::Aimed(beam::Heading::Right);
    input.cannon.centre.0.x = 255;
    assert_eq!(
        production.advance(
            Opportunity {
                input: &input,
                world: &world,
                contacts: &[]
            }
            .into()
        ),
        Err(ProductionFault::Unsupported(Unsupported::BeamContinuation))
    );
    assert_eq!(production.save().unwrap(), saved);
}

#[test]
fn wrapping_flying_picture_refuses_the_entire_opportunity() {
    use crate::production::weapons::FlyingDraw;
    use crate::state::video::NmiBatch;
    use render::budget::SlotsUsed;

    let (mut production, _, _) = admit(state(128, 2));
    let previous = production.save().unwrap();
    let batch = NmiBatch {
        sprites: SlotsUsed(127),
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
                phase: beam::FlickerPhase::Odd,
                view: &beam::DrawView::Normal(beam::ScreenOrigin(types::Pair { x: 0, y: 0 })),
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
