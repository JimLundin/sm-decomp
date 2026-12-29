use super::{
    CERES_ELEVATOR_ROOM, DEAD_SCIENTIST_ROOM, MAGNET_STAIRS_ROOM, Refused, ResidentAudio, Upload,
    Why, effect_bank, resident_ceres, selection_fault,
};
use data::assets::audio::{CueAlias, CueId, SoundGroup, Unfit, cue_name};

#[test]
#[ignore = "requires the player's ROM"]
fn corridor_carries_the_arrangement_selected_at_its_entrance() {
    let rom = crate::rom::required_rom();
    let opening = resident_ceres(&rom, CERES_ELEVATOR_ROOM).unwrap();
    let carried = resident_ceres(&rom, MAGNET_STAIRS_ROOM).unwrap();
    let entered = resident_ceres(&rom, DEAD_SCIENTIST_ROOM).unwrap();
    assert!(
        opening.eq(&carried),
        "the corridor music differs from its entrance"
    );
    assert!(
        opening.eq(&entered),
        "the entered room's music differs from its entrance"
    );
    assert_eq!(opening.music_reply.original_byte, 6);
    assert_eq!(opening.content.tracks.len(), 2);
    assert_eq!(opening.content.effects.len(), 8);
    assert_eq!(opening.aliases.len(), 8);
    assert_ne!(opening.aliases.get("Spin"), None);
    assert_ne!(opening.aliases.get("EndSpin"), None);
    assert!(
        opening.content.effect_bank.eq(&effect_bank(&rom).unwrap()),
        "the resident effect bank differs from the cartridge's"
    );
    check_shaft_explosion(&opening);
    assert_eq!(opening.fits(), Ok(()));
    check_mismatched_spin(&opening);
    assert_eq!(opening.instruments.len(), 8);
    assert_eq!(opening.samples.len(), 8);
    let outside = data::assets::world::rooms::MORPH_BALL_ROOM;
    assert_eq!(
        resident_ceres(&rom, outside).err(),
        Some(selection_fault(outside))
    );
}

fn check_mismatched_spin(opening: &ResidentAudio) {
    let spin = opening.aliases.get("Spin").copied().unwrap();
    let mut mismatched = opening.clone();
    let _ = mismatched.aliases.insert(
        "Spin".to_owned(),
        CueAlias {
            group: SoundGroup::Contact,
            ..spin
        },
    );
    assert_eq!(mismatched.fits(), Err(Unfit::CueAliases));
}

fn check_shaft_explosion(opening: &ResidentAudio) {
    assert_eq!(
        opening.content.effect_bank.queue(CueId::ShaftExplosion),
        Ok(SoundGroup::Ambient)
    );
    assert_eq!(
        opening
            .content
            .effects
            .get_key_value(&CueId::ShaftExplosion)
            .map(|(cue, _)| cue),
        None
    );
    assert_eq!(opening.aliases.get(cue_name(CueId::ShaftExplosion)), None);
}

#[test]
fn upload_must_fit_without_truncation_or_conflicting_destinations() {
    let invalid = Refused::new("audio upload", Why::Layout);

    assert_eq!(Upload::parse(&[1, 0, 0, 0]).err().as_ref(), Some(&invalid));
    assert_eq!(
        Upload::parse(&[2, 0, 255, 255, 0, 0, 0, 0, 0, 0])
            .err()
            .as_ref(),
        Some(&invalid)
    );
    assert_eq!(
        Upload::parse(&[1, 0, 0, 0, 1, 1, 0, 0, 0, 2, 0, 0, 0, 0])
            .err()
            .as_ref(),
        Some(&invalid)
    );
    let blocks = Upload::parse(&[2, 0, 6, 0, 1, 2, 0, 0, 0, 0]).unwrap();
    let region = blocks.slice(6..8).unwrap();
    assert_eq!(region.offset(6), Ok(513));
    assert_eq!(
        region.offset(7),
        Err(Refused::new("audio upload pointer", Why::Unknown))
    );
}

pub(super) struct UploadBlock {
    pub(super) destination: u16,
    pub(super) payload: Vec<u8>,
}

fn block_bytes(block: &UploadBlock) -> Vec<u8> {
    [
        u16::try_from(block.payload.len())
            .unwrap()
            .to_le_bytes()
            .as_slice(),
        &block.destination.to_le_bytes(),
        block.payload.as_slice(),
    ]
    .concat()
}

pub(super) fn blocks(entries: &[UploadBlock]) -> Vec<u8> {
    entries.iter().flat_map(block_bytes).chain([0; 4]).collect()
}
