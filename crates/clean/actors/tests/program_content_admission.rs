#![cfg(test)]

mod door_fixture;
mod pad_fixture;
mod ridley_fixture;
mod vent_fixture;

use actors::bosses::ridley::baby::{BabyChoice, BabyFamily, BabyProgram};
use actors::bosses::ridley::picture_program::{PictureProgramKind, PictureSignal, RidleyPictures};
use actors::door::{CeresDoor, DoorKind, DoorProgram, DoorVariant};
use actors::population::{rules::Rules, stage::Stage};
use actors::shaft::look::FigureId;
use actors::shaft::overlay::OverlayProgram;
use actors::shaft::pad::PadProgram;
use actors::vent::program::{VentFamily, VentHold, VentProgram};
use actors::vent::puff::VentFacing;
use collision::DoorContact;
use core::num::Wrapping;
use enum_map::EnumMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use types::program::{Frames, Program, Step, StepIndex};
use types::{Hitbox, Pair, Px, Radius};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stored<T> {
    content: T,
}

fn round_trip<T: std::fmt::Debug + PartialEq + Serialize + DeserializeOwned>(content: T) {
    let stored = Stored { content };
    let saved = toml::to_string(&stored).unwrap();
    assert_eq!(toml::from_str::<Stored<T>>(&saved).unwrap(), stored);
}

fn rejected<T: DeserializeOwned, C: Serialize>(content: C, reason: &str) {
    let saved = toml::to_string(&Stored { content }).unwrap();
    let refusal = toml::from_str::<Stored<T>>(&saved).err();
    assert_ne!(
        refusal.as_ref().map(toml::de::Error::message),
        None,
        "admitted {saved}"
    );
    let error = refusal.unwrap();
    assert_ne!(error.message().find(reason), None, "{error}");
}

#[test]
fn reading_a_baby_program_checks_its_continuations() {
    round_trip(ridley_fixture::baby_program());
    rejected::<BabyProgram, _>(
        with_twin_choice(ridley_fixture::baby_rows()),
        "invalid baby program",
    );
}

fn with_twin_choice(mut rows: Program<BabyFamily>) -> Program<BabyFamily> {
    let choice = rows
        .steps_mut()
        .iter_mut()
        .find_map(|row| match row {
            Step::Family(choice) => Some(choice),
            Step::Show { .. }
            | Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::End => None,
        })
        .unwrap();
    *choice = BabyChoice {
        odd: choice.odd,
        even: choice.odd,
    };
    rows
}

#[test]
fn reading_ridley_pictures_rebuilds_the_lift_show_and_checks_each_program() {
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
        rejected::<RidleyPictures, _>(
            Pictures {
                roar_picture: PictureRows { rows: offered_roar },
                takeoff_picture: PictureRows {
                    rows: offered_takeoff,
                },
            },
            "invalid Ridley picture programs",
        );
    }
}

#[test]
fn reading_a_door_program_checks_the_opening_cue() {
    #[derive(Serialize)]
    struct DoorRows<E, R> {
        entries: E,
        rows: R,
    }

    let reference = door_fixture::reference();
    let entries = EnumMap::from_fn(|variant| reference.entry(variant));
    let Program(steps) = reference.rows().clone();
    let rows = Program(
        steps
            .into_iter()
            .enumerate()
            .map(|(index, row)| match row {
                Step::Signal(_) => Step::Goto(StepIndex(index).next()),
                kept @ (Step::Show { .. }
                | Step::Goto(_)
                | Step::Repeat { .. }
                | Step::Spawn(_)
                | Step::Family(_)
                | Step::End) => kept,
            })
            .collect(),
    );
    rejected::<DoorProgram, _>(DoorRows { entries, rows }, "invalid door program");
}

#[test]
fn reading_a_pad_requires_ordered_shows_and_a_return() {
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
    rejected::<PadProgram, _>(Program(rows), "invalid pad program");
    let Program(mut custom_rows) = custom.rows().clone();
    let _ = custom_rows.pop().unwrap();
    custom_rows.push(Step::Goto(StepIndex(1)));
    rejected::<PadProgram, _>(Program(custom_rows), "invalid pad program");
}

#[test]
fn reading_an_overlay_requires_one_show_and_its_return() {
    let overlay = OverlayProgram::new(FigureId(101), Frames::of::<3>());
    round_trip(overlay.clone());

    let Program(mut rows) = overlay.rows().clone();
    rows.insert(0, rows.first().cloned().unwrap());
    rejected::<OverlayProgram, _>(Program(rows), "invalid overlay program");
    let Program(mut overlay_rows) = overlay.rows().clone();
    let _ = overlay_rows.pop();
    rejected::<OverlayProgram, _>(Program(overlay_rows), "invalid overlay program");
}

#[test]
fn reading_a_vent_requires_authored_puffs_followed_by_rest_and_return() {
    let content = vent_fixture::vent_content();
    round_trip(content.clone());

    let Program(mut rows) = content.programs.for_facing(VentFacing::Down).rows().clone();
    let _ = rows.remove(0);
    rejected::<VentProgram, _>(Program(rows), "invalid vent program");

    let up_rows = content.programs.for_facing(VentFacing::Up).rows().clone();
    rejected::<VentProgram, _>(with_resting_hold(up_rows), "invalid vent program");

    let Program(mut left_rows) = content.programs.for_facing(VentFacing::Left).rows().clone();
    let _ = left_rows.pop().unwrap();
    left_rows.push(Step::Goto(StepIndex(1)));
    rejected::<VentProgram, _>(Program(left_rows), "invalid vent program");
}

fn with_resting_hold(mut rows: Program<VentFamily>) -> Program<VentFamily> {
    let authored_hold = rows
        .steps_mut()
        .iter_mut()
        .find_map(|row| match row {
            Step::Show { hold, .. } => Some(hold),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
        .unwrap();
    *authored_hold = VentHold::Rest;
    rows
}

const DOOR_POSITION: Pair<Px> = Pair {
    x: Wrapping(37),
    y: Wrapping(59),
};
const ORDINARY_RADIUS: Radius = Pair {
    x: Wrapping(3),
    y: Wrapping(8),
};
const RIDLEY_RADIUS: Radius = Pair {
    x: Wrapping(13),
    y: Wrapping(21),
};

fn restored_door(variant: DoorVariant, program: &DoorProgram) -> CeresDoor {
    let initial = CeresDoor::place(variant, DOOR_POSITION, Stage::Calm, program).door;
    let saved = toml::to_string(&initial).unwrap();
    let restored: CeresDoor = toml::from_str(&saved).unwrap();
    assert_eq!(
        Some(restored.cursor).filter(|&cursor| program.can_admit(restored.variant, cursor)),
        Some(restored.cursor)
    );
    restored
}

const fn door_radius(kind: DoorKind) -> Radius {
    match kind {
        DoorKind::Door | DoorKind::ShaftDoor => ORDINARY_RADIUS,
        DoorKind::RidleyDoor | DoorKind::GetawayWall => RIDLEY_RADIUS,
    }
}

#[test]
fn restored_doors_keep_independent_contact_roles_and_supplied_radii() {
    let program = door_fixture::reference();
    let ordinary = restored_door(DoorVariant::DoorLeft, &program);
    let ridley = restored_door(DoorVariant::RidleyDoor, &program);
    let rules = Rules {
        door_radii: EnumMap::from_fn(door_radius),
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
            centre: DOOR_POSITION,
            radius: ORDINARY_RADIUS
        })
    );
    assert_eq!(
        ridley.blocking(&rules, &program),
        Some(Hitbox {
            centre: DOOR_POSITION,
            radius: RIDLEY_RADIUS
        })
    );
}
