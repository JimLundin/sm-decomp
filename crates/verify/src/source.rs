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
            .ok_or(DecodeError::WramTooShort { source: self.name })
    }
}

impl WramByte {
    pub fn read(self, wram: &[u8]) -> Result<u8, DecodeError> {
        wram.get(usize::from(self.offset))
            .copied()
            .ok_or(DecodeError::WramTooShort { source: self.name })
    }
}

impl WramWord {
    pub fn read(self, wram: &[u8]) -> Result<u16, DecodeError> {
        read_wram_word(wram, usize::from(self.offset))
            .ok_or(DecodeError::WramTooShort { source: self.name })
    }
}

pub(super) fn read_wram_word(wram: &[u8], at: usize) -> Option<u16> {
    wram.get(at..)
        .and_then(<[u8]>::first_chunk)
        .copied()
        .map(u16::from_le_bytes)
}

pub const NMI_FRAME_COUNTER_INCLUDING_LAG: WramWord = WramWord {
    name: "NMI_FRAME_COUNTER_INCLUDING_LAG",
    offset: 0x05B8,
};
pub const NMI_FRAME_COUNTER_WORD: WramWord = WramWord {
    name: "NMI_FRAME_COUNTER_WORD",
    offset: 0x05B6,
};
pub const NMI_FRAMES_MISSED: WramByte = WramByte {
    name: "NMI_FRAMES_MISSED",
    offset: 0x05BA,
};
pub const NMI_FRAMES_MISSED_MAX: WramByte = WramByte {
    name: "NMI_FRAMES_MISSED_MAX",
    offset: 0x05BB,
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

pub const ROOM_WIDTH_IN_BLOCKS: WramWord = WramWord {
    name: "ROOM_WIDTH_IN_BLOCKS",
    offset: 0x07A5,
};

pub const ROOM_HEIGHT_IN_BLOCKS: WramWord = WramWord {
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
pub const SAMUS_MAX_SUPER_MISSILES: WramWord = WramWord {
    name: "SAMUS_MAX_SUPER_MISSILES",
    offset: 0x09CC,
};
pub const SAMUS_POWER_BOMBS: WramWord = WramWord {
    name: "SAMUS_POWER_BOMBS",
    offset: 0x09CE,
};
pub const SAMUS_MAX_POWER_BOMBS: WramWord = WramWord {
    name: "SAMUS_MAX_POWER_BOMBS",
    offset: 0x09D0,
};
pub const RESERVE_HEALTH_MODE: WramWord = WramWord {
    name: "RESERVE_HEALTH_MODE",
    offset: 0x09C0,
};
pub const SAMUS_MAX_RESERVE_HEALTH: WramWord = WramWord {
    name: "SAMUS_MAX_RESERVE_HEALTH",
    offset: 0x09D4,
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

pub const PREVIOUS_LAYER1_X_BLOCK: WramWord = WramWord {
    name: "PREVIOUS_LAYER1_X_BLOCK",
    offset: 0x08FF,
};
pub const PREVIOUS_LAYER1_Y_BLOCK: WramWord = WramWord {
    name: "PREVIOUS_LAYER1_Y_BLOCK",
    offset: 0x0901,
};
pub const PREVIOUS_LAYER2_X_BLOCK: WramWord = WramWord {
    name: "PREVIOUS_LAYER2_X_BLOCK",
    offset: 0x0903,
};
pub const PREVIOUS_LAYER2_Y_BLOCK: WramWord = WramWord {
    name: "PREVIOUS_LAYER2_Y_BLOCK",
    offset: 0x0905,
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

pub const PLM_ITEM_GFX_INDEX: WramWord = WramWord {
    name: "PLM_ITEM_GFX_INDEX",
    offset: 0x1C2D,
};

pub const PLM_ITEM_GFX_PTRS: WramBlock = WramBlock {
    name: "PLM_ITEM_GFX_PTRS",
    offset: 0x1C2F,
    len: 8,
};

pub const ITEM_GFX_TILE_TABLE: WramBlock = WramBlock {
    name: "tile_table",
    offset: 0xA470,
    len: 0x40,
};

pub const MESSAGE_BOX_ANIMATION_Y_RADIUS: WramWord = WramWord {
    name: "MESSAGE_BOX_ANIMATION_Y_RADIUS",
    offset: 0x05A2,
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

pub const JOYPAD_CTR_REPEAT_FIRST: WramWord = WramWord {
    name: "JOYPAD_CTR_REPEAT_FIRST",
    offset: 0x0087,
};

pub const JOYPAD_CTR_REPEAT_NEXT: WramWord = WramWord {
    name: "JOYPAD_CTR_REPEAT_NEXT",
    offset: 0x0089,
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

pub const VRAM_WRITE_QUEUE_TAIL: WramWord = WramWord {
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

pub const NEXT_GAMEPLAY_COLOUR_MATH: [WramByte; 2] = [
    WramByte {
        name: "NEXT_GAMEPLAY_CGWSEL",
        offset: 0x006E,
    },
    WramByte {
        name: "NEXT_GAMEPLAY_CGADSUB",
        offset: 0x0071,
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
pub const SAMUS_HAS_MOMENTUM_FLAG: WramWord = WramWord {
    name: "SAMUS_HAS_MOMENTUM_FLAG",
    offset: 0x0B3C,
};
pub const SAMUS_X_EXTRA_RUN_SPEED: WramWord = WramWord {
    name: "SAMUS_X_EXTRA_RUN_SPEED",
    offset: 0x0B42,
};
pub const SAMUS_X_EXTRA_RUN_SUBSPEED: WramWord = WramWord {
    name: "SAMUS_X_EXTRA_RUN_SUBSPEED",
    offset: 0x0B44,
};
pub const SAMUS_X_BASE_SPEED: WramWord = WramWord {
    name: "SAMUS_X_BASE_SPEED",
    offset: 0x0B46,
};
pub const SAMUS_X_BASE_SUBSPEED: WramWord = WramWord {
    name: "SAMUS_X_BASE_SUBSPEED",
    offset: 0x0B48,
};
pub const SAMUS_X_ACCEL_MODE: WramWord = WramWord {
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
pub const SAMUS_PREV_POSE_X_DIR: WramByte = WramByte {
    name: "SAMUS_PREV_POSE_X_DIR",
    offset: 0x0A22,
};
pub const SAMUS_PREV_MOVEMENT_TYPE2: WramByte = WramByte {
    name: "SAMUS_PREV_MOVEMENT_TYPE2",
    offset: 0x0A23,
};
pub const SAMUS_LAST_DIFFERENT_POSE: WramWord = WramWord {
    name: "SAMUS_LAST_DIFFERENT_POSE",
    offset: 0x0A24,
};
pub const SAMUS_LAST_DIFFERENT_POSE_X_DIR: WramByte = WramByte {
    name: "SAMUS_LAST_DIFFERENT_POSE_X_DIR",
    offset: 0x0A26,
};
pub const SAMUS_LAST_DIFFERENT_POSE_MOVEMENT_TYPE: WramByte = WramByte {
    name: "SAMUS_LAST_DIFFERENT_POSE_MOVEMENT_TYPE",
    offset: 0x0A27,
};

pub const SAMUS_ANIM_FRAME_TIMER: WramWord = WramWord {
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
pub const SAMUS_JUMP_HELD_FRAMES: WramWord = WramWord {
    name: "SAMUS_JUMP_HELD_FRAMES",
    offset: 0x0AF4,
};
pub const SAMUS_POSE_INPUT_HANDLER: WramWord = WramWord {
    name: "SAMUS_POSE_INPUT_HANDLER",
    offset: 0x0A60,
};
pub const NMI_COPY_SAMUS_HALVES: WramWord = WramWord {
    name: "NMI_COPY_SAMUS_HALVES",
    offset: 0x071D,
};
pub const NMI_COPY_SAMUS_TOP_HALF_SRC: WramWord = WramWord {
    name: "NMI_COPY_SAMUS_TOP_HALF_SRC",
    offset: 0x071F,
};
pub const NMI_COPY_SAMUS_BOTTOM_HALF_SRC: WramWord = WramWord {
    name: "NMI_COPY_SAMUS_BOTTOM_HALF_SRC",
    offset: 0x0721,
};
pub const SAMUS_DRAW_HANDLER: WramWord = WramWord {
    name: "SAMUS_DRAW_HANDLER",
    offset: 0x0A5C,
};
pub const SAMUS_VISOR_PALETTE_TIMER_INDEX: WramWord = WramWord {
    name: "SAMUS_VISOR_PALETTE_TIMER_INDEX",
    offset: 0x0A72,
};
pub const FX_LAYER_BLENDING_CONFIG_A: WramWord = WramWord {
    name: "FX_LAYER_BLENDING_CONFIG_A",
    offset: 0x1982,
};
pub const ENEMY_GFX_DRAWN_HOOK: WramWord = WramWord {
    name: "enemy_gfx_drawn_hook",
    offset: 0x178C,
};
pub const ENEMY_GFX_DRAWN_HOOK_BANK: WramByte = WramByte {
    name: "enemy_gfx_drawn_hook",
    offset: 0x178E,
};
pub const ENEMY_PALETTE_CYCLE_PALETTE: WramWord = WramWord {
    name: "VARIABLES_FOR_ENEMY_GRAPHICS_DRAWN_HOOK[0]",
    offset: 0x1794,
};
pub const ENEMY_PALETTE_CYCLE_SET: WramWord = WramWord {
    name: "VARIABLES_FOR_ENEMY_GRAPHICS_DRAWN_HOOK[1]",
    offset: 0x1796,
};
pub const ENEMY_PALETTE_CYCLE_TIMER: WramWord = WramWord {
    name: "VARIABLES_FOR_ENEMY_GRAPHICS_DRAWN_HOOK[2]",
    offset: 0x1798,
};

pub const NMI_FRAME_COUNTER_BYTE: WramByte = WramByte {
    name: "NMI_FRAME_COUNTER_BYTE",
    offset: 0x05B5,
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
pub const SAMUS_AUTO_CANCEL_HUD_ITEM_INDEX: WramWord = WramWord {
    name: "SAMUS_AUTO_CANCEL_HUD_ITEM_INDEX",
    offset: 0x0A04,
};
pub const SAMUS_PREV_HEALTH: WramWord = WramWord {
    name: "SAMUS_PREV_HEALTH",
    offset: 0x0A06,
};
pub const SAMUS_PREV_MISSILES: WramWord = WramWord {
    name: "SAMUS_PREV_MISSILES",
    offset: 0x0A08,
};
pub const SAMUS_PREV_SUPER_MISSILES: WramWord = WramWord {
    name: "SAMUS_PREV_SUPER_MISSILES",
    offset: 0x0A0A,
};
pub const SAMUS_PREV_POWER_BOMBS: WramWord = WramWord {
    name: "SAMUS_PREV_POWER_BOMBS",
    offset: 0x0A0C,
};
pub const SAMUS_PREV_HUD_ITEM_INDEX: WramWord = WramWord {
    name: "SAMUS_PREV_HUD_ITEM_INDEX",
    offset: 0x0A0E,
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
pub const ROOM_X_COORDINATE_ON_MAP: WramWord = WramWord {
    name: "ROOM_X_COORDINATE_ON_MAP",
    offset: 0x07A1,
};
pub const ROOM_Y_COORDINATE_ON_MAP: WramWord = WramWord {
    name: "ROOM_Y_COORDINATE_ON_MAP",
    offset: 0x07A3,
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
pub struct SlotField {
    pub name: &'static str,
    pub offset: u16,
}

impl WramTable {
    pub fn word(self, field: SlotField, slot: u16) -> Result<WramWord, DecodeError> {
        slot.checked_mul(self.stride)
            .and_then(|start| start.checked_add(self.offset))
            .and_then(|start| start.checked_add(field.offset))
            .map(|offset| WramWord {
                name: field.name,
                offset,
            })
            .ok_or(DecodeError::WramTooShort { source: field.name })
    }
}

pub const ENEMY_DATA: WramTable = WramTable {
    name: "enemy_data",
    offset: 0x0F78,
    stride: 0x40,
};

const fn enemy(name: &'static str, offset: u16) -> SlotField {
    SlotField { name, offset }
}

pub const ENEMY_SPECIES: SlotField = enemy("enemy_ptr", 0x00);
pub const ENEMY_X_POS: SlotField = enemy("x_pos", 0x02);
pub const ENEMY_X_SUBPOS: SlotField = enemy("x_subpos", 0x04);
pub const ENEMY_Y_POS: SlotField = enemy("y_pos", 0x06);
pub const ENEMY_Y_SUBPOS: SlotField = enemy("y_subpos", 0x08);
pub const ENEMY_X_RADIUS: SlotField = enemy("x_width", 0x0A);
pub const ENEMY_Y_RADIUS: SlotField = enemy("y_height", 0x0C);
pub const ENEMY_PROPERTIES: SlotField = enemy("properties", 0x0E);
pub const ENEMY_EXTRA_PROPERTIES: SlotField = enemy("extra_properties", 0x10);
pub const ENEMY_AI_HANDLER_BITS: SlotField = enemy("ai_handler_bits", 0x12);
pub const ENEMY_HEALTH: SlotField = enemy("health", 0x14);
pub const ENEMY_SPRITEMAP: SlotField = enemy("spritemap_pointer", 0x16);
pub const ENEMY_TIMER: SlotField = enemy("timer", 0x18);
pub const ENEMY_INSTRUCTION: SlotField = enemy("current_instruction", 0x1A);
pub const ENEMY_INSTRUCTION_TIMER: SlotField = enemy("instruction_timer", 0x1C);
pub const ENEMY_PALETTE_INDEX: SlotField = enemy("palette_index", 0x1E);
pub const ENEMY_VRAM_TILES_INDEX: SlotField = enemy("vram_tiles_index", 0x20);
pub const ENEMY_LAYER: SlotField = enemy("layer", 0x22);
pub const ENEMY_FLASH_TIMER: SlotField = enemy("flash_timer", 0x24);
pub const ENEMY_FROZEN_TIMER: SlotField = enemy("frozen_timer", 0x26);
pub const ENEMY_INVINCIBILITY_TIMER: SlotField = enemy("invincibility_timer", 0x28);
pub const ENEMY_SHAKE_TIMER: SlotField = enemy("shake_timer", 0x2A);
pub const ENEMY_FRAME_COUNTER: SlotField = enemy("frame_counter", 0x2C);
pub const ENEMY_BANK: SlotField = enemy("bank", 0x2E);
pub const ENEMY_AI_VARIABLES: [SlotField; 6] = [
    enemy("var_a", 0x30),
    enemy("var_b", 0x32),
    enemy("var_c", 0x34),
    enemy("var_d", 0x36),
    enemy("var_e", 0x38),
    enemy("var_f", 0x3A),
];
pub const ENEMY_PARAMETER_1: SlotField = enemy("parameter_1", 0x3C);
pub const ENEMY_PARAMETER_2: SlotField = enemy("parameter_2", 0x3E);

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
            .ok_or(DecodeError::WramTooShort { source: self.name })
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
pub const PLM_INSTR_LIST_PTRS: WramArray = WramArray {
    name: "PLM_INSTR_LIST_PTRS",
    offset: 0x1D27,
};
pub const PLM_ROOM_ARGUMENTS: WramArray = WramArray {
    name: "PLM_ROOM_ARGUMENTS",
    offset: 0x1DC7,
};
pub const PLM_VARIABLE: WramArray = WramArray {
    name: "PLM_VARIABLE",
    offset: 0x1E17,
};
pub const PLM_ITEM_GFX_SLOT: WramArray = WramArray {
    name: "PLM_ITEM_GFX_SLOT",
    offset: 0xDF0C,
};
pub const PLM_INSTRUCTION_TIMER: WramArray = WramArray {
    name: "PLM_INSTRUCTION_TIMER",
    offset: 0xDE1C,
};

pub const ATMOSPHERIC_GFX_FRAME_AND_TYPE: WramArray = WramArray {
    name: "ATMOSPHERIC_GFX_FRAME_AND_TYPE",
    offset: 0x0AEC,
};
pub const ATMOSPHERIC_GFX_ANIM_TIMER: WramArray = WramArray {
    name: "ATMOSPHERIC_GFX_ANIM_TIMER",
    offset: 0x0AD4,
};
pub const ATMOSPHERIC_GFX_X_POS: WramArray = WramArray {
    name: "ATMOSPHERIC_GFX_X_POS",
    offset: 0x0ADC,
};
pub const ATMOSPHERIC_GFX_Y_POS: WramArray = WramArray {
    name: "ATMOSPHERIC_GFX_Y_POS",
    offset: 0x0AE4,
};

pub const MESSAGE_BOX_TILEMAP_BACKUP: WramBlock = WramBlock {
    name: "MESSAGE_BOX_TILEMAP_BACKUP",
    offset: 0x4100,
    len: 0x0700,
};
pub const MESSAGE_BOX_SAVED_BG3SC: WramByte = WramByte {
    name: "MESSAGE_BOX_SAVED_BG3SC",
    offset: 0x33EB,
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
    pub direction: player::movement::Direction,
    pub whole: WramWord,
    pub fraction: WramWord,
}

pub const SAMUS_DIRECTIONAL_TRAVEL: [DirectionalTravelWords; 4] = [
    DirectionalTravelWords {
        direction: player::movement::Direction::Left,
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
        direction: player::movement::Direction::Right,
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
        direction: player::movement::Direction::Up,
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
        direction: player::movement::Direction::Down,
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

pub const DOOR_VRAM_UPDATE_DEST: WramWord = WramWord {
    name: "DOOR_VRAM_UPDATE_DEST",
    offset: 0x05BE,
};

pub const DOOR_VRAM_UPDATE_SIZE: WramWord = WramWord {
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
