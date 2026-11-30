#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitSite {
    pub routine: &'static str,
    pub entry: u32,
    pub loop_pcs: &'static [u32],
}

pub const WAIT_SITES: [WaitSite; 3] = [
    WaitSite {
        routine: "$80:8338 Wait for NMI (LDA $05B4; BNE)",
        entry: 0x80_8338,
        loop_pcs: &[0x80_8343, 0x80_8346],
    },
    WaitSite {
        routine: "$85:8136 Wait for lag frame (LDA $05B8 compare loop)",
        entry: 0x85_8136,
        loop_pcs: &[0x85_813c, 0x85_813f],
    },
    WaitSite {
        routine: "$85:84A3 Message box input loop (spins on $4212 and the joypad)",
        entry: 0x85_84a3,
        loop_pcs: &[
            0x85_84a3, 0x85_84a6, 0x85_84a8, 0x85_84aa, 0x85_84ad, 0x85_84af, 0x85_84b2,
        ],
    },
];

pub fn is_wait_site(pc: u32) -> bool {
    WAIT_SITES.iter().any(|site| site.loop_pcs.contains(&pc))
}
