use super::{
    Clip, ClipEnding, ClipFrame, ClipPlaces, Content, FiringDirection, Frame, Imported, Lorom,
    Muzzle, MuzzleAim, Offset, POSE_DEFINITIONS, Pair, PowerBeam, PowerClipId, PowerTrailId,
    Radius, Reader, Refused, RomAddress, TrailAppearance, TrailOffsets, Why, import, map,
    muzzle_aim, validate,
};
use crate::rom::{Rom, blank_image};
use data::assets::samus::SpriteId;
use enum_map::EnumMap;

struct WireHeading {
    slot: usize,
    direction: FiringDirection,
}

const WIRE_HEADINGS: [WireHeading; 10] = [
    WireHeading {
        slot: 0,
        direction: FiringDirection::UpFacingRight,
    },
    WireHeading {
        slot: 1,
        direction: FiringDirection::UpRight,
    },
    WireHeading {
        slot: 2,
        direction: FiringDirection::Right,
    },
    WireHeading {
        slot: 3,
        direction: FiringDirection::DownRight,
    },
    WireHeading {
        slot: 4,
        direction: FiringDirection::DownFacingRight,
    },
    WireHeading {
        slot: 5,
        direction: FiringDirection::DownFacingLeft,
    },
    WireHeading {
        slot: 6,
        direction: FiringDirection::DownLeft,
    },
    WireHeading {
        slot: 7,
        direction: FiringDirection::Left,
    },
    WireHeading {
        slot: 8,
        direction: FiringDirection::UpLeft,
    },
    WireHeading {
        slot: 9,
        direction: FiringDirection::UpFacingLeft,
    },
];

fn source_word(rom: Lorom<'_>, bank: u8, at: u16) -> Result<u16, Refused> {
    Reader::new(rom, "projectile proof").word(RomAddress::new(bank, at))
}

fn advance(at: u16, offset: u16) -> Option<u16> {
    at.checked_add(offset)
}

fn put(image: &mut [u8], bank: u8, address: u16, bytes: &[u8]) {
    let offset = usize::from(bank & 0x7f)
        .checked_mul(32768)
        .unwrap()
        .checked_add(usize::from(address & 0x7fff))
        .unwrap();
    image
        .get_mut(offset..offset.checked_add(bytes.len()).unwrap())
        .expect("the write fits the image")
        .copy_from_slice(bytes);
}

fn put_word(image: &mut [u8], bank: u8, address: u16, value: u16) {
    put(image, bank, address, &value.to_le_bytes());
}

struct MuzzleWord {
    base: u16,
    offset: i16,
}

const MUZZLE_WORDS: [MuzzleWord; 4] = [
    MuzzleWord {
        base: 0xc204,
        offset: -23,
    },
    MuzzleWord {
        base: 0xc218,
        offset: 31,
    },
    MuzzleWord {
        base: 0xc22c,
        offset: -41,
    },
    MuzzleWord {
        base: 0xc240,
        offset: 57,
    },
];

fn fixture() -> Vec<u8> {
    let mut image = blank_image(Rom::SIZE, &[]);
    put_tables(&mut image);
    for WireHeading { slot: index, .. } in WIRE_HEADINGS {
        let position = u16::try_from(index).unwrap();
        put_heading_clip(&mut image, position);
        put_heading_trail(&mut image, position);
        put_muzzle_words(&mut image, position);
    }
    put_impact(&mut image);
    put_pose_lifts(&mut image);
    image
}

fn put_tables(image: &mut [u8]) {
    put_word(image, 0x90, 0xb5bb, 0x9000);
    put_word(image, 0x90, 0xb609, 0x9002);
    put_word(image, 0x90, 0x9000, 0);
    put_word(image, 0x90, 0x9002, 0);
    put_word(image, 0x93, 0x83c1, 0x9000);
    put_word(image, 0x93, 0x9000, 0);
    put_word(image, 0x93, 0x867b, 0x9400);
    put_word(image, 0x9b, 0xa4b3, 0x9100);
}

fn put_heading_clip(image: &mut [u8], position: u16) {
    let clip = advance(0x9200, position.checked_mul(16).unwrap()).unwrap();
    let picture = advance(0x9500, position.checked_mul(8).unwrap()).unwrap();
    let [picture_lo, picture_hi] = picture.to_le_bytes();
    put_word(
        image,
        0x93,
        advance(0x9002, position.checked_mul(2).unwrap()).unwrap(),
        clip,
    );
    put(
        image,
        0x93,
        clip,
        &[
            0,
            0,
            picture_lo,
            picture_hi,
            u8::try_from(position).unwrap(),
            255,
            0,
            0,
        ],
    );
    put_word(image, 0x93, advance(clip, 8).unwrap(), 0x8239);
    put_word(image, 0x93, advance(clip, 10).unwrap(), clip);
    put(image, 0x93, picture, &[1, 0, 0xf9, 0x81, 0xfe, 0x12, 0x6c]);
}

fn put_heading_trail(image: &mut [u8], position: u16) {
    put_word(
        image,
        0x9b,
        advance(0x9100, position.checked_mul(2).unwrap()).unwrap(),
        advance(0x9200, position.checked_mul(4).unwrap()).unwrap(),
    );
    put(
        image,
        0x9b,
        advance(0x9200, position.checked_mul(4).unwrap()).unwrap(),
        &[u8::try_from(position).unwrap(), 0x80, 0x7f, 0xff],
    );
}

fn put_muzzle_words(image: &mut [u8], position: u16) {
    for MuzzleWord { base, offset } in MUZZLE_WORDS {
        put(
            image,
            0x90,
            advance(base, position.checked_mul(2).unwrap()).unwrap(),
            &offset
                .wrapping_add(i16::try_from(position).unwrap())
                .to_le_bytes(),
        );
    }
}

fn put_impact(image: &mut [u8]) {
    put(image, 0x93, 0x9400, &[0xff, 0x7f, 0, 0x95, 255, 0, 0, 0]);
    put(image, 0x93, 0x9408, &[3, 0, 8, 0x95, 2, 7, 0, 0]);
    put_word(image, 0x93, 0x9410, 0x822f);
}

fn put_pose_lifts(image: &mut [u8]) {
    for entry in &map::MAP {
        let data::pose::PoseId(pose) = entry.id;
        put(
            image,
            0x91,
            advance(
                POSE_DEFINITIONS.offset,
                pose.checked_mul(8).unwrap().checked_add(3).unwrap(),
            )
            .unwrap(),
            &[0x10, 0xf0],
        );
    }
}

#[test]
fn invented_content_keeps_heading_offsets_holds_pictures_and_unsigned_lift() {
    let image = fixture();
    let imported = import(Lorom::new(&image)).unwrap();
    let power = &imported.content.power;
    assert_eq!(power.damage.get(), 0, "invented field equality");
    assert_eq!(
        power.impact.frames.first().map(|frame| frame.hold.get()),
        Some(32767),
        "invented field equality"
    );
    assert_eq!(power.impact.frames.len(), 2, "invented field equality");
    assert_eq!(
        power.impact.end,
        ClipEnding::Remove,
        "invented field equality"
    );
    for wire in WIRE_HEADINGS {
        check_invented_heading(&imported, wire);
    }
}

fn check_invented_heading(
    imported: &Imported,
    WireHeading {
        slot: index,
        direction: heading,
    }: WireHeading,
) {
    let power = &imported.content.power;
    assert_eq!(
        imported.places.clips.get(index).map(|clip| clip.id),
        Some(PowerClipId::Flight(heading))
    );
    let clip = &power.flight[heading];
    let frame = clip.frames.first().copied().unwrap();
    assert_eq!(frame.hold.get(), 0, "invented field equality");
    assert_eq!(
        frame.radius,
        Pair {
            x: Radius(u8::try_from(index).unwrap()),
            y: Radius(255)
        },
        "heading radius"
    );
    assert_eq!(
        clip.end,
        ClipEnding::RepeatFrom(ClipFrame::new(0, 1).unwrap()),
        "invented field equality"
    );
    check_invented_trail(power, frame, index);
    let picture = power.sheet.sprite(frame.picture).unwrap();
    let entry = picture.entries.first().unwrap();
    assert_eq!(entry.x, -7, "invented field equality");
    assert_eq!(entry.y, 254, "invented field equality");
    check_invented_muzzles(&imported.content.muzzles, index, heading);
}

fn check_invented_trail(power: &PowerBeam, frame: Frame, index: usize) {
    assert_eq!(
        power.trails.get(usize::from(frame.trail_appearance.0)),
        Some(&TrailAppearance::PowerBeam(TrailOffsets {
            left: Offset {
                x: i16::try_from(index).unwrap().checked_sub(4).unwrap(),
                y: -132
            },
            right: Offset { x: 123, y: -5 },
        })),
        "invented field equality"
    );
}

fn check_invented_muzzles(muzzles: &[Muzzle], index: usize, heading: FiringDirection) {
    for muzzle in muzzles {
        assert_eq!(
            muzzle.aim,
            MuzzleAim::PreviousAim,
            "invented field equality"
        );
        assert_eq!(muzzle.lift, 240, "invented field equality");
        assert_eq!(
            muzzle.stationary[heading].x,
            i16::try_from(index).unwrap().checked_sub(23).unwrap(),
            "invented field equality"
        );
        assert_eq!(
            muzzle.moving[heading].y,
            i16::try_from(index).unwrap().checked_add(57).unwrap(),
            "invented field equality"
        );
    }
}

struct MalformedWord {
    bank: u8,
    address: u16,
    replacement: u16,
    record: &'static str,
    why: Why,
}

const MALFORMED_WORDS: &[MalformedWord] = &[
    MalformedWord {
        bank: 0x90,
        address: 0x9000,
        replacement: 1,
        record: "power beam trail",
        why: Why::Layout,
    },
    MalformedWord {
        bank: 0x90,
        address: 0x9002,
        replacement: 1,
        record: "power beam trail",
        why: Why::Layout,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x9000,
        replacement: 0x8000,
        record: "power beam damage",
        why: Why::Range,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x9200,
        replacement: 0x8001,
        record: "power beam flight UpFacingRight",
        why: Why::Unknown,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x9200,
        replacement: 0x822f,
        record: "power beam flight UpFacingRight",
        why: Why::Layout,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x920a,
        replacement: 0x9201,
        record: "power beam flight UpFacingRight",
        why: Why::Unknown,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x9206,
        replacement: 1,
        record: "power beam flight UpFacingRight",
        why: Why::Unknown,
    },
    MalformedWord {
        bank: 0x93,
        address: 0x9210,
        replacement: 0x8239,
        record: "power beam flight UpRight",
        why: Why::Unknown,
    },
];

#[test]
fn malformed_content_is_refused_by_kind() {
    for fault in MALFORMED_WORDS {
        let mut image = fixture();
        put_word(&mut image, fault.bank, fault.address, fault.replacement);
        assert_eq!(
            import(Lorom::new(&image)).err(),
            Some(Refused::new(fault.record, fault.why)),
            "malformed word at {:02x}:{:04x}",
            fault.bank,
            fault.address
        );
    }
}

#[test]
fn malformed_impact_loop_is_refused_by_layout() {
    let mut image = fixture();
    put_word(&mut image, 0x93, 0x9410, 0x8239);
    put_word(&mut image, 0x93, 0x9412, 0x9400);
    assert_eq!(
        import(Lorom::new(&image)).err(),
        Some(Refused::new("power beam impact", Why::Layout))
    );
}

#[test]
fn truncated_flight_clip_is_refused_as_outside_rom() {
    let mut image = fixture();
    image.truncate(
        0x13_usize
            .checked_mul(32768)
            .unwrap()
            .checked_add(0x9205 & 0x7fff)
            .unwrap(),
    );
    assert_eq!(
        import(Lorom::new(&image)).err().map(|error| error.why),
        Some(Why::Outside)
    );
}

#[test]
fn every_heading_and_aim_descriptor_is_named() {
    for WireHeading {
        slot: code,
        direction: heading,
    } in WIRE_HEADINGS
    {
        assert_eq!(
            muzzle_aim(u8::try_from(code).unwrap()),
            Ok(MuzzleAim::Aimed(heading)),
            "invented field equality"
        );
    }
    assert_eq!(
        muzzle_aim(0x10),
        Ok(MuzzleAim::PreviousAim),
        "invented field equality"
    );
    assert_eq!(
        muzzle_aim(0xff),
        Ok(MuzzleAim::Forbidden),
        "invented field equality"
    );
    assert_eq!(
        muzzle_aim(0x0a),
        Err(Refused::new("power beam muzzle aim", Why::Unknown)),
        "invented field equality"
    );
}

fn right_frame(content: &Content) -> Frame {
    let [frame]: [Frame; 1] = content.power.flight[FiringDirection::Right]
        .frames
        .as_slice()
        .try_into()
        .unwrap();
    frame
}

fn with_right_clip(content: &Content, end: ClipEnding, frame: Frame) -> Content {
    let flight = EnumMap::from_fn(|direction| {
        if direction == FiringDirection::Right {
            Clip {
                frames: Vec::from([frame]),
                end,
            }
        } else {
            content.power.flight[direction].clone()
        }
    });
    Content {
        power: PowerBeam {
            flight,
            ..content.power.clone()
        },
        ..content.clone()
    }
}

#[test]
fn owned_content_validation_checks_references_and_complete_pose_coverage() {
    let content = import(Lorom::new(&fixture())).unwrap().content;
    let mut checked = check_flight_refusals(&content);
    check_muzzle_refusals(&mut checked);
}

fn check_flight_refusals(content: &Content) -> Content {
    let frame = right_frame(content);
    let first_end = ClipEnding::RepeatFrom(ClipFrame::new(0, 1).unwrap());
    assert_eq!(
        validate(&with_right_clip(
            content,
            ClipEnding::RepeatFrom(ClipFrame::new(1, 1).unwrap()),
            frame
        )),
        Err(Refused::new("power beam flight Right", Why::Unknown)),
        "invented field equality"
    );
    let unknown_picture = Frame {
        picture: SpriteId(u16::MAX),
        ..frame
    };
    assert_eq!(
        validate(&with_right_clip(content, first_end, unknown_picture)),
        Err(Refused::new("power beam flight Right", Why::Unknown)),
        "invented field equality"
    );
    let unknown_trail = Frame {
        picture: SpriteId(0),
        trail_appearance: PowerTrailId(u16::MAX),
        ..frame
    };
    assert_eq!(
        validate(&with_right_clip(content, first_end, unknown_trail)),
        Err(Refused::new("power beam flight Right", Why::Unknown)),
        "invented field equality"
    );
    with_right_clip(
        content,
        first_end,
        Frame {
            trail_appearance: PowerTrailId(0),
            ..unknown_trail
        },
    )
}

fn check_muzzle_refusals(content: &mut Content) {
    let first_muzzle = content.muzzles.first().unwrap();
    content.muzzles.push(first_muzzle.clone());
    assert_eq!(
        validate(content),
        Err(Refused::new("power beam muzzle", Why::Layout)),
        "invented field equality"
    );
    let _ = content.muzzles.pop();
    let _ = content.muzzles.pop();
    assert_eq!(
        validate(content),
        Err(Refused::new("power beam muzzle", Why::Unknown)),
        "invented field equality"
    );
}

fn has_twin(entry: &map::Entry) -> bool {
    map::MAP
        .iter()
        .any(|other| other.id != entry.id && other.key == entry.key)
}

#[test]
fn impact_has_no_trail_selector_and_one_pose_cannot_have_two_muzzle_heights() {
    let mut image = fixture();
    put_word(&mut image, 0x93, 0x9406, u16::MAX);
    assert_eq!(import(Lorom::new(&image)).err(), None);
    let duplicate = map::MAP.iter().find(|entry| has_twin(entry)).unwrap();
    let data::pose::PoseId(duplicate_pose) = duplicate.id;
    put(
        &mut image,
        0x91,
        advance(
            POSE_DEFINITIONS.offset,
            duplicate_pose
                .checked_mul(8)
                .unwrap()
                .checked_add(4)
                .unwrap(),
        )
        .unwrap(),
        &[1],
    );
    assert_eq!(
        import(Lorom::new(&image)).err(),
        Some(Refused::new("power beam muzzle", Why::Layout))
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn vanilla_import_reconstructs_every_imported_field_without_printing_content() {
    let cartridge = crate::rom::required_rom();
    let rom = cartridge.lorom();
    let imported = import(rom).unwrap();
    let power = &imported.content.power;
    let descriptor = source_word(rom, 0x93, 0x83c1).unwrap();
    assert_eq!(imported.places.clips.len(), 11, "complete clip coverage");
    assert!(
        power.damage.get() == source_word(rom, 0x93, descriptor).unwrap(),
        "damage"
    );
    check_clips(rom, &imported, descriptor);
    check_muzzles(rom, &imported.content);
    check_pictures(rom, &imported);
}

fn wire_offset(heading: FiringDirection) -> u16 {
    let index = WIRE_HEADINGS
        .iter()
        .find(|wire| wire.direction == heading)
        .unwrap()
        .slot;
    u16::try_from(index.checked_mul(2).unwrap()).unwrap()
}

struct FrameBytes {
    hold: u16,
    picture: u16,
    radius: Pair<Radius>,
}

impl FrameBytes {
    fn bytes(self) -> [u8; 8] {
        let [hold_lo, hold_hi] = self.hold.to_le_bytes();
        let [picture_lo, picture_hi] = self.picture.to_le_bytes();
        let Pair {
            x: Radius(x),
            y: Radius(y),
        } = self.radius;
        [hold_lo, hold_hi, picture_lo, picture_hi, x, y, 0, 0]
    }
}

fn check_clips(rom: Lorom<'_>, imported: &Imported, descriptor: u16) {
    let power = &imported.content.power;
    for places in &imported.places.clips {
        let clip = power.clip(places.id);
        let expected_start = match places.id {
            PowerClipId::Impact => source_word(rom, 0x93, 0x867b).unwrap(),
            PowerClipId::Flight(heading) => source_word(
                rom,
                0x93,
                advance(descriptor, wire_offset(heading).checked_add(2).unwrap()).unwrap(),
            )
            .unwrap(),
        };
        assert!(
            places.frames.first().copied() == Some(expected_start),
            "heading clip identity"
        );
        assert_eq!(clip.frames.len(), places.frames.len(), "frame coverage");
        for (index, &frame) in clip.frames.iter().enumerate() {
            let pointer = places.frames.get(index).copied().expect("frame coverage");
            let source = rom.read(RomAddress::new(0x93, pointer), 8).unwrap();
            check_frame_bytes(imported, places.id, frame, source);
            let PowerTrailId(appearance) = frame.trail_appearance;
            let trail = power.trails.get(usize::from(appearance));
            check_trail(rom, trail.copied().unwrap(), places.id);
        }
        check_clip_end(rom, clip.end, places);
    }
}

fn check_frame_bytes(imported: &Imported, id: PowerClipId, frame: Frame, source: &[u8]) {
    let SpriteId(sprite) = frame.picture;
    let picture = imported
        .places
        .pictures
        .get(usize::from(sprite))
        .copied()
        .unwrap();
    let rebuilt = FrameBytes {
        hold: frame.hold.get(),
        picture,
        radius: frame.radius,
    }
    .bytes();
    let observed = match id {
        PowerClipId::Impact => 6,
        PowerClipId::Flight(_) => 8,
    };
    assert!(
        source.get(..observed) == rebuilt.get(..observed),
        "clip frame reconstruction"
    );
}

fn check_trail(rom: Lorom<'_>, trail: TrailAppearance, id: PowerClipId) {
    match id {
        PowerClipId::Impact => assert_eq!(trail, TrailAppearance::Inactive, "impact appearance"),
        PowerClipId::Flight(heading) => {
            let table = source_word(rom, 0x9b, 0xa4b3).unwrap();

            let pointer =
                source_word(rom, 0x9b, advance(table, wire_offset(heading)).unwrap()).unwrap();
            let bytes = rom.read(RomAddress::new(0x9b, pointer), 4).unwrap();
            let &[left_x, left_y, right_x, right_y]: &[u8; 4] = bytes.try_into().unwrap();
            let expected = TrailAppearance::PowerBeam(TrailOffsets {
                left: Offset {
                    x: i16::from(i8::from_le_bytes([left_x]))
                        .checked_sub(4)
                        .unwrap(),
                    y: i16::from(i8::from_le_bytes([left_y]))
                        .checked_sub(4)
                        .unwrap(),
                },
                right: Offset {
                    x: i16::from(i8::from_le_bytes([right_x]))
                        .checked_sub(4)
                        .unwrap(),
                    y: i16::from(i8::from_le_bytes([right_y]))
                        .checked_sub(4)
                        .unwrap(),
                },
            });
            assert!(trail == expected, "trail origins");
        }
    }
}

fn check_clip_end(rom: Lorom<'_>, ending: ClipEnding, places: &ClipPlaces) {
    match ending {
        ClipEnding::Remove => assert!(
            source_word(rom, 0x93, places.end).unwrap() == 0x822f,
            "remove ending"
        ),
        ClipEnding::RepeatFrom(from) => {
            assert!(
                source_word(rom, 0x93, places.end).unwrap() == 0x8239,
                "repeat ending"
            );
            assert!(
                source_word(rom, 0x93, advance(places.end, 2).unwrap()).ok()
                    == places.frames.get(from.index()).copied(),
                "repeat target"
            );
        }
    }
}

fn check_muzzles(rom: Lorom<'_>, content: &Content) {
    for entry in &map::MAP {
        let muzzle = content.muzzle(entry.key).unwrap();
        let data::pose::PoseId(pose) = entry.id;
        let source = rom
            .read(POSE_DEFINITIONS.advance(usize::from(pose) * 8).unwrap(), 8)
            .unwrap();
        let &[_, _, _, aim, lift, _, _, _]: &[u8; 8] = source.try_into().unwrap();
        assert!(muzzle.aim == muzzle_aim(aim).unwrap(), "pose aim");
        assert!(muzzle.lift == lift, "unsigned pose lift");
        for wire in &WIRE_HEADINGS {
            check_heading_muzzle(rom, muzzle, wire);
        }
    }
}

fn check_heading_muzzle(rom: Lorom<'_>, muzzle: &Muzzle, wire: &WireHeading) {
    let offset = u16::try_from(wire.slot.checked_mul(2).unwrap()).unwrap();
    for sample in [
        MuzzleSample {
            actual: muzzle.stationary[wire.direction],
            x: 0xc204,
            y: 0xc218,
        },
        MuzzleSample {
            actual: muzzle.moving[wire.direction],
            x: 0xc22c,
            y: 0xc240,
        },
    ] {
        check_muzzle_sample(rom, &sample, offset);
    }
}

struct MuzzleSample {
    actual: Offset,
    x: u16,
    y: u16,
}

fn check_muzzle_sample(rom: Lorom<'_>, sample: &MuzzleSample, offset: u16) {
    assert!(
        sample.actual.x.to_le_bytes()
            == source_word(rom, 0x90, advance(sample.x, offset).unwrap())
                .unwrap()
                .to_le_bytes(),
        "muzzle x"
    );
    assert!(
        sample.actual.y.to_le_bytes()
            == source_word(rom, 0x90, advance(sample.y, offset).unwrap())
                .unwrap()
                .to_le_bytes(),
        "muzzle y"
    );
}

fn check_pictures(rom: Lorom<'_>, imported: &Imported) {
    let sprites = &imported.content.power.sheet.sprites;
    assert_eq!(
        imported.places.pictures.len(),
        sprites.len(),
        "picture count"
    );
    for (index, &pointer) in imported.places.pictures.iter().enumerate() {
        let picture = sprites.get(index).expect("picture count");
        let count = usize::from(source_word(rom, 0x93, pointer).unwrap());
        assert_eq!(count, picture.entries.len(), "picture coverage");
        let source = rom
            .read(
                RomAddress::new(0x93, advance(pointer, 2).unwrap()),
                count.checked_mul(5).unwrap(),
            )
            .unwrap();
        let (rows, _) = source.as_chunks::<5>();
        for (entry, sprite) in picture.entries.iter().enumerate() {
            let &[x_lo, x_hi, y, attributes_lo, attributes_hi] =
                rows.get(entry).expect("picture coverage");
            let x = u16::from_le_bytes(sprite.x.to_le_bytes()) & 0x1ff;
            assert!(x == (u16::from_le_bytes([x_lo, x_hi]) & 0x1ff), "picture x");
            assert_eq!(
                (sprite.size == data::spritemap::SpriteSize::Large),
                (x_hi & 0x80 != 0),
                "picture size"
            );
            assert!(sprite.y == y, "picture y");
            assert!(
                sprite.attributes.word() == u16::from_le_bytes([attributes_lo, attributes_hi]),
                "picture attributes"
            );
        }
    }
}
