use super::content;

use actors::bosses::ridley::picture_program::PictureProgramKind;
use actors::door::DoorVariant;
use actors::vent::puff::VentFacing;
use types::program::{At, Cursor, Frames, Step, StepIndex};

fn check_damaged_content(mut damaged: data::assets::Content) {
    damaged.rooms.actors.species.swap(0, 1);
    assert_eq!(
        damaged.validate(),
        Err(data::assets::InvalidContent::Species(
            data::assets::actors::MORPH_BALL_EYE
        )),
    );
    damaged.rooms.actors.species.swap(0, 1);
    let &strip = damaged.standing_samus.uploads.keys().next().unwrap();
    let _ = damaged.standing_samus.uploads.remove(&strip);
    let damaged_bytes = canonical::try_to_bytes(&damaged).unwrap();
    assert_eq!(
        canonical::from_bytes::<data::assets::Content>(&damaged_bytes)
            .unwrap()
            .validate(),
        Err(data::assets::InvalidContent::StandingStrip(strip)),
    );
}

#[test]
#[ignore = "player ROM"]
fn pinned_rom_content_round_trips_through_the_runtime_codec() {
    use data::assets::Content;

    let image = crate::rom::required_rom();
    let imported = content(&image).unwrap().content;
    imported.validate().unwrap();
    let encoded = canonical::try_to_bytes(&imported).unwrap();
    let decoded = canonical::from_bytes::<Content>(&encoded).unwrap();
    decoded.validate().unwrap();
    assert!(
        decoded.eq(&imported),
        "decoded runtime content differs from direct import"
    );
    assert!(
        canonical::try_to_bytes(&decoded).unwrap().eq(&encoded),
        "the runtime content has a different canonical encoding after reading"
    );
    let (_, cut_short) = encoded.as_slice().split_last().expect("encoded content");
    assert_eq!(
        canonical::from_raw_bytes::<Content>(cut_short).err(),
        Some(canonical::DecodeError::UnexpectedEnd),
    );

    check_damaged_content(decoded);
}

#[test]
#[ignore = "player ROM"]
fn pinned_rom_samus_art_round_trips_through_the_runtime_codec() {
    use crate::samus;
    use data::assets::samus::body::{Body, Standing};

    let image = crate::rom::required_rom();
    let lorom = image.lorom();
    let tables = samus::read_tables(lorom).unwrap();
    let paces = samus::rom_tables::animation::paces(lorom).unwrap();
    let samus::ImportedArt { body, standing, .. } =
        samus::art_from_tables(&tables, &paces).unwrap();
    let encoded_body = canonical::try_to_bytes(&body).unwrap();
    let encoded_standing = canonical::try_to_bytes(&standing).unwrap();
    let decoded_body: Body = canonical::from_bytes(&encoded_body).unwrap();
    let decoded_standing: Standing = canonical::from_bytes(&encoded_standing).unwrap();
    assert!(
        decoded_body.eq(&body) && decoded_standing.eq(&standing),
        "decoded Samus art differs from direct import"
    );
}

fn check_shaft_programs(assets: &data::assets::Content) {
    let looks = &assets.looks;
    assert_eq!(
        looks
            .shaft_vents
            .programs
            .for_facing(VentFacing::Left)
            .rows()
            .steps()
            .len(),
        9
    );
    assert_eq!(looks.pad_program.rows().steps().len(), 3);
    let first = Cursor {
        at: At::On(StepIndex(0)),
        hold: Frames::ONE,
        counter: None,
    };
    let shows = looks
        .overlay_program
        .rows()
        .showing(first)
        .expect("missing overlay show");
    assert_ne!(
        assets
            .ceres
            .graphics
            .shaft
            .overlays
            .iter()
            .position(|overlay| &overlay.figure == shows && !overlay.drawing.pieces().is_empty()),
        None
    );
}

#[test]
#[ignore = "player ROM"]
fn imports_the_six_actor_program_families_with_their_content() {
    let image = crate::rom::required_rom();
    let assets = content(&image).unwrap().content;
    let looks = &assets.looks;
    assert_ne!(
        looks.door_program.entry(DoorVariant::DoorRight),
        looks.door_program.entry(DoorVariant::RidleyDoor)
    );
    for kind in [PictureProgramKind::Roar, PictureProgramKind::Takeoff] {
        assert_eq!(
            looks
                .ridley
                .pictures
                .program(kind)
                .rows()
                .steps()
                .iter()
                .filter(|row| matches!(row, Step::Show { .. }))
                .count(),
            5
        );
    }
    assert_eq!(
        looks
            .ridley
            .baby_program
            .rows()
            .steps()
            .iter()
            .filter(|row| matches!(row, Step::Show { .. }))
            .count(),
        20
    );
    check_shaft_programs(&assets);
}
