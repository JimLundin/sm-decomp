use super::{
    Fault, Progress, RoomVideo, State, content, quiet_snapshot, rules, set_station_head, state,
};
use crate::production::played::station::ActorFault;
use crate::production::{AdmissionFault, RoomAdmission};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::getaway::progress::GetawayState;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::phase::RidleyPhase;
use actors::bosses::ridley::picture_program::{PictureProgramKind, PictureProgress, RidleyPicture};
use actors::door::{CeresDoor, DoorVariant};
use actors::population::ActorRestoreRefusal;
use actors::population::roster::HeadActor;
use actors::population::stage::Stage;
use actors::slots::Slot;
use actors::warning::state::WarningState;
use types::program::{At, Cursor, StepIndex};

fn refusal(admission: &RoomAdmission, room: &State) -> Option<AdmissionFault> {
    let snapshot = quiet_snapshot(room, &RoomVideo::default(), &Progress::default());
    let saved = admission.save(&snapshot).unwrap();
    let refused = admission.admit(snapshot).err();
    assert_eq!(admission.restore(&saved).err(), refused);
    refused
}

pub(super) fn returned() -> CeresRidley {
    let placed = CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::WarningReady),
        picture: Some(RidleyPicture {
            program: PictureProgramKind::Takeoff,
            progress: PictureProgress::Settled,
        }),
        ..placed
    }
}

#[test]
fn a_mismatched_ridley_picture_is_refused_at_room_admission_and_restore() {
    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let mut room = state(Vec::new());
    let boss = returned();
    set_station_head(&mut room.station.actors, &HeadActor::Ridley(boss));
    assert_eq!(refusal(&admission, &room), None);
    let mismatched = CeresRidley {
        phase: RidleyPhase::Holding,
        ..boss
    };
    set_station_head(&mut room.station.actors, &HeadActor::Ridley(mismatched));
    assert_eq!(
        refusal(&admission, &room),
        Some(AdmissionFault::Played(Fault::ActorRestore(
            ActorRestoreRefusal::Ridley
        )))
    );
}

fn invalid_door(admission: &RoomAdmission) -> CeresDoor {
    let placed = CeresDoor::place(
        DoorVariant::DoorLeft,
        returned().position,
        Stage::Calm,
        &admission.content().door_program,
    )
    .door;
    CeresDoor {
        cursor: Cursor {
            at: At::On(StepIndex(1000)),
            ..placed.cursor
        },
        ..placed
    }
}

#[test]
fn warning_precedes_door_and_shaft_consistency_precedes_door() {
    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let mut room = state(Vec::from([invalid_door(&admission)]));
    assert_eq!(
        refusal(&admission, &room),
        Some(AdmissionFault::Played(Fault::ActorRestore(
            ActorRestoreRefusal::Door(Slot::FIRST)
        )))
    );
    set_station_head(&mut room.station.actors, &HeadActor::Lights);
    room.station.enter_stage(Stage::Escape);
    assert_eq!(
        refusal(&admission, &room),
        Some(AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE
        )))
    );
    set_station_head(
        &mut room.station.actors,
        &HeadActor::Warning {
            state: WarningState::ready(),
            last: returned(),
        },
    );
    assert_eq!(
        refusal(&admission, &room),
        Some(AdmissionFault::Played(Fault::ActorRestore(
            ActorRestoreRefusal::MissingWarningContent
        )))
    );
}
