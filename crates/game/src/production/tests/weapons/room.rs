use super::{Content, Production, ProductionFault, Rules, System, Unsupported};
use crate::production::played::tests::{
    advance_clock_turn, content, ordinary_clock_snapshot, rules,
};
use crate::production::{AdmissionFault, PowerRoomSnapshot, RoomAdmission, power};
use projectiles::{FixedPosition, PixelFraction, ShotSlot, State};
use types::Pair;

pub(super) fn flying() -> State {
    let shot = super::holding(projectiles::ShotBody {
        position: Pair {
            x: FixedPosition::from_parts(128, PixelFraction(1)),
            y: FixedPosition::from_parts(128, PixelFraction(2)),
        },
        ..super::flying_body(128, 2)
    });
    State {
        cooldown: projectiles::ShotCooldown(12),
        ..shot
    }
}

fn admit(entry: &RoomAdmission, snapshot: PowerRoomSnapshot) -> Production {
    entry
        .admit_power(
            snapshot,
            Box::new(super::content()),
            projectiles::Rules::REFERENCE,
        )
        .unwrap()
}

fn snapshot(shots: State) -> PowerRoomSnapshot {
    PowerRoomSnapshot {
        room: ordinary_clock_snapshot(),
        shots: Box::new(shots),
    }
}

#[test]
fn a_room_snapshot_keeps_the_consumed_shot() {
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let mut consumed = flying();
    consumed.consume(ShotSlot::Slot0);
    let free = State::reset(enum_map::EnumMap::from_fn(|_| Pair {
        x: PixelFraction(9),
        y: PixelFraction(7),
    }));
    for shots in [free, flying(), consumed] {
        let expected = snapshot(shots);
        let live = admit(&entry, expected.clone());
        let saved = live.save().unwrap();
        assert_eq!(live.projectiles(), Some(expected.shots.as_ref()));
        assert_eq!(
            RoomAdmission::into_room(live.clone()).err(),
            Some(AdmissionFault::WrongScope)
        );
        let restored =
            Production::restore(&saved, live.checkpoint_content(), live.full_context().rules)
                .unwrap();
        for mut run in [restored, live.restore_from(&saved).unwrap()] {
            assert_eq!(
                advance_clock_turn(&mut run),
                Err(ProductionFault::Unsupported(Unsupported::Power(
                    power::Refusal::UnsupportedVisit
                )))
            );
            assert_eq!(run.save().unwrap(), saved);
            let extracted = RoomAdmission::into_power_room(run).unwrap();
            assert_eq!(extracted, expected);
            let resumed = admit(&entry, extracted);
            assert_eq!(resumed, live);
            assert_eq!(resumed.save().unwrap(), saved);
        }
    }
}

#[test]
fn the_next_scoped_weapon_update_moves_or_removes_the_restored_shot_once() {
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let mut consumed = flying();
    consumed.consume(ShotSlot::Slot0);
    let moved = Pair {
        x: FixedPosition::from_parts(132, PixelFraction(0x1001)),
        y: FixedPosition::from_parts(128, PixelFraction(2)),
    };
    for (shots, expected) in [(flying(), Some(moved)), (consumed, None)] {
        let mut direct = super::admit(shots.clone()).production;
        let live = admit(&entry, snapshot(shots));
        let restored = live.restore_from(&live.save().unwrap()).unwrap();
        let held = RoomAdmission::into_power_room(restored).unwrap();
        let mut resumed = super::admit(*held.shots).production;
        assert_eq!(next_position(&mut direct, &mut resumed), expected);
        assert_eq!(
            next_position(&mut direct, &mut resumed).is_some(),
            expected.is_some()
        );
    }
}

fn next_position(direct: &mut Production, resumed: &mut Production) -> Option<Pair<FixedPosition>> {
    let input = super::input();
    let world = super::world();
    let events = super::quiet_turn(direct, &input, &world).unwrap();
    assert_eq!(super::quiet_turn(resumed, &input, &world), Ok(events));
    assert_eq!(resumed.composed().unwrap(), direct.composed().unwrap());
    let pool = resumed.projectiles().unwrap();
    pool.slots[ShotSlot::Slot0].body().map(|shot| shot.position)
}

fn room_world(
    held: crate::production::RoomSnapshot,
) -> crate::State<flow::modes::OpeningMusicState> {
    crate::State {
        mode: Some(crate::ModeState::Played(Box::new(held.room))),
        video: Some(crate::VideoState::Room(held.video)),
        cartridge: held.cartridge,
        progress: Some(held.progress),
        frame_clock: Some(held.clock),
        ..crate::State::default()
    }
}

#[test]
fn only_an_ordinary_pool_and_its_own_assets_can_share_the_room() {
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let live = admit(&entry, snapshot(flying()));
    let scene = types::set_of([System::Scene]);
    let mixed = types::set_of([System::Scene, System::Projectiles]);
    let no_shots = room_world(live.room_snapshot().unwrap().clone());
    let world = crate::State {
        projectiles: Some(Box::new(flying())),
        ..no_shots.clone()
    };
    let context = live.full_context();
    let no_assets = Content {
        projectiles: None,
        ..context.content.clone()
    };
    let missiles = Content {
        projectiles: super::intro_missile_content().projectiles,
        ..context.content.clone()
    };
    for (selection, state, assets) in [
        (scene, &no_shots, &context.content),
        (scene, &world, &no_assets),
        (scene, &world, &missiles),
        (mixed, &world, &context.content),
    ] {
        assert_eq!(
            Production::admit_world(
                state.clone(),
                selection,
                assets.clone(),
                context.rules.clone()
            )
            .err(),
            Some(AdmissionFault::WrongScope)
        );
    }
}

#[test]
fn restore_checks_the_power_assets_rules_and_pool() {
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let live = admit(&entry, snapshot(flying()));
    let invalid = State {
        count: projectiles::ShotCount(0),
        ..flying()
    };
    let invalid_world = crate::production::scope::RoomState::new(
        live.room_snapshot().unwrap().clone(),
        Some(Box::new(invalid)),
    );
    let saved = live.save().unwrap();
    let corrupted = crate::production::SavedProduction {
        state: canonical::try_to_bytes(&invalid_world).unwrap(),
        ..saved.clone()
    };
    assert_eq!(
        live.restore_from(&corrupted).err(),
        Some(AdmissionFault::Weapons(
            crate::weapons_projectiles_bridge::Fault::Applicability
        ))
    );
    assert_eq!(
        entry.restore(&saved).err(),
        Some(AdmissionFault::ContentChanged)
    );
    let original = live.full_context();
    let changed = Rules {
        projectiles: projectiles::Rules {
            acceleration: projectiles::BeamSpeed(19),
            ..live.context.rules.projectiles
        },
        ..original.rules
    };
    assert_eq!(
        Production::restore(&saved, live.checkpoint_content(), changed).err(),
        Some(AdmissionFault::RulesChanged)
    );
}

#[test]
fn mixed_room_retains_its_selection_and_snapshot() {
    use crate::production::tests::fixtures;
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let expected = ordinary_clock_snapshot();
    let held = room_world(expected.clone());
    let inputs = entry.context();
    let scene = crate::State {
        audio: Some(Box::new(fixtures::transport())),
        ..held
    };
    let mut live = Production::admit_world(
        scene,
        types::set_of([System::Scene, System::Audio]),
        Content {
            audio: Some(Box::new(fixtures::audio_content())),
            ..inputs.content
        },
        inputs.rules,
    )
    .unwrap();
    let saved = live.save().unwrap();
    assert_eq!(
        advance_clock_turn(&mut live),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Audio)
        ))
    );
    assert_eq!(live.save().unwrap(), saved);
    let restored = live.restore_from(&saved).unwrap();
    assert_eq!(restored, live);
    assert_eq!(RoomAdmission::into_room(restored), Ok(expected));
}

#[test]
fn progress_and_room_step_the_same_snapshot_after_a_refused_cut() {
    use crate::production::{FrameInput, SceneFrame, played};
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let inputs = entry.context();
    let world = room_world(ordinary_clock_snapshot());
    let bytes = crate::exact::checkpoint::save_world(&world).unwrap();
    let mut live = Production::admit_world(
        world,
        types::set_of([System::Scene, System::Progress]),
        inputs.content,
        inputs.rules,
    )
    .unwrap();
    let saved = live.save().unwrap();
    assert_eq!(saved.state, bytes);
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        live.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(live.save().unwrap(), saved);
    let mut resumed = live.restore_from(&saved).unwrap();
    let frame = played::Frame {
        inputs: &played::tests::inputs(types::Buttons::default()),
        passing: &played::tests::passing(),
        hud: played::tests::hud_frame(),
    };
    let input = FrameInput {
        scene: Some(SceneFrame::Played(frame.into())),
        progress: Some(&reports),
        ..FrameInput::default()
    };
    let bus = live.advance(input).unwrap();
    assert_eq!(resumed.advance(input), Ok(bus));
    assert_eq!(live.room_snapshot().unwrap().progress.zebetites.get(), 1);
    assert_eq!(resumed, live);
}
