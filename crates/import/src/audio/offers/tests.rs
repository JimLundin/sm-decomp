use super::*;
use crate::audio;
use data::assets::audio::{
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
    SoundGroup::{Action, Ambient, Contact},
};
use std::collections::BTreeMap;

#[test]
#[ignore = "player ROM"]
fn cartridge_and_authored_occasions_import_as_one_complete_bank() {
    let rom = crate::rom::required_rom();
    let bank = audio::effect_bank(&rom).unwrap();
    let rows = Vec::from(bank)
        .into_iter()
        .map(|row| ((row.cue, row.occasion), (row.queue.unwrap(), row.allowance)))
        .collect::<BTreeMap<_, _>>();
    let usual: &[(_, _, &[CueId])] = &[
        (
            Action,
            6,
            &[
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
        ),
        (Action, 15, &[SpinEnded, Beam, SamusSilence]),
        (Ambient, 1, &[BlockCrumbles, BlockBreaksOnContact]),
        (Ambient, 3, &[WarningStroke]),
        (
            Ambient,
            6,
            &[
                BeamImpact,
                DiscoveryHatch,
                RidleyRoar,
                RidleyGetaway,
                ShaftExplosion,
            ],
        ),
        (Ambient, 15, &[BackgroundSilence]),
        (
            Contact,
            6,
            &[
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
        ),
    ];
    let mut expected = BTreeMap::new();
    for &(queue, allowance, cues) in usual {
        expected.extend(cues.iter().map(|&cue| ((cue, Usual), (queue, allowance))));
    }
    assert_eq!(expected.len(), 32);
    for cue in [PlainSpin, SpaceJump, ScrewAttack] {
        let _ = expected.insert((cue, PassageSpinRestart), (Action, 9));
        let _ = expected.insert((cue, HurtSpinRestart), (Action, 6));
    }
    expected.extend([
        ((SpinEnded, Touchdown), (Action, 6)),
        ((ContactSilence, Blackout), (Contact, 15)),
        ((BlockCrumbles, BombBlock), (Ambient, 3)),
        ((BlockBreaksOnContact, BombBlock), (Ambient, 3)),
        ((BlockCrumbles, SuperMissileBlock), (Ambient, 6)),
        ((Door, ShutterOpening), (Contact, 1)),
    ]);
    assert_eq!(rows, expected);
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

fn overwrite(image: &mut [u8], bank: u8, offset: u16, replacement: &[u8]) {
    let at = Lorom::new(image)
        .file_offset(Place::new(bank, offset))
        .unwrap();
    image[at..][..replacement.len()].copy_from_slice(replacement);
}

#[test]
#[ignore = "player ROM"]
fn bank_refuses_corrupt_calls_operands_and_script_bindings() {
    let image = crate::rom::test_image();
    let faults: &[(_, _, &[_], _, _)] = &[
        (0x90, 0xa41c, &[0x03], Footstep, Why::Unknown),
        (0x90, 0xb8df, &0xc291_u16.to_le_bytes(), Beam, Why::Unknown),
        (
            0x8b,
            0xbb4e,
            &0x90cb_u16.to_le_bytes(),
            DiscoveryCry,
            Why::Unknown,
        ),
        (0x80, 0x90d2, &[2], ShaftExplosion, Why::Range),
        (
            0x82,
            0x8405,
            &0x90cb_u16.to_le_bytes(),
            BackgroundSilence,
            Why::Layout,
        ),
        (0x84, 0xcc22, &[0x06], BlockCrumbles, Why::Unknown),
        (
            0x90,
            0xf45a,
            &0x9049_u16.to_le_bytes(),
            PlainSpin,
            Why::Layout,
        ),
    ];
    for &(bank, offset, replacement, cue, why) in faults {
        let mut changed = image.clone();
        overwrite(&mut changed, bank, offset, replacement);
        assert_eq!(
            decode(Lorom::new(&changed)),
            Err(Refused::new(&format!("effect offers {cue:?}"), why))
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
    overwrite(&mut image, 0x84, 0xcb73, &[0x06]);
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
