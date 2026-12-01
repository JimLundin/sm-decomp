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
    pub polled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NmiKind {
    Requested,
    Overrun,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
    pub emulation: bool,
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

#[derive(Clone, Debug)]
pub struct FrameRecord {
    pub index: u64,
    pub video_frame: u32,
    pub pad: Pad,
    pub cut: Cut,
    pub joypad_reads: u32,
    pub wait_entry: Option<Beam>,
    pub overscan: bool,
    pub cpu: CpuRegisters,
    pub wram: Box<[u8]>,
    pub vram: Box<[u16]>,
    pub cgram: Box<[u16]>,
    pub oam: Box<[u8]>,
    pub sram: Box<[u8]>,
    pub ppu: PpuRegisters,
    pub apu_log: Vec<ApuAccess>,
    pub hits: Vec<Hit>,
}

impl FrameRecord {
    pub fn nmi(&self) -> Option<Nmi> {
        match self.cut {
            Cut::NmiReturn(nmi) => Some(nmi),
            Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => None,
        }
    }
}
