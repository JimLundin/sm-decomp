use crate::decode::DecodeError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramByte {
    pub name: &'static str,
    pub offset: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramWord {
    pub name: &'static str,
    pub offset: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramBlock {
    pub name: &'static str,
    pub offset: u32,
    pub len: u16,
}

impl WramBlock {
    pub fn read(self, wram: &[u8]) -> Result<&[u8], DecodeError> {
        usize::try_from(self.offset)
            .ok()
            .and_then(|start| wram.get(start..start.checked_add(usize::from(self.len))?))
            .ok_or(DecodeError::WramTooShort { region: self.name })
    }
}

impl WramByte {
    pub fn read(self, wram: &[u8]) -> Result<u8, DecodeError> {
        wram.get(usize::from(self.offset))
            .copied()
            .ok_or(DecodeError::WramTooShort { region: self.name })
    }
}

impl WramWord {
    pub fn read(self, wram: &[u8]) -> Result<u16, DecodeError> {
        wram.get(usize::from(self.offset)..)
            .and_then(|tail| tail.first_chunk().copied())
            .map(u16::from_le_bytes)
            .ok_or(DecodeError::WramTooShort { region: self.name })
    }
}

pub const NMI_FRAME_TOTAL: WramWord = WramWord {
    name: "NMI_FRAME_COUNTER_INCLUDING_LAG",
    offset: 0x05B8,
};
pub const NMI_FRAME_COUNTER: WramWord = WramWord {
    name: "NMI_FRAME_COUNTER_WORD",
    offset: 0x05B6,
};
pub const NMI_FRAMES_MISSED: WramByte = WramByte {
    name: "NMI_FRAMES_MISSED",
    offset: 0x05BA,
};
pub const GAME_TIME_FRAMES: WramWord = WramWord {
    name: "GAME_TIME_FRAMES",
    offset: 0x09DA,
};
pub const GAME_TIME_SECONDS: WramWord = WramWord {
    name: "GAME_TIME_SECONDS",
    offset: 0x09DC,
};
pub const GAME_TIME_MINUTES: WramWord = WramWord {
    name: "GAME_TIME_MINUTES",
    offset: 0x09DE,
};
pub const GAME_TIME_HOURS: WramWord = WramWord {
    name: "GAME_TIME_HOURS",
    offset: 0x09E0,
};

pub const RANDOM_NUMBER: WramWord = WramWord {
    name: "RANDOM_NUMBER",
    offset: 0x05E5,
};

pub const JOYPAD1_LASTKEYS: WramWord = WramWord {
    name: "JOYPAD1_LASTKEYS",
    offset: 0x008B,
};
pub const JOYPAD1_NEWKEYS: WramWord = WramWord {
    name: "JOYPAD1_NEWKEYS",
    offset: 0x008F,
};
pub const JOYPAD1_NEWKEYS2_UNUSED: WramWord = WramWord {
    name: "JOYPAD1_NEWKEYS2_UNUSED",
    offset: 0x0093,
};
pub const JOYPAD1_PREV: WramWord = WramWord {
    name: "JOYPAD1_PREV",
    offset: 0x0097,
};
pub const JOYPAD1_KEYREPEAT_CTR: WramWord = WramWord {
    name: "JOYPAD1_KEYREPEAT_CTR",
    offset: 0x00A3,
};

pub const GAME_STATE: WramWord = WramWord {
    name: "GAME_STATE",
    offset: 0x0998,
};

pub const SAMUS_X_POS: WramWord = WramWord {
    name: "SAMUS_X_POS",
    offset: 0x0AF6,
};
pub const SAMUS_X_SUBPOS: WramWord = WramWord {
    name: "SAMUS_X_SUBPOS",
    offset: 0x0AF8,
};
pub const SAMUS_Y_POS: WramWord = WramWord {
    name: "SAMUS_Y_POS",
    offset: 0x0AFA,
};
pub const SAMUS_Y_SUBPOS: WramWord = WramWord {
    name: "SAMUS_Y_SUBPOS",
    offset: 0x0AFC,
};

pub const OAM: WramBlock = WramBlock {
    name: "OAM",
    offset: 0x0370,
    len: 0x0220,
};

pub const ROOM_BLOCK_WIDTH: WramWord = WramWord {
    name: "ROOM_WIDTH_IN_BLOCKS",
    offset: 0x07A5,
};

pub const ROOM_BLOCK_HEIGHT: WramWord = WramWord {
    name: "ROOM_HEIGHT_IN_BLOCKS",
    offset: 0x07A7,
};

pub const LEVEL_DATA: WramBlock = WramBlock {
    name: "LEVEL_DATA",
    offset: 0x1_0002,
    len: 0x6400,
};

pub const BTS: WramBlock = WramBlock {
    name: "BTS",
    offset: 0x1_6402,
    len: 0x3200,
};

pub const SCROLLS: WramBlock = WramBlock {
    name: "SCROLLS",
    offset: 0xCD20,
    len: 0x0032,
};

pub const ROOM_PTR: WramWord = WramWord {
    name: "ROOM_PTR",
    offset: 0x079B,
};

pub const ELEVATOR_DIRECTION: WramWord = WramWord {
    name: "ELEVATOR_DIRECTION",
    offset: 0x0799,
};

pub const ELEVATOR_FLAGS: WramWord = WramWord {
    name: "ELEVATOR_FLAGS",
    offset: 0x0E16,
};

pub const ELEVATOR_STATUS: WramWord = WramWord {
    name: "ELEVATOR_STATUS",
    offset: 0x0E18,
};

pub const WAITING_FOR_NMI: WramByte = WramByte {
    name: "WAITING_FOR_NMI",
    offset: 0x05B4,
};

pub const EQUIPPED_ITEMS: WramWord = WramWord {
    name: "EQUIPPED_ITEMS",
    offset: 0x09A2,
};
pub const COLLECTED_ITEMS: WramWord = WramWord {
    name: "COLLECTED_ITEMS",
    offset: 0x09A4,
};
pub const SAMUS_MAX_HEALTH: WramWord = WramWord {
    name: "SAMUS_MAX_HEALTH",
    offset: 0x09C4,
};
pub const SAMUS_MISSILES: WramWord = WramWord {
    name: "SAMUS_MISSILES",
    offset: 0x09C6,
};
pub const SAMUS_MAX_MISSILES: WramWord = WramWord {
    name: "SAMUS_MAX_MISSILES",
    offset: 0x09C8,
};
pub const SAMUS_SUPER_MISSILES: WramWord = WramWord {
    name: "SAMUS_SUPER_MISSILES",
    offset: 0x09CA,
};
pub const SAMUS_POWER_BOMBS: WramWord = WramWord {
    name: "SAMUS_POWER_BOMBS",
    offset: 0x09CE,
};
pub const RESERVE_HEALTH_MODE: WramWord = WramWord {
    name: "RESERVE_HEALTH_MODE",
    offset: 0x09C0,
};
pub const SAMUS_RESERVE_HEALTH: WramWord = WramWord {
    name: "SAMUS_RESERVE_HEALTH",
    offset: 0x09D6,
};

pub const LAYER1_X_SUBPOS: WramWord = WramWord {
    name: "LAYER1_X_SUBPOS",
    offset: 0x090F,
};
pub const LAYER1_X_POS: WramWord = WramWord {
    name: "LAYER1_X_POS",
    offset: 0x0911,
};
pub const LAYER1_Y_SUBPOS: WramWord = WramWord {
    name: "LAYER1_Y_SUBPOS",
    offset: 0x0913,
};
pub const LAYER1_Y_POS: WramWord = WramWord {
    name: "LAYER1_Y_POS",
    offset: 0x0915,
};

pub const LAYER2_X_POS: WramWord = WramWord {
    name: "LAYER2_X_POS",
    offset: 0x0917,
};
pub const LAYER2_Y_POS: WramWord = WramWord {
    name: "LAYER2_Y_POS",
    offset: 0x0919,
};
pub const LAYER2_SCROLL_X: WramByte = WramByte {
    name: "LAYER2_SCROLL_X",
    offset: 0x091B,
};
pub const LAYER2_SCROLL_Y: WramByte = WramByte {
    name: "LAYER2_SCROLL_Y",
    offset: 0x091C,
};
pub const BG1_X_OFFSET: WramWord = WramWord {
    name: "BG1_X_OFFSET",
    offset: 0x091D,
};
pub const BG1_Y_OFFSET: WramWord = WramWord {
    name: "BG1_Y_OFFSET",
    offset: 0x091F,
};
pub const BG2_X_OFFSET: WramWord = WramWord {
    name: "BG2_X_OFFSET",
    offset: 0x0921,
};
pub const BG2_Y_OFFSET: WramWord = WramWord {
    name: "BG2_Y_OFFSET",
    offset: 0x0923,
};
pub const CAMERA_DISTANCE_INDEX: WramWord = WramWord {
    name: "CAMERA_DISTANCE_INDEX",
    offset: 0x0941,
};
pub const UP_SCROLLER: WramWord = WramWord {
    name: "UP_SCROLLER",
    offset: 0x07AD,
};
pub const DOWN_SCROLLER: WramWord = WramWord {
    name: "DOWN_SCROLLER",
    offset: 0x07AF,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilemapUpload {
    pub unwrapped_size: WramWord,
    pub wrapped_size: WramWord,
    pub unwrapped_dst: WramWord,
    pub wrapped_dst: WramWord,
    pub enable: WramWord,
    pub first_halves: WramBlock,
    pub second_halves: WramBlock,
}

const COLUMN_HALF_BYTES: u16 = 0x40;
const ROW_HALF_BYTES: u16 = 0x44;

pub const BG1_COLUMN_UPDATE: TilemapUpload = TilemapUpload {
    unwrapped_size: WramWord {
        name: "BG1_UPDATE_COL_UNWRAPPED_SIZE",
        offset: 0x0956,
    },
    wrapped_size: WramWord {
        name: "BG1_UPDATE_COL_WRAPPED_SIZE",
        offset: 0x0958,
    },
    unwrapped_dst: WramWord {
        name: "BG1_UPDATE_COL_UNWRAPPED_DST",
        offset: 0x095A,
    },
    wrapped_dst: WramWord {
        name: "BG1_UPDATE_COL_WRAPPED_DST",
        offset: 0x095C,
    },
    enable: WramWord {
        name: "BG1_UPDATE_COL_ENABLE",
        offset: 0x0962,
    },
    first_halves: WramBlock {
        name: "BG1_COLUMN_UPDATE_TILEMAP_LEFT_HALVES",
        offset: 0xC8C8,
        len: COLUMN_HALF_BYTES,
    },
    second_halves: WramBlock {
        name: "BG1_COLUMN_UPDATE_TILEMAP_RIGHT_HALVES",
        offset: 0xC908,
        len: COLUMN_HALF_BYTES,
    },
};

pub const BG1_ROW_UPDATE: TilemapUpload = TilemapUpload {
    unwrapped_size: WramWord {
        name: "BG1_UPDATE_ROW_UNWRAPPED_SIZE",
        offset: 0x0964,
    },
    wrapped_size: WramWord {
        name: "BG1_UPDATE_ROW_WRAPPED_SIZE",
        offset: 0x0966,
    },
    unwrapped_dst: WramWord {
        name: "BG1_UPDATE_ROW_UNWRAPPED_DST",
        offset: 0x0968,
    },
    wrapped_dst: WramWord {
        name: "BG1_UPDATE_ROW_WRAPPED_DST",
        offset: 0x096A,
    },
    enable: WramWord {
        name: "BG1_UPDATE_ROW_ENABLE",
        offset: 0x0970,
    },
    first_halves: WramBlock {
        name: "BG1_COLUMN_UPDATE_TILEMAP_TOP_HALVES",
        offset: 0xC948,
        len: ROW_HALF_BYTES,
    },
    second_halves: WramBlock {
        name: "BG1_COLUMN_UPDATE_TILEMAP_BOTTOM_HALVES",
        offset: 0xC98C,
        len: ROW_HALF_BYTES,
    },
};

pub const BG2_COLUMN_UPDATE: TilemapUpload = TilemapUpload {
    unwrapped_size: WramWord {
        name: "BG2_UPDATE_COL_UNWRAPPED_SIZE",
        offset: 0x0972,
    },
    wrapped_size: WramWord {
        name: "BG2_UPDATE_COL_WRAPPED_SIZE",
        offset: 0x0974,
    },
    unwrapped_dst: WramWord {
        name: "BG2_UPDATE_COL_UNWRAPPED_DST",
        offset: 0x0976,
    },
    wrapped_dst: WramWord {
        name: "BG2_UPDATE_COL_WRAPPED_DST",
        offset: 0x0978,
    },
    enable: WramWord {
        name: "BG2_UPDATE_COL_ENABLE",
        offset: 0x097E,
    },
    first_halves: WramBlock {
        name: "BG2_COLUMN_UPDATE_TILEMAP_LEFT_HALVES",
        offset: 0xC9D0,
        len: COLUMN_HALF_BYTES,
    },
    second_halves: WramBlock {
        name: "bg2_column_update_tilemap_right_halves",
        offset: 0xCA10,
        len: COLUMN_HALF_BYTES,
    },
};

pub const BG2_ROW_UPDATE: TilemapUpload = TilemapUpload {
    unwrapped_size: WramWord {
        name: "BG2_UPDATE_ROW_UNWRAPPED_SIZE",
        offset: 0x0980,
    },
    wrapped_size: WramWord {
        name: "BG2_UPDATE_ROW_WRAPPED_SIZE",
        offset: 0x0982,
    },
    unwrapped_dst: WramWord {
        name: "BG2_UPDATE_ROW_UNWRAPPED_DST",
        offset: 0x0984,
    },
    wrapped_dst: WramWord {
        name: "BG2_UPDATE_ROW_WRAPPED_DST",
        offset: 0x0986,
    },
    enable: WramWord {
        name: "BG2_UPDATE_ROW_ENABLE",
        offset: 0x098C,
    },
    first_halves: WramBlock {
        name: "BG2_COLUMN_UPDATE_TILEMAP_TOP_HALVES",
        offset: 0xCA50,
        len: ROW_HALF_BYTES,
    },
    second_halves: WramBlock {
        name: "BG2_COLUMN_UPDATE_TILEMAP_BOTTOM_HALVES",
        offset: 0xCA94,
        len: ROW_HALF_BYTES,
    },
};

pub const SIZE_OF_BG2: WramWord = WramWord {
    name: "SIZE_OF_BG2",
    offset: 0x098E,
};

pub const ROOMDEFROOMSTATE_PTR: WramWord = WramWord {
    name: "ROOMDEFROOMSTATE_PTR",
    offset: 0x07BB,
};

pub const CUSTOM_BACKGROUND: WramBlock = WramBlock {
    name: "CUSTOM_BACKGROUND",
    offset: 0x1_9602,
    len: 0x6400,
};
pub const SAMUS_PREV_X_POS: WramWord = WramWord {
    name: "SAMUS_PREV_X_POS",
    offset: 0x0B10,
};
pub const SAMUS_PREV_X_SUBPOS: WramWord = WramWord {
    name: "SAMUS_PREV_X_SUBPOS",
    offset: 0x0B12,
};
pub const SAMUS_PREV_Y_POS: WramWord = WramWord {
    name: "SAMUS_PREV_Y_POS",
    offset: 0x0B14,
};
pub const SAMUS_PREV_Y_SUBPOS: WramWord = WramWord {
    name: "SAMUS_PREV_Y_SUBPOS",
    offset: 0x0B16,
};

pub const PLM_ID: WramWord = WramWord {
    name: "PLM_ID",
    offset: 0x1C27,
};

pub const CERES_STATUS: WramWord = WramWord {
    name: "CERES_STATUS",
    offset: 0x093F,
};

pub const MESSAGE_BOX_INDEX: WramWord = WramWord {
    name: "MESSAGE_BOX_INDEX",
    offset: 0x1C1F,
};

pub const CUR_IRQ_HANDLER: WramWord = WramWord {
    name: "CUR_IRQ_HANDLER",
    offset: 0x00AB,
};

pub const IRQHANDLER_NEXT_HANDLER: WramWord = WramWord {
    name: "IRQHANDLER_NEXT_HANDLER",
    offset: 0x00A7,
};

pub const PALETTE_BUFFER: WramBlock = WramBlock {
    name: "PALETTE_BUFFER",
    offset: 0xC000,
    len: 0x0200,
};

pub const VRAM_WRITE_QUEUE: WramBlock = WramBlock {
    name: "vram_write_queue",
    offset: 0x00D0,
    len: 0x0200,
};

pub const VRAM_QUEUE_TAIL: WramWord = WramWord {
    name: "VRAM_WRITE_QUEUE_TAIL",
    offset: 0x0330,
};

pub const REG_INIDISP: WramByte = WramByte {
    name: "REG_INIDISP",
    offset: 0x0051,
};

pub const REG_TM: WramByte = WramByte {
    name: "REG_TM",
    offset: 0x0069,
};

pub const REG_TS: WramByte = WramByte {
    name: "REG_TS",
    offset: 0x006B,
};

pub const REG_OBSEL: WramByte = WramByte {
    name: "REG_OBSEL",
    offset: 0x0052,
};

pub const REG_BGMODE: WramByte = WramByte {
    name: "REG_BGMODE",
    offset: 0x0055,
};

pub const REG_MOSAIC: WramByte = WramByte {
    name: "REG_MOSAIC",
    offset: 0x0057,
};

pub const REG_BG_SC: [WramByte; 4] = [
    WramByte {
        name: "REG_BG1SC",
        offset: 0x0058,
    },
    WramByte {
        name: "REG_BG2SC",
        offset: 0x0059,
    },
    WramByte {
        name: "REG_BG3SC",
        offset: 0x005A,
    },
    WramByte {
        name: "REG_BG4SC",
        offset: 0x005C,
    },
];

pub const REG_BG_NBA: [WramByte; 2] = [
    WramByte {
        name: "REG_BG12NBA",
        offset: 0x005D,
    },
    WramByte {
        name: "REG_BG34NBA",
        offset: 0x005E,
    },
];

pub const REG_M7SEL: WramByte = WramByte {
    name: "REG_M7SEL",
    offset: 0x005F,
};

pub const REG_WINDOW_SELECT: [WramByte; 3] = [
    WramByte {
        name: "REG_W12SEL",
        offset: 0x0060,
    },
    WramByte {
        name: "REG_W34SEL",
        offset: 0x0061,
    },
    WramByte {
        name: "REG_WOBJSEL",
        offset: 0x0062,
    },
];

pub const REG_WINDOW_EDGES: [WramByte; 4] = [
    WramByte {
        name: "REG_WH0",
        offset: 0x0063,
    },
    WramByte {
        name: "REG_WH1",
        offset: 0x0064,
    },
    WramByte {
        name: "REG_WH2",
        offset: 0x0065,
    },
    WramByte {
        name: "REG_WH3",
        offset: 0x0066,
    },
];

pub const REG_WBGLOG: WramByte = WramByte {
    name: "REG_WBGLOG",
    offset: 0x0067,
};

pub const REG_WOBJLOG: WramByte = WramByte {
    name: "REG_WOBJLOG",
    offset: 0x0068,
};

pub const REG_TMW: WramByte = WramByte {
    name: "REG_TMW",
    offset: 0x006C,
};

pub const REG_TSW: WramByte = WramByte {
    name: "REG_TSW",
    offset: 0x006D,
};

pub const REG_CGWSEL: WramByte = WramByte {
    name: "REG_CGWSEL",
    offset: 0x006F,
};

pub const REG_CGADSUB: WramByte = WramByte {
    name: "REG_CGADSUB",
    offset: 0x0072,
};

pub const REG_COLDATA: [WramByte; 3] = [
    WramByte {
        name: "REG_COLDATA",
        offset: 0x0074,
    },
    WramByte {
        name: "REG_COLDATA[1]",
        offset: 0x0075,
    },
    WramByte {
        name: "REG_COLDATA[2]",
        offset: 0x0076,
    },
];

pub const GAMEPLAY_TM: WramByte = WramByte {
    name: "GAMEPLAY_TM",
    offset: 0x006A,
};

pub const GAMEPLAY_BG3SC: WramByte = WramByte {
    name: "GAMEPLAY_BG3SC",
    offset: 0x005B,
};

pub const GAMEPLAY_COLOUR_MATH: [WramByte; 2] = [
    WramByte {
        name: "GAMEPLAY_CGWSEL",
        offset: 0x0070,
    },
    WramByte {
        name: "GAMEPLAY_CGADSUB",
        offset: 0x0073,
    },
];

pub const REG_SETINI: WramByte = WramByte {
    name: "REG_SETINI",
    offset: 0x0077,
};

pub const REG_M7: [WramWord; 6] = [
    WramWord {
        name: "REG_M7A",
        offset: 0x0078,
    },
    WramWord {
        name: "REG_M7B",
        offset: 0x007A,
    },
    WramWord {
        name: "REG_M7C",
        offset: 0x007C,
    },
    WramWord {
        name: "REG_M7D",
        offset: 0x007E,
    },
    WramWord {
        name: "REG_M7X",
        offset: 0x0080,
    },
    WramWord {
        name: "REG_M7Y",
        offset: 0x0082,
    },
];

pub const REG_BG_SCROLL: [[WramWord; 2]; 4] = [
    [
        WramWord {
            name: "REG_BG1HOFS",
            offset: 0x00B1,
        },
        WramWord {
            name: "REG_BG1VOFS",
            offset: 0x00B3,
        },
    ],
    [
        WramWord {
            name: "REG_BG2HOFS",
            offset: 0x00B5,
        },
        WramWord {
            name: "REG_BG2VOFS",
            offset: 0x00B7,
        },
    ],
    [
        WramWord {
            name: "REG_BG3HOFS",
            offset: 0x00B9,
        },
        WramWord {
            name: "REG_BG3VOFS",
            offset: 0x00BB,
        },
    ],
    [
        WramWord {
            name: "REG_BG4HOFS",
            offset: 0x00BD,
        },
        WramWord {
            name: "REG_BG4VOFS",
            offset: 0x00BF,
        },
    ],
];

pub const SAMUS_Y_SUBSPEED: WramWord = WramWord {
    name: "SAMUS_Y_SUBSPEED",
    offset: 0x0B2C,
};
pub const SAMUS_Y_SPEED: WramWord = WramWord {
    name: "SAMUS_Y_SPEED",
    offset: 0x0B2E,
};
pub const SAMUS_Y_DIR: WramWord = WramWord {
    name: "SAMUS_Y_DIR",
    offset: 0x0B36,
};
pub const SAMUS_MOMENTUM_FLAG: WramWord = WramWord {
    name: "SAMUS_HAS_MOMENTUM_FLAG",
    offset: 0x0B3C,
};
pub const SAMUS_EXTRA_SPEED: WramWord = WramWord {
    name: "SAMUS_X_EXTRA_RUN_SPEED",
    offset: 0x0B42,
};
pub const SAMUS_EXTRA_SUBSPEED: WramWord = WramWord {
    name: "SAMUS_X_EXTRA_RUN_SUBSPEED",
    offset: 0x0B44,
};
pub const SAMUS_BASE_SPEED: WramWord = WramWord {
    name: "SAMUS_X_BASE_SPEED",
    offset: 0x0B46,
};
pub const SAMUS_BASE_SUBSPEED: WramWord = WramWord {
    name: "SAMUS_X_BASE_SUBSPEED",
    offset: 0x0B48,
};
pub const SAMUS_ACCEL_MODE: WramWord = WramWord {
    name: "SAMUS_X_ACCEL_MODE",
    offset: 0x0B4A,
};
pub const SAMUS_POSE: WramWord = WramWord {
    name: "SAMUS_POSE",
    offset: 0x0A1C,
};
pub const SAMUS_PREV_POSE: WramWord = WramWord {
    name: "SAMUS_PREV_POSE",
    offset: 0x0A20,
};
pub const SAMUS_PREV_MOVEMENT_TYPE2: WramByte = WramByte {
    name: "SAMUS_PREV_MOVEMENT_TYPE2",
    offset: 0x0A23,
};
pub const SAMUS_CHANGED_POSE: WramWord = WramWord {
    name: "SAMUS_LAST_DIFFERENT_POSE",
    offset: 0x0A24,
};

pub const SAMUS_ANIMATION_TIMER: WramWord = WramWord {
    name: "SAMUS_ANIM_FRAME_TIMER",
    offset: 0x0A94,
};
pub const SAMUS_ANIM_FRAME: WramWord = WramWord {
    name: "SAMUS_ANIM_FRAME",
    offset: 0x0A96,
};
pub const SPEED_BOOSTER_LEVEL: WramWord = WramWord {
    name: "SPEED_BOOSTER_LEVEL",
    offset: 0x0B3E,
};
pub const SAMUS_SLOPE_ADJUSTED: WramWord = WramWord {
    name: "SAMUS_SLOPE_ADJUSTED",
    offset: 0x0DBA,
};
pub const SLOW_GRAPPLE_SCROLLING: WramWord = WramWord {
    name: "SLOW_GRAPPLE_SCROLLING",
    offset: 0x0CF8,
};
pub const SAMUS_JUMP_HELD: WramWord = WramWord {
    name: "SAMUS_JUMP_HELD_FRAMES",
    offset: 0x0AF4,
};
pub const SAMUS_INPUT_HANDLER: WramWord = WramWord {
    name: "SAMUS_POSE_INPUT_HANDLER",
    offset: 0x0A60,
};
pub const SAMUS_DRAW_HANDLER: WramWord = WramWord {
    name: "SAMUS_DRAW_HANDLER",
    offset: 0x0A5C,
};
pub const ITEM_BIT_ARRAY: WramBlock = WramBlock {
    name: "ITEM_BIT_ARRAY",
    offset: 0xD870,
    len: 0x0040,
};
pub const HUD_TILEMAP: WramBlock = WramBlock {
    name: "HUD_TILEMAP",
    offset: 0xC608,
    len: 0x00C0,
};
pub const HUD_ITEM_INDEX: WramWord = WramWord {
    name: "HUD_ITEM_INDEX",
    offset: 0x09D2,
};
pub const SAMUS_PREV_HEALTH: WramWord = WramWord {
    name: "SAMUS_PREV_HEALTH",
    offset: 0x0A06,
};
pub const SAMUS_PREV_MISSILES: WramWord = WramWord {
    name: "SAMUS_PREV_MISSILES",
    offset: 0x0A08,
};
pub const MAP_TILES_EXPLORED: WramBlock = WramBlock {
    name: "MAP_TILES_EXPLORED",
    offset: 0x07F7,
    len: 0x0100,
};
pub const AREA_INDEX: WramWord = WramWord {
    name: "AREA_INDEX",
    offset: 0x079F,
};
pub const HAS_AREA_MAP: WramWord = WramWord {
    name: "HAS_AREA_MAP",
    offset: 0x0789,
};
pub const DEBUG_DISABLE_MINIMAP: WramWord = WramWord {
    name: "DEBUG_DISABLE_MINIMAP",
    offset: 0x05F7,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramTable {
    pub name: &'static str,
    pub offset: u16,
    pub stride: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotField {
    Species,
    XPos,
    XSubpos,
    YPos,
    YSubpos,
    XRadius,
    YRadius,
    Properties,
    ExtraProperties,
    Health,
    Spritemap,
    Timer,
    Instruction,
    InstructionTimer,
    PaletteIndex,
    Layer,
    FlashTimer,
    FrozenTimer,
    InvincibilityTimer,
    ShakeTimer,
    FrameCounter,
    Bank,
    VarA,
    VarB,
    VarC,
    VarD,
    VarE,
    VarF,
    Parameter1,
    Parameter2,
}

impl SlotField {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Species => "enemy_ptr",
            Self::XPos => "x_pos",
            Self::XSubpos => "x_subpos",
            Self::YPos => "y_pos",
            Self::YSubpos => "y_subpos",
            Self::XRadius => "x_width",
            Self::YRadius => "y_height",
            Self::Properties => "properties",
            Self::ExtraProperties => "extra_properties",
            Self::Health => "health",
            Self::Spritemap => "spritemap_pointer",
            Self::Timer => "timer",
            Self::Instruction => "current_instruction",
            Self::InstructionTimer => "instruction_timer",
            Self::PaletteIndex => "palette_index",
            Self::Layer => "layer",
            Self::FlashTimer => "flash_timer",
            Self::FrozenTimer => "frozen_timer",
            Self::InvincibilityTimer => "invincibility_timer",
            Self::ShakeTimer => "shake_timer",
            Self::FrameCounter => "frame_counter",
            Self::Bank => "bank",
            Self::VarA => "var_a",
            Self::VarB => "var_b",
            Self::VarC => "var_c",
            Self::VarD => "var_d",
            Self::VarE => "var_e",
            Self::VarF => "var_f",
            Self::Parameter1 => "parameter_1",
            Self::Parameter2 => "parameter_2",
        }
    }

    #[must_use]
    pub const fn offset(self) -> u16 {
        match self {
            Self::Species => 0x00,
            Self::XPos => 0x02,
            Self::XSubpos => 0x04,
            Self::YPos => 0x06,
            Self::YSubpos => 0x08,
            Self::XRadius => 0x0A,
            Self::YRadius => 0x0C,
            Self::Properties => 0x0E,
            Self::ExtraProperties => 0x10,
            Self::Health => 0x14,
            Self::Spritemap => 0x16,
            Self::Timer => 0x18,
            Self::Instruction => 0x1A,
            Self::InstructionTimer => 0x1C,
            Self::PaletteIndex => 0x1E,
            Self::Layer => 0x22,
            Self::FlashTimer => 0x24,
            Self::FrozenTimer => 0x26,
            Self::InvincibilityTimer => 0x28,
            Self::ShakeTimer => 0x2A,
            Self::FrameCounter => 0x2C,
            Self::Bank => 0x2E,
            Self::VarA => 0x30,
            Self::VarB => 0x32,
            Self::VarC => 0x34,
            Self::VarD => 0x36,
            Self::VarE => 0x38,
            Self::VarF => 0x3A,
            Self::Parameter1 => 0x3C,
            Self::Parameter2 => 0x3E,
        }
    }
}

impl WramTable {
    pub fn word(self, field: SlotField, slot: u16) -> Result<WramWord, DecodeError> {
        slot.checked_mul(self.stride)
            .and_then(|start| start.checked_add(self.offset))
            .and_then(|start| start.checked_add(field.offset()))
            .map(|offset| WramWord {
                name: field.name(),
                offset,
            })
            .ok_or_else(|| DecodeError::WramTooShort {
                region: field.name(),
            })
    }
}

pub const ENEMY_DATA: WramTable = WramTable {
    name: "enemy_data",
    offset: 0x0F78,
    stride: 0x40,
};

pub const ENEMY_SPECIES: SlotField = SlotField::Species;
pub const ENEMY_X_POS: SlotField = SlotField::XPos;
pub const ENEMY_X_SUBPOS: SlotField = SlotField::XSubpos;
pub const ENEMY_Y_POS: SlotField = SlotField::YPos;
pub const ENEMY_Y_SUBPOS: SlotField = SlotField::YSubpos;
pub const ENEMY_X_RADIUS: SlotField = SlotField::XRadius;
pub const ENEMY_Y_RADIUS: SlotField = SlotField::YRadius;
pub const ENEMY_PROPERTIES: SlotField = SlotField::Properties;
pub const ENEMY_EXTRA_PROPERTIES: SlotField = SlotField::ExtraProperties;
pub const ENEMY_HEALTH: SlotField = SlotField::Health;
pub const ENEMY_SPRITEMAP: SlotField = SlotField::Spritemap;
pub const ENEMY_TIMER: SlotField = SlotField::Timer;
pub const ENEMY_INSTRUCTION: SlotField = SlotField::Instruction;
pub const ENEMY_INSTRUCTION_TIMER: SlotField = SlotField::InstructionTimer;
pub const ENEMY_PALETTE_INDEX: SlotField = SlotField::PaletteIndex;
pub const ENEMY_LAYER: SlotField = SlotField::Layer;
pub const ENEMY_FLASH_TIMER: SlotField = SlotField::FlashTimer;
pub const ENEMY_FROZEN_TIMER: SlotField = SlotField::FrozenTimer;
pub const ENEMY_INVINCIBILITY_TIMER: SlotField = SlotField::InvincibilityTimer;
pub const ENEMY_SHAKE_TIMER: SlotField = SlotField::ShakeTimer;
pub const ENEMY_FRAME_COUNTER: SlotField = SlotField::FrameCounter;
pub const ENEMY_BANK: SlotField = SlotField::Bank;
pub const ENEMY_AI_VARIABLES: [SlotField; 6] = [
    SlotField::VarA,
    SlotField::VarB,
    SlotField::VarC,
    SlotField::VarD,
    SlotField::VarE,
    SlotField::VarF,
];
pub const ENEMY_PARAMETER_1: SlotField = SlotField::Parameter1;
pub const ENEMY_PARAMETER_2: SlotField = SlotField::Parameter2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramArray {
    pub name: &'static str,
    pub offset: u16,
}

pub const INTERACTIVE_ENEMY_INDICES: WramArray = WramArray {
    name: "INTERACTIVE_ENEMY_INDICES",
    offset: 0x17EC,
};

impl WramArray {
    pub fn word(self, slot: u16) -> Result<WramWord, DecodeError> {
        slot.checked_mul(2)
            .and_then(|start| start.checked_add(self.offset))
            .map(|offset| WramWord {
                name: self.name,
                offset,
            })
            .ok_or(DecodeError::WramTooShort { region: self.name })
    }
}

pub const PLM_HEADER_PTR: WramArray = WramArray {
    name: "PLM_HEADER_PTR",
    offset: 0x1C37,
};
pub const PLM_BLOCK_INDICES: WramArray = WramArray {
    name: "PLM_BLOCK_INDICES",
    offset: 0x1C87,
};
pub const PLM_ROOM_ARGUMENTS: WramArray = WramArray {
    name: "PLM_ROOM_ARGUMENTS",
    offset: 0x1DC7,
};
pub const PLM_VARIABLE: WramArray = WramArray {
    name: "PLM_VARIABLE",
    offset: 0x1E17,
};
pub const PLM_INSTRUCTION_TIMER: WramArray = WramArray {
    name: "PLM_INSTRUCTION_TIMER",
    offset: 0xDE1C,
};

pub const PROJECTILE_X_POS: WramArray = WramArray {
    name: "PROJECTILE_X_POS",
    offset: 0x0B64,
};
pub const PROJECTILE_Y_POS: WramArray = WramArray {
    name: "PROJECTILE_Y_POS",
    offset: 0x0B78,
};
pub const PROJECTILE_X_SUBPOS: WramArray = WramArray {
    name: "PROJECTILE_BOMB_X_SUBPOS",
    offset: 0x0B8C,
};
pub const PROJECTILE_Y_SUBPOS: WramArray = WramArray {
    name: "PROJECTILE_BOMB_Y_SUBPOS",
    offset: 0x0BA0,
};
pub const PROJECTILE_X_RADIUS: WramArray = WramArray {
    name: "PROJECTILE_X_RADIUS",
    offset: 0x0BB4,
};
pub const PROJECTILE_Y_RADIUS: WramArray = WramArray {
    name: "PROJECTILE_Y_RADIUS",
    offset: 0x0BC8,
};
pub const PROJECTILE_X_SPEED: WramArray = WramArray {
    name: "PROJECTILE_BOMB_X_SPEED",
    offset: 0x0BDC,
};
pub const PROJECTILE_Y_SPEED: WramArray = WramArray {
    name: "PROJECTILE_BOMB_Y_SPEED",
    offset: 0x0BF0,
};
pub const PROJECTILE_DIR: WramArray = WramArray {
    name: "PROJECTILE_DIR",
    offset: 0x0C04,
};
pub const PROJECTILE_TYPE: WramArray = WramArray {
    name: "PROJECTILE_TYPE",
    offset: 0x0C18,
};
pub const PROJECTILE_DAMAGE: WramArray = WramArray {
    name: "PROJECTILE_DAMAGE",
    offset: 0x0C2C,
};
pub const PROJECTILE_INSTRUCTION_PTR: WramArray = WramArray {
    name: "PROJECTILE_BOMB_INSTRUCTION_PTR",
    offset: 0x0C40,
};
pub const PROJECTILE_INSTRUCTION_TIMERS: WramArray = WramArray {
    name: "PROJECTILE_BOMB_INSTRUCTION_TIMERS",
    offset: 0x0C54,
};
pub const PROJECTILE_TIMERS: WramArray = WramArray {
    name: "PROJECTILE_TIMERS",
    offset: 0x0C90,
};
pub const COOLDOWN_TIMER: WramWord = WramWord {
    name: "COOLDOWN_TIMER",
    offset: 0x0CCC,
};
pub const SAMUS_HIT_PROTECTION: WramWord = WramWord {
    name: "SAMUS_HIT_PROTECTION",
    offset: 0x18A8,
};

pub const SAMUS_KNOCKBACK_TIMER: WramWord = WramWord {
    name: "SAMUS_KNOCKBACK_TIMER",
    offset: 0x18AA,
};

pub const SAMUS_KNOCKBACK_DIRECTION: WramWord = WramWord {
    name: "SAMUS_KNOCKBACK_DIRECTION",
    offset: 0x0A52,
};

pub const SAMUS_KNOCKBACK_X_DIRECTION: WramWord = WramWord {
    name: "SAMUS_KNOCKBACK_X_DIRECTION",
    offset: 0x0A54,
};

pub const SAMUS_BOUNCE_STATE: WramWord = WramWord {
    name: "USED_FOR_BALL_BOUNCE_ON_LANDING",
    offset: 0x0B20,
};

pub struct DirectionalTravelWords {
    pub direction: types::Heading,
    pub whole: WramWord,
    pub fraction: WramWord,
}

pub const SAMUS_DIRECTIONAL_TRAVEL: [DirectionalTravelWords; 4] = [
    DirectionalTravelWords {
        direction: types::Heading::Left,
        whole: WramWord {
            name: "SAMUS_LEFT_TRAVEL",
            offset: 0x0DAA,
        },
        fraction: WramWord {
            name: "SAMUS_LEFT_TRAVEL_FRACTION",
            offset: 0x0DAC,
        },
    },
    DirectionalTravelWords {
        direction: types::Heading::Right,
        whole: WramWord {
            name: "SAMUS_RIGHT_TRAVEL",
            offset: 0x0DAE,
        },
        fraction: WramWord {
            name: "SAMUS_RIGHT_TRAVEL_FRACTION",
            offset: 0x0DB0,
        },
    },
    DirectionalTravelWords {
        direction: types::Heading::Up,
        whole: WramWord {
            name: "SAMUS_UP_TRAVEL",
            offset: 0x0DB2,
        },
        fraction: WramWord {
            name: "SAMUS_UP_TRAVEL_FRACTION",
            offset: 0x0DB4,
        },
    },
    DirectionalTravelWords {
        direction: types::Heading::Down,
        whole: WramWord {
            name: "SAMUS_DOWN_TRAVEL",
            offset: 0x0DB6,
        },
        fraction: WramWord {
            name: "SAMUS_DOWN_TRAVEL_FRACTION",
            offset: 0x0DB8,
        },
    },
];

pub const CINEMATIC_ACTIVE: WramWord = WramWord {
    name: "cinematic_function",
    offset: 0x1f51,
};

pub const OAM_LOW_TABLE: WramBlock = WramBlock {
    name: "OAM_LOW",
    offset: 0x0370,
    len: 0x0200,
};

pub const OAM_HIGH_TABLE: WramBlock = WramBlock {
    name: "OAM_HIGH",
    offset: 0x0570,
    len: 0x0020,
};

pub const SAMUS_PROFILE: WramBlock = WramBlock {
    name: "SAMUS_PROFILE",
    offset: 0x09A2,
    len: 0x0060,
};

pub const SAVED_PROGRESS: WramBlock = WramBlock {
    name: "SAVED_PROGRESS",
    offset: 0xD820,
    len: 0x00F4,
};

pub const EXPLORED_MAPS: WramBlock = WramBlock {
    name: "EXPLORED_MAPS",
    offset: 0xCD52,
    len: 0x0700,
};

pub const CRATERIA_MAP_STATION: WramByte = WramByte {
    name: "CRATERIA_MAP_STATION",
    offset: 0xD908,
};

pub const SAMUS_PREV_MOVEMENT_TYPE: WramByte = WramByte {
    name: "SAMUS_PREV_MOVEMENT_TYPE",
    offset: 0x0A11,
};

pub const NUM_DEMO_SETS: WramByte = WramByte {
    name: "NUM_DEMO_SETS",
    offset: 0x1F59,
};

pub const SOUND_3_QUEUE_START: WramByte = WramByte {
    name: "SOUND_3_QUEUE_START",
    offset: 0x0645,
};

pub const SOUND_3_QUEUE_END: WramByte = WramByte {
    name: "SOUND_3_QUEUE_END",
    offset: 0x0648,
};

pub const REG_HDMAEN: WramByte = WramByte {
    name: "REG_HDMAEN",
    offset: 0x0085,
};

pub const DOOR_UPLOAD_TARGET: WramWord = WramWord {
    name: "DOOR_VRAM_UPDATE_DEST",
    offset: 0x05BE,
};

pub const DOOR_UPLOAD_SIZE: WramWord = WramWord {
    name: "DOOR_VRAM_UPDATE_SIZE",
    offset: 0x05C3,
};

pub const ENEMY_LOAD_PROGRESS: WramWord = WramWord {
    name: "ENEMY_LOAD_PROGRESS",
    offset: 0x0E7C,
};

pub const BG_TILEMAP_BUFFER: WramBlock = WramBlock {
    name: "BG_TILEMAP_BUFFER",
    offset: 0x4000,
    len: 0x0800,
};

pub const BG2_TILEMAP_BUFFER: WramBlock = WramBlock {
    name: "BG2_TILEMAP_BUFFER",
    offset: 0x3000,
    len: 0x0800,
};
