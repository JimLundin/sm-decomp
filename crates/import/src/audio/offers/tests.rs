use super::{
    EffectBankRow, EffectOffer, EnumMap, Lorom, Place, Reader, Refused, Why, block_offer,
    cue_for_native, cue_source, decode, discovery_offers, native_alias,
};
use crate::audio;
use data::assets::audio::{
    CueAllowance::{Fifteen, Nine, One, Six, Three},
    CueId::{
        BackgroundSilence, Beam, BeamImpact, BlockBreaksOnContact, BlockCrumbles, Boosting,
        CeresBabyCry, ContactSilence, DiscoveryCry, DiscoveryHatch, Door, FileChosen, Footstep,
        HardLand, Hurt, IntroClick, ItemSwitchClick, Land, LowEnergyWarning, MenuCursor,
        MenuSelected, PlainSpin, RidleyGetaway, RidleyRoar, SamusSilence, ScrewAttack,
        ScrewAttackEnded, ShaftExplosion, SpaceJump, SpinEnded, TailSwish, WarningStroke,
    },
    EffectOccasion::{
        Blackout, BombBlock, HurtSpinRestart, PassageSpinRestart, ShutterOpening,
        SuperMissileBlock, Touchdown, Usual,
    },
    SoundGroup::{self, Action, Ambient, Contact},
};

#[test]
#[ignore = "player ROM"]
fn cartridge_and_authored_occasions_import_as_one_complete_bank() {
    let rom = crate::rom::required_rom();
    let rows = sorted(Vec::from(audio::effect_bank(&rom).unwrap()));
    let usual = usual_rows();
    assert_eq!(usual.len(), 32);
    let restarts = [PlainSpin, SpaceJump, ScrewAttack]
        .into_iter()
        .flat_map(spin_restarts);
    let expected = sorted(
        usual
            .into_iter()
            .chain(restarts)
            .chain([
                EffectBankRow::new(SpinEnded, Action, Touchdown, Six),
                EffectBankRow::new(ContactSilence, Contact, Blackout, Fifteen),
                EffectBankRow::new(BlockCrumbles, Ambient, BombBlock, Three),
                EffectBankRow::new(BlockBreaksOnContact, Ambient, BombBlock, Three),
                EffectBankRow::new(BlockCrumbles, Ambient, SuperMissileBlock, Six),
                EffectBankRow::new(Door, Contact, ShutterOpening, One),
            ])
            .collect(),
    );
    assert_eq!(rows, expected);
}

fn spin_restarts(cue: super::CueId) -> [EffectBankRow; 2] {
    [
        EffectBankRow::new(cue, Action, PassageSpinRestart, Nine),
        EffectBankRow::new(cue, Action, HurtSpinRestart, Six),
    ]
}

fn sorted(mut rows: Vec<EffectBankRow>) -> Vec<EffectBankRow> {
    rows.sort_unstable_by(order);
    rows
}

fn order(left: &EffectBankRow, right: &EffectBankRow) -> std::cmp::Ordering {
    left.cue
        .cmp(&right.cue)
        .then(left.occasion.cmp(&right.occasion))
}

struct UsualExpectation {
    queue: super::SoundGroup,
    allowance: super::CueAllowance,
    cues: &'static [super::CueId],
}

const USUAL_EXPECTATIONS: [UsualExpectation; 7] = [
    UsualExpectation {
        queue: Action,
        allowance: Six,
        cues: &[
            PlainSpin,
            SpaceJump,
            ScrewAttack,
            ScrewAttackEnded,
            Hurt,
            MenuCursor,
            FileChosen,
            MenuSelected,
            ItemSwitchClick,
        ],
    },
    UsualExpectation {
        queue: Action,
        allowance: Fifteen,
        cues: &[SpinEnded, Beam, SamusSilence],
    },
    UsualExpectation {
        queue: Ambient,
        allowance: One,
        cues: &[BlockCrumbles, BlockBreaksOnContact],
    },
    UsualExpectation {
        queue: Ambient,
        allowance: Three,
        cues: &[WarningStroke],
    },
    UsualExpectation {
        queue: Ambient,
        allowance: Six,
        cues: &[
            BeamImpact,
            DiscoveryHatch,
            RidleyRoar,
            RidleyGetaway,
            ShaftExplosion,
        ],
    },
    UsualExpectation {
        queue: Ambient,
        allowance: Fifteen,
        cues: &[BackgroundSilence],
    },
    UsualExpectation {
        queue: Contact,
        allowance: Six,
        cues: &[
            Footstep,
            Boosting,
            Land,
            HardLand,
            LowEnergyWarning,
            ContactSilence,
            IntroClick,
            DiscoveryCry,
            Door,
            CeresBabyCry,
            TailSwish,
        ],
    },
];

fn group_rows(group: &UsualExpectation) -> Vec<EffectBankRow> {
    group
        .cues
        .iter()
        .map(|&cue| EffectBankRow::new(cue, group.queue, Usual, group.allowance))
        .collect()
}

fn usual_rows() -> Vec<EffectBankRow> {
    USUAL_EXPECTATIONS.iter().flat_map(group_rows).collect()
}

#[test]
fn native_cue_codes_are_scoped_to_their_queue() {
    assert_eq!(cue_for_native(Contact, 0x06), Some(Footstep));
    assert_eq!(cue_for_native(Ambient, 0x06), Some(BlockBreaksOnContact));
    assert_eq!(cue_for_native(Action, 0x06), None);
    assert_eq!(cue_for_native(Action, 0x0b), Some(Beam));
    assert_eq!(cue_for_native(Ambient, 0x0b), Some(DiscoveryHatch));
    assert_eq!(cue_for_native(Action, 0x31), Some(PlainSpin));
    assert_eq!(cue_for_native(Action, 0x32), Some(SpinEnded));
    assert_eq!(cue_for_native(Ambient, 0x25), Some(ShaftExplosion));
    assert_eq!(cue_for_native(Contact, 0x2c), Some(Door));
    for group in SoundGroup::IN_TURN_ORDER {
        assert_eq!(cue_for_native(group, 0), None);
    }
}

fn overwrite(image: &mut [u8], place: Place, replacement: &[u8]) {
    let start = Lorom::new(image).file_offset(place).unwrap();
    let target = image
        .get_mut(start..start.strict_add(replacement.len()))
        .expect("replacement bytes fit at the test address");
    target.copy_from_slice(replacement);
}

struct Corruption {
    place: Place,
    replacement: Patch,
    cue: super::CueId,
    why: Why,
}

#[derive(Clone, Copy)]
enum Patch {
    Byte(u8),
    Word(u16),
}

impl Patch {
    fn bytes(self) -> Vec<u8> {
        match self {
            Self::Byte(byte) => Vec::from([byte]),
            Self::Word(word) => Vec::from(word.to_le_bytes()),
        }
    }
}

const CORRUPTIONS: [Corruption; 7] = [
    Corruption {
        place: Place::new(0x90, 0xa41c),
        replacement: Patch::Byte(0x03),
        cue: Footstep,
        why: Why::Unknown,
    },
    Corruption {
        place: Place::new(0x90, 0xb8df),
        replacement: Patch::Word(0xc291),
        cue: Beam,
        why: Why::Unknown,
    },
    Corruption {
        place: Place::new(0x8b, 0xbb4e),
        replacement: Patch::Word(0x90cb),
        cue: DiscoveryCry,
        why: Why::Unknown,
    },
    Corruption {
        place: Place::new(0x80, 0x90d2),
        replacement: Patch::Byte(2),
        cue: ShaftExplosion,
        why: Why::Range,
    },
    Corruption {
        place: Place::new(0x82, 0x8405),
        replacement: Patch::Word(0x90cb),
        cue: BackgroundSilence,
        why: Why::Layout,
    },
    Corruption {
        place: Place::new(0x84, 0xcc22),
        replacement: Patch::Byte(0x06),
        cue: BlockCrumbles,
        why: Why::Unknown,
    },
    Corruption {
        place: Place::new(0x90, 0xf45a),
        replacement: Patch::Word(0x9049),
        cue: PlainSpin,
        why: Why::Layout,
    },
];

#[test]
#[ignore = "player ROM"]
fn bank_refuses_corrupt_calls_operands_and_script_bindings() {
    let image = crate::rom::test_image();
    for Corruption {
        place,
        replacement,
        cue,
        why,
    } in CORRUPTIONS
    {
        let mut changed = image.clone();
        overwrite(&mut changed, place, &replacement.bytes());
        assert_eq!(
            decode(Lorom::new(&changed)).err(),
            Some(Refused::new(&format!("effect offers {cue:?}"), why))
        );
    }
}

#[test]
#[ignore = "player ROM"]
fn scene_and_block_import_use_the_same_named_occasions() {
    let mut image = crate::rom::test_image();
    let rom = Lorom::new(&image);
    assert_eq!(
        discovery_offers(rom),
        Ok([
            EffectOffer::usual(DiscoveryHatch),
            EffectOffer::usual(DiscoveryCry)
        ])
    );
    let blocks = Reader::new(rom, "block script");
    for (at, opcode, cue, occasion) in [
        (0xc9f9, 0x8c7c, BlockCrumbles, Usual),
        (0xc951, 0x8c7c, BlockBreaksOnContact, Usual),
        (0xcc3c, 0x8c46, BlockCrumbles, BombBlock),
        (0xcc35, 0x8c46, BlockBreaksOnContact, BombBlock),
        (0xcb71, 0x8c10, BlockCrumbles, SuperMissileBlock),
    ] {
        let place = Place::new(0x84, at);
        assert_eq!(blocks.word(place), Ok(opcode));
        assert_eq!(
            block_offer(blocks, place, opcode),
            Ok(Some(EffectOffer::new(cue, occasion)))
        );
    }
    overwrite(&mut image, Place::new(0x84, 0xcb73), &[0x06]);
    let script = Reader::new(Lorom::new(&image), "block script");
    assert_eq!(
        block_offer(script, Place::new(0x84, 0xcb71), 0x8c10),
        Err(script.refused(Why::Unknown))
    );
}

#[test]
fn each_cue_has_one_distinct_native_address() {
    for (cue, entry) in &EnumMap::from_fn(cue_source) {
        let alias = native_alias(cue);
        assert_eq!(alias, entry.alias);
        assert_eq!(cue_for_native(alias.group, alias.byte), Some(cue));
        assert_eq!(cue_for_native(alias.group, 0), None);
    }
}
