#![cfg(test)]

mod door_fixture;
mod pad_fixture;
mod ridley_fixture;
mod vent_fixture;

use actors::bosses::ridley::baby::BabyProgram;
use actors::bosses::ridley::picture_program::{PictureProgramKind, PictureSignal, RidleyPictures};
use actors::door::DoorProgram;
use actors::shaft::look::FigureId;
use actors::shaft::overlay::OverlayProgram;
use actors::shaft::pad::PadProgram;
use actors::vent::program::{VentHold, VentProgram};
use actors::vent::puff::VentFacing;
use enum_map::EnumMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use types::program::{Frames, Program, Step, StepIndex};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stored<T> {
    content: T,
}

fn round_trip<T: std::fmt::Debug + PartialEq + Serialize + DeserializeOwned>(content: T) {
    let stored = Stored { content };
    let saved = toml::to_string(&stored).unwrap();
    assert_eq!(toml::from_str::<Stored<T>>(&saved).unwrap(), stored);
}

fn rejected<T: DeserializeOwned>(content: impl Serialize, reason: &str) -> Result<(), String> {
    let saved = toml::to_string(&Stored { content }).unwrap();
    let Err(error) = toml::from_str::<Stored<T>>(&saved) else {
        return Err(format!("admitted {saved}"));
    };
    assert!(error.message().contains(reason), "{error}");
    Ok(())
}

#[test]
fn reading_a_baby_program_checks_its_continuations() -> Result<(), String> {
    round_trip(ridley_fixture::baby_program());
    let mut rows = ridley_fixture::baby_rows();
    let choice = rows
        .steps_mut()
        .iter_mut()
        .find_map(|row| {
            if let Step::Family(choice) = row {
                Some(choice)
            } else {
                None
            }
        })
        .unwrap();
    choice.even = choice.odd;
    rejected::<BabyProgram>(rows, "invalid baby program")?;
    Ok(())
}

#[test]
fn reading_ridley_pictures_rebuilds_the_lift_show_and_checks_each_program() -> Result<(), String> {
    #[derive(Serialize)]
    struct PictureRows<T> {
        rows: T,
    }

    #[derive(Serialize)]
    struct Pictures<T> {
        roar_picture: PictureRows<T>,
        takeoff_picture: PictureRows<T>,
    }

    round_trip(ridley_fixture::pictures());
    let roar = || ridley_fixture::rows(PictureProgramKind::Roar);
    let takeoff = || ridley_fixture::rows(PictureProgramKind::Takeoff);
    let Program(mut missing_lift) = takeoff();
    missing_lift.retain(|row| !matches!(row, Step::Signal(PictureSignal::Lift(_))));
    for (offered_roar, offered_takeoff) in [(takeoff(), takeoff()), (roar(), Program(missing_lift))]
    {
        rejected::<RidleyPictures>(
            Pictures {
                roar_picture: PictureRows { rows: offered_roar },
                takeoff_picture: PictureRows {
                    rows: offered_takeoff,
                },
            },
            "invalid Ridley picture programs",
        )?;
    }
    Ok(())
}

#[test]
fn reading_a_door_program_checks_the_opening_cue() -> Result<(), String> {
    #[derive(Serialize)]
    struct DoorRows<E, R> {
        entries: E,
        rows: R,
    }

    let reference = door_fixture::reference();
    let entries = EnumMap::from_fn(|variant| reference.entry(variant));
    let mut rows = reference.rows().clone();
    for (index, row) in rows.steps_mut().iter_mut().enumerate() {
        if matches!(row, Step::Signal(_)) {
            *row = Step::Goto(StepIndex(index).next());
        }
    }
    rejected::<DoorProgram>(DoorRows { entries, rows }, "invalid door program")?;
    Ok(())
}

#[test]
fn reading_a_pad_requires_ordered_shows_and_a_return() -> Result<(), String> {
    round_trip(pad_fixture::reference());
    let [first, second] = pad_fixture::REFERENCE_SHOWS;
    let longer = pad_fixture::PadShow {
        look: second.look,
        hold: Frames::of::<7>(),
    };
    let custom = longer.program([first, second]);
    round_trip(custom.clone());

    let Program(mut rows) = custom.rows().clone();
    rows.insert(1, Step::Goto(StepIndex(0)));
    rejected::<PadProgram>(Program(rows), "invalid pad program")?;
    let mut custom_rows = custom.rows().clone();
    *custom_rows.steps_mut().last_mut().unwrap() = Step::Goto(StepIndex(1));
    rejected::<PadProgram>(custom_rows, "invalid pad program")?;
    Ok(())
}

#[test]
fn reading_an_overlay_requires_one_show_and_its_return() -> Result<(), String> {
    let overlay = OverlayProgram::new(FigureId(101), Frames::of::<3>());
    round_trip(overlay.clone());

    let Program(mut rows) = overlay.rows().clone();
    rows.insert(0, rows[0].clone());
    rejected::<OverlayProgram>(Program(rows), "invalid overlay program")?;
    let Program(mut overlay_rows) = overlay.rows().clone();
    let _ = overlay_rows.pop();
    rejected::<OverlayProgram>(Program(overlay_rows), "invalid overlay program")?;
    Ok(())
}

#[test]
fn reading_a_vent_requires_authored_puffs_followed_by_rest_and_return() -> Result<(), String> {
    let content = vent_fixture::vent_content();
    round_trip(content.clone());

    let Program(mut rows) = content.programs.for_facing(VentFacing::Down).rows().clone();
    let _ = rows.remove(0);
    rejected::<VentProgram>(Program(rows), "invalid vent program")?;

    let mut up_rows = content.programs.for_facing(VentFacing::Up).rows().clone();
    let authored_hold = up_rows
        .steps_mut()
        .iter_mut()
        .find_map(|row| {
            if let Step::Show { hold, .. } = row {
                Some(hold)
            } else {
                None
            }
        })
        .unwrap();
    *authored_hold = VentHold::Rest;
    rejected::<VentProgram>(up_rows, "invalid vent program")?;

    let mut left_rows = content.programs.for_facing(VentFacing::Left).rows().clone();
    *left_rows.steps_mut().last_mut().unwrap() = Step::Goto(StepIndex(1));
    rejected::<VentProgram>(left_rows, "invalid vent program")?;
    Ok(())
}

#[test]
fn restored_doors_keep_independent_contact_roles_and_supplied_radii() {
    use actors::door::{CeresDoor, DoorKind, DoorVariant};
    use actors::population::{rules::Rules, stage::Stage};
    use collision::DoorContact;
    use core::num::Wrapping;
    use types::{Hitbox, Pair};

    let program = door_fixture::reference();
    let position = Pair {
        x: Wrapping(37),
        y: Wrapping(59),
    };
    let restore = |variant| {
        let initial = CeresDoor::place(variant, position, Stage::Calm, &program).door;
        let saved = toml::to_string(&initial).unwrap();
        let restored: CeresDoor = toml::from_str(&saved).unwrap();
        assert!(program.admits(restored.variant, restored.cursor));
        restored
    };
    let ordinary = restore(DoorVariant::DoorLeft);
    let ridley = restore(DoorVariant::RidleyDoor);
    let ordinary_radius = Pair {
        x: Wrapping(3),
        y: Wrapping(8),
    };
    let ridley_radius = Pair {
        x: Wrapping(13),
        y: Wrapping(21),
    };
    let rules = Rules {
        door_radii: EnumMap::from_fn(|kind| match kind {
            DoorKind::Door | DoorKind::ShaftDoor => ordinary_radius,
            DoorKind::RidleyDoor | DoorKind::GetawayWall => ridley_radius,
        }),
        ..Rules::default()
    };

    assert_eq!(
        ordinary.shot_contact(&rules, &program),
        Some(DoorContact::WithoutFigure)
    );
    assert_eq!(ridley.shot_contact(&rules, &program), None);
    assert_eq!(
        ordinary.blocking(&rules, &program),
        Some(Hitbox {
            centre: position,
            radius: ordinary_radius
        })
    );
    assert_eq!(
        ridley.blocking(&rules, &program),
        Some(Hitbox {
            centre: position,
            radius: ridley_radius
        })
    );
}
