use super::{CueSource, Load, Source};
use data::assets::audio::{
    CueAlias,
    CueId::{
        self, BackgroundSilence, Beam, BeamImpact, BlockBreaksOnContact, BlockCrumbles, Boosting,
        CeresBabyCry, ContactSilence, DiscoveryCry, DiscoveryHatch, Door, FileChosen, Footstep,
        HardLand, Hurt, IntroClick, ItemSwitchClick, Land, LowEnergyWarning, MenuCursor,
        MenuSelected, PlainSpin, RidleyGetaway, RidleyRoar, SamusSilence, ScrewAttack,
        ScrewAttackEnded, ShaftExplosion, SpaceJump, SpinEnded, TailSwish, WarningStroke,
    },
    EffectOccasion::{self, Blackout, BombBlock, SuperMissileBlock, Touchdown, Usual},
    SoundGroup::{self, Action, Ambient, Contact},
};

// A cue has one native identity. Its call sites and script dispatches supply the limits
// for each admitted occasion.
pub(super) const CUES: &[CueSource] = &[
    cue(Footstep, Contact, 0x06, &[usual(&[0x90_a41e])]),
    cue(
        PlainSpin,
        Action,
        0x31,
        &[
            usual(&[0x90_8455, 0x91_f6ce, 0x91_f72f]),
            Source::SpinRestart(0x90_f459),
        ],
    ),
    cue(
        SpinEnded,
        Action,
        0x32,
        &[
            usual(&[0x90_f5cb, 0x90_f484]),
            calls(Touchdown, &[0x91_f06b], Load::Immediate),
        ],
    ),
    cue(Land, Contact, 0x05, &[usual(&[0x91_f08f, 0x91_f2eb])]),
    cue(
        Beam,
        Action,
        0x0b,
        &[calls(Usual, &[0x90_b8e1], Load::IndexedPowerBeam)],
    ),
    cue(
        SamusSilence,
        Action,
        0x02,
        &[usual(&[0x90_f49c, 0x82_83fd])],
    ),
    cue(
        BackgroundSilence,
        Ambient,
        0x71,
        &[usual(&[0x82_e272, 0x82_8404])],
    ),
    cue(Door, Contact, 0x2c, &[usual(&[0xa6_f6c0]), Source::Shutter]),
    cue(ShaftExplosion, Ambient, 0x25, &[usual(&[0xa6_f83b])]),
    cue(
        SpaceJump,
        Action,
        0x3e,
        &[
            usual(&[0x90_8466, 0x91_f6d7, 0x91_f738]),
            Source::SpinRestart(0x90_f462),
        ],
    ),
    cue(
        ScrewAttack,
        Action,
        0x33,
        &[
            usual(&[0x90_847a, 0x91_f752]),
            Source::SpinRestart(0x90_f46b),
        ],
    ),
    cue(ScrewAttackEnded, Action, 0x34, &[usual(&[0x91_f074])]),
    cue(
        ContactSilence,
        Contact,
        0x01,
        &[
            usual(&[0x90_ea92, 0x81_8d24]),
            calls(Blackout, &[0x82_840b], Load::Immediate),
        ],
    ),
    cue(Boosting, Contact, 0x03, &[usual(&[0x90_85a6])]),
    cue(Hurt, Action, 0x35, &[usual(&[0x91_d8d0])]),
    cue(HardLand, Contact, 0x04, &[usual(&[0x91_f09d])]),
    cue(LowEnergyWarning, Contact, 0x02, &[usual(&[0x90_eaa0])]),
    cue(BeamImpact, Ambient, 0x0c, &[usual(&[0x93_80f2])]),
    cue(
        MenuCursor,
        Action,
        0x37,
        &[usual(&[
            0x81_917f, 0x81_a1fa, 0x81_a207, 0x81_a2b5, 0x81_a2d4, 0x81_a2ee, 0x82_f02e, 0x82_f049,
            0x82_ed4f, 0x82_ed6a,
        ])],
    ),
    cue(FileChosen, Action, 0x2a, &[usual(&[0x81_a21c])]),
    cue(
        MenuSelected,
        Action,
        0x38,
        &[usual(&[0x82_ed91, 0x82_f066, 0x82_f07b])],
    ),
    cue(ItemSwitchClick, Action, 0x39, &[usual(&[0x80_9c92])]),
    cue(IntroClick, Contact, 0x0d, &[usual(&[0x8b_88b2])]),
    cue(DiscoveryHatch, Ambient, 0x0b, &[usual(&[0x8b_a952])]),
    cue(
        DiscoveryCry,
        Contact,
        0x23,
        &[usual(&[0x8b_baa2, 0x8b_bb4d])],
    ),
    cue(
        RidleyRoar,
        Ambient,
        0x59,
        &[calls(Usual, &[0xa6_e4c5], Load::BeforeStore)],
    ),
    cue(CeresBabyCry, Contact, 0x24, &[usual(&[0xa6_bfda])]),
    cue(TailSwish, Contact, 0x21, &[usual(&[0xa6_d2ca])]),
    cue(RidleyGetaway, Ambient, 0x4e, &[usual(&[0xa6_aad0])]),
    cue(WarningStroke, Ambient, 0x45, &[usual(&[0xa6_c374])]),
    cue(
        BlockCrumbles,
        Ambient,
        0x0a,
        &[
            block(
                Usual,
                0x8c7c,
                &[
                    0xc9f9, 0xca1c, 0xca41, 0xca66, 0xca8b, 0xcaa0, 0xcab5, 0xcaca, 0xcadf, 0xcb02,
                    0xcb27, 0xcb4c, 0xcb94, 0xcbb7, 0xcbcc, 0xcbe1, 0xcbf6, 0xcc20,
                ],
            ),
            block(
                BombBlock,
                0x8c46,
                &[
                    0xcc3c, 0xcc66, 0xcc92, 0xccbe, 0xccea, 0xcd06, 0xcd22, 0xcd3e,
                ],
            ),
            block(SuperMissileBlock, 0x8c10, &[0xcb71, 0xcc0b]),
        ],
    ),
    cue(
        BlockBreaksOnContact,
        Ambient,
        0x06,
        &[
            block(Usual, 0x8c7c, &[0xc951, 0xc974, 0xc997, 0xc9cf, 0xc9e4]),
            block(
                BombBlock,
                0x8c46,
                &[
                    0xcc35, 0xcc5f, 0xcc8b, 0xccb7, 0xcce3, 0xccff, 0xcd1b, 0xcd37,
                ],
            ),
        ],
    ),
];

const fn cue(cue: CueId, group: SoundGroup, byte: u8, sources: &'static [Source]) -> CueSource {
    CueSource {
        cue,
        alias: CueAlias { group, byte },
        sources,
    }
}

const fn usual(addresses: &'static [u32]) -> Source {
    calls(Usual, addresses, Load::Immediate)
}

const fn calls(occasion: EffectOccasion, addresses: &'static [u32], load: Load) -> Source {
    Source::Calls {
        occasion,
        addresses,
        load,
    }
}

const fn block(occasion: EffectOccasion, opcode: u16, scripts: &'static [u16]) -> Source {
    Source::Block {
        occasion,
        opcode,
        scripts,
    }
}
