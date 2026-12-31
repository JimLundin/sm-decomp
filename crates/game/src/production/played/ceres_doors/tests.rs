use crate::production::played::tests::sprite_budget::{admission, room_snapshot, same_gameplay};
use crate::production::played::tests::{
    clock, content, hud_frame, inputs, passing, play, rules, state, state_at_stage,
};
use crate::production::played::{Fault, Frame, Outputs};
use crate::production::tests::fixtures;
use crate::production::{Production, SceneFrame, SceneOutputs};
use actors::door::phase::{Phase, Quarter};
use actors::door::{CeresDoor, DoorVariant};
use actors::population::stage::Stage;
use core::num::Wrapping;
use types::{Pair, Parts};

enum DoorPlacement {
    NearSamus,
    FartherRight,
}

impl DoorPlacement {
    fn door(self, phase: Phase, hold: u16) -> CeresDoor {
        let samus = fixtures::samus().position;
        let Wrapping(samus_x) = samus.x.pixel();
        let near = samus_x.wrapping_add(13);
        let x = Wrapping(match self {
            Self::NearSamus => near,
            Self::FartherRight => near.wrapping_add(200),
        });
        crate::production::played::tests::held_door(
            DoorVariant::DoorLeft,
            phase,
            hold,
            Pair {
                x,
                y: samus.y.pixel(),
            },
        )
    }
}

fn opening_ends(placement: DoorPlacement) -> CeresDoor {
    placement.door(Phase::Opening(Quarter::Fourth), 1)
}

#[test]
fn a_door_that_opens_this_frame_still_blocks_samus_moves() {
    let mut blocked = state(Vec::from([opening_ends(DoorPlacement::NearSamus)]));
    let _ = play(&mut blocked, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(
        blocked
            .station
            .doors()
            .next()
            .unwrap()
            .blocking(&rules().ceres, &content().door_program),
        None,
        "the door has opened by the end of the frame"
    );
    let mut open = state(Vec::from([DoorPlacement::NearSamus.door(Phase::Open, 2)]));
    let _ = play(&mut open, types::button::RIGHT, Stage::Calm).unwrap();
    let start = fixtures::samus().position.x;
    assert_eq!(
        open.samus.movement.position.x.cmp(&start),
        core::cmp::Ordering::Greater,
        "an open door lets her move right"
    );
    assert_eq!(
        blocked
            .samus
            .movement
            .position
            .x
            .cmp(&open.samus.movement.position.x),
        core::cmp::Ordering::Less,
        "a closing door holds her short of the open run"
    );
}

#[test]
fn in_the_escape_the_first_door_starts_a_shake_and_the_next_finds_it_under_way() {
    let far = opening_ends(DoorPlacement::FartherRight);
    let mut escaping = state_at_stage(
        Vec::from([opening_ends(DoorPlacement::NearSamus), far]),
        Stage::Escape,
    );
    let outputs = play(&mut escaping, types::Buttons::default(), Stage::Escape).unwrap();
    let shakes = Vec::from_iter(outputs.station.ceres_doors.iter().map(|run| run.shake));
    assert_ne!(
        shakes.first().expect("a first door"),
        &None,
        "shakes[0] must not be None"
    );
    assert_eq!(shakes.get(1), Some(&None));
    let length = shakes
        .first()
        .copied()
        .flatten()
        .expect("shakes[0] must not be None")
        .shake
        .length;
    assert_eq!(escaping.quake.remaining().0, length - 1);
    assert_eq!(
        outputs.quake.unwrap().actor_shake,
        types::quake::ActorShake::Asked
    );
}

#[test]
fn door_shake_sizes_keep_their_rules_identity_and_resume_at_the_next_offset() {
    use crate::production::RoomAdmission;
    use crate::production::played::room_video::RoomVideo;
    use session::progress::Progress;

    let room = state_at_stage(
        Vec::from([opening_ends(DoorPlacement::NearSamus)]),
        Stage::Escape,
    );
    let initial = snapshot(&room, &RoomVideo::default(), clock(), &Progress::default());
    for pixels in [1, 2, 3] {
        let settings = small_shake_rules(pixels);
        assert_eq!(
            canonical::try_identity_bytes(&settings.ceres.small).unwrap(),
            canonical::try_identity_bytes(&[u16::from(pixels), 4]).unwrap()
        );
        let entry = RoomAdmission::new(content(), settings).unwrap();
        let mut live = entry.admit(initial.clone()).unwrap();
        let first = advance_quake(&mut live);
        let step = i16::from(pixels);
        assert_eq!(first.back, Pair { x: step, y: step });
        assert_eq!(first.front, first.back);
        let saved = live.save().unwrap();
        let held = entry.restore(&saved).unwrap().room.quake;
        assert_eq!(held.remaining().0, 3);
        assert_eq!(held.phase, room.quake.phase.advanced());
        let mut restored = live.restore_from(&saved).unwrap();
        let next = advance_quake(&mut live);
        assert_eq!(next.back, Pair { x: -step, y: -step });
        assert_eq!(next, advance_quake(&mut restored));
        assert_eq!(live.save().unwrap(), restored.save().unwrap());
    }
}

fn small_shake_rules(pixels: u8) -> crate::production::played::Rules {
    let base = rules();
    crate::production::played::Rules {
        ceres: actors::population::rules::Rules {
            strong_below: 0,
            small: actors::population::stage::Shake {
                strength: types::quake::QuakeSize::new(pixels).unwrap(),
                length: 4,
            },
            ..base.ceres
        },
        ..base
    }
}

fn advance_quake(run: &mut Production) -> effects::quake::Effects {
    advance_doors(run, types::Buttons::default()).quake.unwrap()
}

fn advance_doors(run: &mut Production, buttons: types::Buttons) -> Outputs {
    let frame = Frame {
        inputs: &inputs(buttons),
        passing: &passing(),
        hud: hud_frame(),
    };
    run.advance(SceneFrame::Played(frame.into()).into())
        .unwrap()
        .scene
        .and_then(SceneOutputs::played)
        .unwrap()
        .room
}

#[test]
fn the_escape_refuses_the_shafts_overlay_and_leaves_state_as_it_was() {
    let mut escaping = state_at_stage(
        Vec::from([opening_ends(DoorPlacement::NearSamus)]),
        Stage::Escape,
    );
    crate::production::played::tests::set_station_head(
        &mut escaping.station.actors,
        &actors::population::roster::HeadActor::Lights,
    );
    let before = escaping.clone();
    assert_eq!(
        play(&mut escaping, types::Buttons::default(), Stage::Escape),
        Err(Fault::Escape)
    );
    assert_eq!(escaping, before);
}

fn other_suit_room() -> crate::production::played::State {
    let staged = state_at_stage(
        Vec::from([opening_ends(DoorPlacement::NearSamus)]),
        Stage::Escape,
    );
    let samus = staged.samus;
    let figure = samus.figure;
    crate::production::played::State {
        samus: player::State {
            figure: player::appearance::Figure {
                sprite: player::pose::Sprite::OtherSuit,
                ..figure
            },
            ..samus
        },
        ..staged
    }
}

#[test]
fn a_player_refusal_leaves_the_staged_door_turn_uncommitted() {
    use crate::production::played::frame::RoomTurnFrame;
    use crate::production::played::room_video::RoomVideo;
    use crate::production::played::{Frame, PictureSinks};
    use session::progress::Progress;

    let mut room = other_suit_room();
    let mut video = RoomVideo::default();
    let mut clock = clock();
    let mut progress = Progress::default();
    let before = snapshot(&room, &video, clock, &progress);
    let received = room.step(RoomTurnFrame {
        room_video: &mut video,
        clock: &mut clock,
        progress: &mut progress,
        turn: Frame {
            inputs: &inputs(types::Buttons::default()),
            passing: &passing(),
            hud: hud_frame(),
        },
        content: &content(),
        rules: &rules(),
        sinks: PictureSinks::ENCODE,
    });
    assert_eq!(
        received,
        Err(Fault::Player(player::Unplayed::Clip(
            before.room.samus.figure
        )))
    );
    assert_eq!(snapshot(&room, &video, clock, &progress), before);
}

fn snapshot(
    room: &crate::production::played::State,
    video: &crate::production::played::room_video::RoomVideo,
    clock: crate::production::played::frame::State,
    progress: &session::progress::Progress,
) -> crate::production::RoomSnapshot {
    crate::production::RoomSnapshot {
        room: room.clone(),
        video: Box::new(video.clone()),
        cartridge: None,
        clock,
        progress: progress.clone(),
    }
}

fn escape_doors(slots: u16, count: u16, near: CeresDoor) -> Production {
    let far = opening_ends(DoorPlacement::FartherRight);
    let others = (1..count).map(|offset| CeresDoor {
        position: Pair {
            x: far.position.x + Wrapping(offset) * Wrapping(8),
            ..far.position
        },
        ..far
    });
    let doors = std::iter::once(near).chain(others).collect();
    let entry = admission(slots);
    let room = state_at_stage(doors, Stage::Escape);
    entry.admit(room_snapshot(&entry, &room)).unwrap()
}

fn assert_door_turns(output: &Outputs, blockers: usize) {
    let pass = output.station.actor_pass.as_ref().unwrap();
    let turns = Vec::from_iter(pass.turns.iter().map(|turn| turn.at.ordinal()));
    assert_eq!(turns, Vec::from_iter(0..32));
    assert_eq!(pass.blocking.len(), blockers);
    assert_eq!(output.station.ceres_doors.len(), 32);
}

#[test]
fn reducing_the_sprite_budget_keeps_a_full_station_through_restore() {
    let near = opening_ends(DoorPlacement::NearSamus);
    // A door still blocks on its final opening turn. All 32 are open on the next turn.
    let mut normal = escape_doors(128, 32, near);
    let mut small = escape_doors(16, 32, near);
    for blockers in [32, 0, 0] {
        let original = advance_doors(&mut normal, types::button::RIGHT);
        let adjusted = advance_doors(&mut small, types::button::RIGHT);
        assert_door_turns(&adjusted, blockers);
        assert_eq!(original, adjusted);
        same_gameplay(&normal, &small);
        assert_eq!(
            normal.video().unwrap().batch.sprites.rules.slots.slots(),
            128
        );
        assert_eq!(small.video().unwrap().batch.sprites.rules.slots.slots(), 16);
        let restored = small.restore_from(&small.save().unwrap()).unwrap();
        assert_eq!(restored, small);
        small = restored;
    }
}

#[test]
fn only_the_near_door_blocks_movement_in_the_full_station() {
    let near = opening_ends(DoorPlacement::NearSamus);
    let open = DoorPlacement::NearSamus.door(Phase::Open, 2);
    let first =
        |count, door| advance_doors(&mut escape_doors(16, count, door), types::button::RIGHT);
    let blocked = first(32, near);
    let clear = first(32, open);
    let fewer = first(31, near);
    assert_door_turns(&clear, 31);
    assert_eq!(fewer.station.actor_pass.unwrap().turns.len(), 31);
    assert_ne!(blocked.movement, clear.movement);
    assert_eq!(blocked.movement, fewer.movement);
    assert_eq!(
        blocked.quake.unwrap().actor_shake,
        types::quake::ActorShake::Asked
    );
    let first_shake = blocked.station.ceres_doors.first().unwrap().shake.unwrap();
    assert_eq!(
        clear.station.ceres_doors.first().unwrap().shake,
        Some(first_shake)
    );
    assert_eq!(
        blocked
            .station
            .ceres_doors
            .iter()
            .filter_map(|run| run.shake)
            .count(),
        1
    );
}
