use super::{
    ClipSource, CueAlias, CueId, Library, Refused, Resources, ShelvedClip, SoundGroup, Upload,
    UsedRanges, Why, clip, cue_fault, cue_library, decode, effect_fault, library, native_alias,
};
use crate::audio::{
    MUSIC_UPLOADS,
    tests::{UploadBlock, blocks},
};
use crate::reader::Reader;
use crate::rom::{TestPatch, patched_image};
use std::ops::Range;

const fn definition(group: SoundGroup, byte: u8, parts: usize) -> ClipSource {
    ClipSource {
        alias: CueAlias { group, byte },
        parts,
    }
}

fn instrument_source() -> Vec<u8> {
    blocks(&[
        UploadBlock {
            destination: 0x6c00,
            payload: Vec::from([0, 0x80, 0, 0, 1, 0]),
        },
        UploadBlock {
            destination: 0x6d00,
            payload: Vec::from([0, 0x6e, 0, 0]),
        },
        UploadBlock {
            destination: 0x6e00,
            payload: Vec::from([1, 0, 0, 0, 0, 0, 0, 0, 0]),
        },
    ])
}

#[test]
fn physical_parts_and_cue_aliases_belong_to_their_own_list() {
    let image = instrument_source();
    let common = Upload::parse(&image).unwrap();
    let area = Upload::parse(&[0; 4]).unwrap();
    let mut resources = Resources::new(&common, &area);
    let mut used = UsedRanges::default();
    let source = [
        0x04, 1, 0x04, 1, 0x08, 1, 0x0e, 1, 0, 30, 30, 0x93, 5, 0xff, 0, 30, 30, 0x99, 6, 0xff,
    ];
    let source_image = blocks(&[UploadBlock {
        destination: 0x100,
        payload: source.to_vec(),
    }]);
    let upload = Upload::parse(&source_image).unwrap();
    let directory_end = 0x104;
    check_physical_durations(&upload, directory_end, &mut resources, &mut used);
    check_cue_refusals(&upload, directory_end, &mut resources, &mut used);
    check_unsupported_effect(&source, directory_end, &mut resources);
}

fn shelved_block(upload: &Upload<'_>, directory_end: usize, definition: ClipSource) -> ShelvedClip {
    let region = upload.block(0x100).unwrap();
    ShelvedClip {
        library: Library {
            range: region.start..region.end(),
            directory_end,
        },
        definition,
    }
}

fn check_physical_durations(
    upload: &Upload<'_>,
    directory_end: usize,
    resources: &mut Resources<'_>,
    used: &mut UsedRanges,
) {
    let first = definition(SoundGroup::Contact, 1, 2);
    let content = clip(
        upload,
        shelved_block(upload, directory_end, first),
        resources,
        used,
    )
    .unwrap();
    assert_eq!(content.parts.len(), 2);
    let first_part = content.parts.first().expect("first physical effect part");
    let second_part = content.parts.last().expect("second physical effect part");
    let first_span = first_part
        .spans
        .first()
        .expect("first part begins with a span");
    let second_span = second_part
        .spans
        .first()
        .expect("second part begins with a span");
    assert_eq!(
        [first_span.duration.0.get(), second_span.duration.0.get()],
        [5, 6],
        "physical effect durations in list order",
    );
}

fn check_cue_refusals(
    upload: &Upload<'_>,
    directory_end: usize,
    resources: &mut Resources<'_>,
    used: &mut UsedRanges,
) {
    let duplicate = definition(SoundGroup::Contact, 2, 2);
    assert_eq!(
        clip(
            upload,
            shelved_block(upload, directory_end, duplicate),
            resources,
            used
        ),
        Err(cue_fault())
    );

    let wrong_arity = definition(SoundGroup::Contact, 1, 1);
    assert_eq!(
        clip(
            upload,
            shelved_block(upload, directory_end, wrong_arity),
            resources,
            &mut UsedRanges::default()
        ),
        Err(cue_fault())
    );
}

fn check_unsupported_effect(source: &[u8], directory_end: usize, resources: &mut Resources<'_>) {
    let first = definition(SoundGroup::Contact, 1, 2);
    let unsupported = patched_image(source, &[TestPatch::bytes(8, &[0xfc])]);
    let unsupported_image = blocks(&[UploadBlock {
        destination: 0x100,
        payload: unsupported,
    }]);
    let parsed = Upload::parse(&unsupported_image).unwrap();
    assert_eq!(
        clip(
            &parsed,
            shelved_block(&parsed, directory_end, first),
            resources,
            &mut UsedRanges::default()
        ),
        Err(effect_fault())
    );
}

#[test]
fn selected_library_cannot_be_read_from_the_common_upload_if_the_area_replaces_it() {
    let contact_directory = library(SoundGroup::Contact).range.start;
    let offset = contact_directory + 2 * 5;
    let area_image = blocks(&[UploadBlock {
        destination: u16::try_from(offset).unwrap(),
        payload: Vec::from([0]),
    }]);
    let area = Upload::parse(&area_image).unwrap();
    let common = Upload::parse(&[0; 4]).unwrap();
    let mut resources = Resources::new(&common, &area);
    assert_eq!(
        decode(&common, &area, &mut resources),
        Err(cue_fault().in_record("sound cue Footstep"))
    );
}

#[test]
fn cue_directory_slots_cannot_supply_part_lists() {
    let source = [2, 1, 4, 1, 0, 30, 30, 0x93, 5, 0xff, 0, 0];
    let library = blocks(&[UploadBlock {
        destination: 0x100,
        payload: source.to_vec(),
    }]);
    let upload = Upload::parse(&library).unwrap();
    let image = instrument_source();
    let common = Upload::parse(&image).unwrap();
    let area = Upload::parse(&[0; 4]).unwrap();
    let mut resources = Resources::new(&common, &area);
    let cue = definition(SoundGroup::Action, 1, 1);
    assert_eq!(
        clip(
            &upload,
            shelved_block(&upload, 0x10c, cue),
            &mut resources,
            &mut UsedRanges::default()
        ),
        Err(Refused::new("audio upload pointer", Why::Unknown))
    );
}

#[test]
#[ignore = "player ROM"]
fn the_shaft_clip_resolves_in_the_boss_resident_library() {
    let rom = crate::rom::required_rom();
    let read = Reader::new(rom.lorom(), "shaft audio upload");
    let common = Upload::read(read, MUSIC_UPLOADS).unwrap();
    let boss_upload = read.advance(MUSIC_UPLOADS, 0x24).unwrap();
    let area = Upload::read(read, boss_upload).unwrap();
    let mut resources = Resources::new(&common, &area);
    let definition = ClipSource {
        alias: native_alias(CueId::ShaftExplosion),
        parts: 1,
    };
    let mut used = UsedRanges::default();
    let library = cue_library(&area, definition.alias.group).unwrap();
    let shelved = ShelvedClip {
        library,
        definition,
    };
    let clip = clip(&common, shelved, &mut resources, &mut used).unwrap();
    assert_eq!(
        used,
        UsedRanges(Vec::from([Range {
            start: 0x3e20,
            end: 0x3e41
        }]))
    );
    assert_eq!(clip.parts.len(), 1);
    let part = clip.parts.first().expect("shaft effect part");
    assert_eq!(part.loop_start, None);
    assert_eq!(part.spans.len(), 6);
    assert_eq!(resources.instruments.len(), 2);
    assert_eq!(resources.samples.len(), 2);
}
