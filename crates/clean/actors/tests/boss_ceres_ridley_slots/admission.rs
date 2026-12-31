use super::{
    DoorVariant, HeadActor, RoomActor, ShaftTurnContent, Stage, StationActor, StationActors, VENT,
    door, english_cell, head, ordinary_door, overlay, restore, slot, warning_roster,
};
use actors::bosses::ridley::picture_program::{PictureProgramKind, PictureProgress, RidleyPicture};
use actors::population::{ActorContent, ActorRestoreRefusal};
use actors::vent::{MountedVent, Vent, VentPhase};
use actors::warning::picture::{WarningContent, heading_glow};
use actors::warning::state::{WarningPhase, WarningState, WarningTypingProgress};
use render::{ActorOwner, Colour};
use types::program::{At, Cursor, StepIndex, clip};

impl ShaftTurnContent {
    fn admission(&self) -> ActorContent<'_, u8> {
        ActorContent {
            doors: &self.doors,
            vents: &self.vents.programs,
            overlay: &self.overlay,
            ridley: &self.ridley,
            warning: None,
        }
    }
}

const INVALID: Cursor = Cursor {
    at: At::On(StepIndex(1000)),
    ..clip::START
};

#[test]
fn restore_reports_family_priority_and_the_original_slot() {
    let fixture = ShaftTurnContent::reference();
    let content = fixture.admission();
    let vent = Vent {
        phase: VentPhase::Playing(INVALID),
        ..VENT
    };
    let placed = door(DoorVariant::DoorLeft, Stage::Calm);
    let bad_door = StationActor::Room(RoomActor::Door(actors::door::CeresDoor {
        cursor: INVALID,
        ..placed
    }));
    for actor in [
        RoomActor::Vent(vent),
        RoomActor::MountedVent(MountedVent::new(vent)),
    ] {
        let entries = [head(&overlay()), ordinary_door(), StationActor::Room(actor)];
        let vents = StationActors::new(entries.to_vec()).unwrap();
        assert_eq!(
            restore(&vents).admit(&content),
            Err(ActorRestoreRefusal::Vent(slot(2)))
        );
        let mixed = StationActors::new(
            entries
                .into_iter()
                .chain([bad_door.clone(), bad_door.clone()])
                .collect(),
        )
        .unwrap();
        assert_eq!(
            restore(&mixed).admit(&content),
            Err(ActorRestoreRefusal::Door(slot(3)))
        );
    }
}

fn resumed_warning(state: WarningState, program: PictureProgramKind) -> StationActors {
    let actors = warning_roster(state);
    let previous = *actors.last_ridley().unwrap();
    let last = actors::bosses::ridley::CeresRidley {
        picture: Some(RidleyPicture {
            program,
            progress: PictureProgress::Settled,
        }),
        ..previous
    };
    let active = HeadActor::Warning { state, last };
    restore(&StationActors::new(Vec::from([head(&active)])).unwrap())
}

#[test]
fn warning_content_is_checked_before_the_retained_ridley() {
    let fixture = ShaftTurnContent::reference();
    let english = english_cell();
    let glow = heading_glow(
        ActorOwner(7),
        &std::array::repeat(std::array::repeat(Colour::BLACK)),
    )
    .unwrap();
    let words = WarningContent {
        schedule: &[],
        heading: &[],
        subtitle: None,
        english: &english,
        glow: &glow,
    };
    let programs = fixture.admission();
    let content = ActorContent {
        warning: Some(&words),
        ..programs
    };
    let ready = WarningState::ready();
    let valid = resumed_warning(ready, PictureProgramKind::Takeoff);
    assert_eq!(valid.admit(&content), Ok(()));
    assert_eq!(
        valid.admit(&fixture.admission()),
        Err(ActorRestoreRefusal::MissingWarningContent)
    );
    let wrong = resumed_warning(ready, PictureProgramKind::Roar);
    assert_eq!(wrong.admit(&content), Err(ActorRestoreRefusal::Ridley));
    let past = WarningState {
        phase: WarningPhase::Typing(WarningTypingProgress::Running(INVALID)),
        ..ready
    };
    let both = resumed_warning(past, PictureProgramKind::Roar);
    assert_eq!(both.admit(&content), Err(ActorRestoreRefusal::WarningPhase));
}
