pub mod cache;
pub mod codec;
pub mod game;
pub mod inputs;
pub mod lean;
pub mod lock;
pub mod lsnes;
pub mod room_seeds;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pad(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nmi {
    pub kind: NmiKind,
    pub interrupted_pc: u32,
    pub pad_poll: PadPoll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NmiKind {
    Requested,
    Overrun,
}

impl NmiKind {
    const TAGS: [Tagged<Self>; 2] = [Self::Requested.tag(), Self::Overrun.tag()];

    const fn tag(self) -> Tagged<Self> {
        let byte = match self {
            Self::Requested => b'Q',
            Self::Overrun => b'O',
        };
        Tagged { byte, value: self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadPoll {
    Skipped,
    Read,
}

impl PadPoll {
    const TAGS: [Tagged<Self>; 2] = [Self::Skipped.tag(), Self::Read.tag()];

    const fn tag(self) -> Tagged<Self> {
        let byte = match self {
            Self::Skipped => b'S',
            Self::Read => b'R',
        };
        Tagged { byte, value: self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    NmiReturn(Nmi),
    VblankWithoutNmi,
    NmiStillRunning { interrupted_pc: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Beam {
    pub v: u16,
    pub h: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CpuRegisters {
    pub a: u16,
    pub x: u16,
    pub y: u16,
    pub s: u16,
    pub pc: u16,
    pub d: u16,
    pub k: u8,
    pub db: u8,
    pub p: u8,
    pub mode: CpuMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CpuMode {
    Native,
    Emulation,
}

impl CpuRegisters {
    pub const ZERO: Self = Self {
        a: 0,
        x: 0,
        y: 0,
        s: 0,
        pc: 0,
        d: 0,
        k: 0,
        db: 0,
        p: 0,
        mode: CpuMode::Native,
    };
}

impl CpuMode {
    const TAGS: [Tagged<Self>; 2] = [Self::Native.tag(), Self::Emulation.tag()];

    const fn tag(self) -> Tagged<Self> {
        let byte = match self {
            Self::Native => b'N',
            Self::Emulation => b'E',
        };
        Tagged { byte, value: self }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PpuRegisters {
    pub inidisp: u8,
    pub obsel: u8,
    pub bgmode: u8,
    pub mosaic: u8,
    pub bg_sc: [u8; 4],
    pub bg12nba: u8,
    pub bg34nba: u8,
    pub bg_scroll: [[u16; 2]; 4],
    pub m7sel: u8,
    pub m7: [i16; 6],
    pub window_select: [u8; 3],
    pub window_positions: [u8; 4],
    pub wbglog: u8,
    pub wobjlog: u8,
    pub screens: [u8; 4],
    pub cgwsel: u8,
    pub cgadsub: u8,
    pub fixed_color: [u8; 3],
    pub setini: u8,
    pub nmitimen: u8,
    pub htime: u16,
    pub vtime: u16,
    pub hdmaen: u8,
    pub memsel: u8,
    pub dma: [[u8; 11]; 8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hit {
    pub pc: u32,
    pub beam: Beam,
    pub peek: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ApuAccess {
    pub kind: ApuAccessKind,
    pub port: u8,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApuAccessKind {
    CpuWrite,
    CpuRead,
}

impl ApuAccessKind {
    const TAGS: [Tagged<Self>; 2] = [Self::CpuWrite.tag(), Self::CpuRead.tag()];

    const fn tag(self) -> Tagged<Self> {
        let byte = match self {
            Self::CpuWrite => b'W',
            Self::CpuRead => b'R',
        };
        Tagged { byte, value: self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanHeight {
    Standard,
    Overscan,
}

impl ScanHeight {
    const TAGS: [Tagged<Self>; 2] = [Self::Standard.tag(), Self::Overscan.tag()];

    const fn tag(self) -> Tagged<Self> {
        let byte = match self {
            Self::Standard => b'S',
            Self::Overscan => b'O',
        };
        Tagged { byte, value: self }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameRecord {
    pub index: u64,
    pub video_frame: u32,
    pub pad: Pad,
    pub cut: Cut,
    pub joypad_reads: u32,
    pub wait_entry: Option<Beam>,
    pub scan: ScanHeight,
    pub cpu: CpuRegisters,
    pub wram: Vec<u8>,
    pub vram: Vec<u16>,
    pub cgram: Vec<u16>,
    pub oam: Vec<u8>,
    pub sram: Vec<u8>,
    pub ppu: PpuRegisters,
    pub apu_log: Vec<ApuAccess>,
    pub hits: Vec<Hit>,
}

impl FrameRecord {
    #[cfg(test)]
    fn fixture(index: u64, wram: Vec<u8>, vram: Vec<u16>, save_size: usize) -> Self {
        Self {
            index,
            video_frame: 0,
            pad: Pad(0),
            cut: Cut::VblankWithoutNmi,
            joypad_reads: 0,
            wait_entry: None,
            scan: crate::ScanHeight::Standard,
            cpu: CpuRegisters::ZERO,
            wram,
            vram,
            cgram: std::iter::repeat_n(0x7FFF, 0x100).collect(),
            oam: std::iter::repeat_n(1, 0x220).collect(),
            sram: std::iter::repeat_n(2, save_size).collect(),
            ppu: PpuRegisters::default(),
            apu_log: Vec::new(),
            hits: Vec::new(),
        }
    }

    pub fn record_hits(&mut self, hits: Vec<Hit>) {
        self.hits = hits;
    }

    pub const fn renumber(&mut self, index: u64) {
        self.index = index;
    }

    pub const fn nmi(&self) -> Option<Nmi> {
        match self.cut {
            Cut::NmiReturn(nmi) => Some(nmi),
            Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => None,
        }
    }
}

pub(crate) struct Tagged<T> {
    byte: u8,
    value: T,
}

fn tagged<T: Copy>(tag: u8, variants: &[Tagged<T>]) -> Option<T> {
    variants
        .iter()
        .find(|variant| variant.byte == tag)
        .map(|variant| variant.value)
}

#[cfg(test)]
fn with_byte(bytes: &[u8], at: usize, value: u8) -> Option<Vec<u8>> {
    let (head, tail) = bytes.split_at_checked(at)?;
    let (_, rest) = tail.split_first()?;
    Some([head, core::slice::from_ref(&value), rest].concat())
}
