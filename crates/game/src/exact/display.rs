//! The game's video as the portable display records (D16) the line compositor reads.
//!
//! The frame starts with the registers as the HUD interrupt leaves them above the playfield,
//! and the interrupt's hand-over to the playfield below the HUD is the frame's line writes.
//! HDMA tables are not yet encoded, so a room's raster effects are missing from the picture.

use data::video::{DisplayFrame, Line, LineWrite, PpuRegisters, VideoMemory};

use crate::state::video::{BgMode, Registers, Video};

/// The B-bus ports the hand-over writes: BGMODE, BG3SC, TM, CGWSEL and CGADSUB.
const BGMODE: u8 = 0x05;
const BG3SC: u8 = 0x09;
const TM: u8 = 0x2c;
const CGWSEL: u8 = 0x30;
const CGADSUB: u8 = 0x31;
/// SETINI's overscan bit.
const OVERSCAN: u8 = 0x04;

/// What the HUD shows above the playfield and where the playfield starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    /// The playfield's registers, as the HUD interrupt finds them.
    pub playfield: Registers,
    /// The HUD's background mode.
    pub hud_mode: BgMode,
    /// The first line below the HUD.
    pub first: Line,
}

impl Video {
    /// The memories and the frame's display records as the picture reads them, with the HUD
    /// above the playfield as `split` says.
    #[must_use]
    pub fn display(&self, split: Split) -> (VideoMemory, DisplayFrame) {
        let mut memory = VideoMemory::default();
        for (word, &value) in memory.vram.iter_mut().zip(&self.memory.vram) {
            *word = value;
        }
        for (colour, value) in memory.cgram.iter_mut().zip(&self.memory.cgram) {
            *colour = value.0;
        }
        let oam = &self.memory.oam;
        let low = oam
            .low
            .iter()
            .flat_map(|entry| [entry.x, entry.y, entry.tile, entry.attributes]);
        for (byte, value) in memory.oam.iter_mut().zip(low.chain(oam.high)) {
            *byte = value;
        }
        let Split {
            playfield,
            hud_mode,
            first,
        } = split;
        let below = |port, value| LineWrite {
            line: first,
            beam_line: first.0,
            port,
            value,
        };
        let [_, _, bg3, _] = playfield.tilemaps;
        let mut hud = playfield.above_the_playfield();
        hud.mode = hud_mode;
        let frame = DisplayFrame {
            start: registers(hud),
            writes: vec![
                below(BGMODE, playfield.mode.0),
                below(BG3SC, bg3.0),
                below(TM, layer_bits(playfield.main_screen.bits)),
                below(CGWSEL, playfield.colour_math.select.0),
                below(CGADSUB, playfield.colour_math.layers.0),
            ],
            overscan: playfield.settings.0 & OVERSCAN != 0,
            even_frame: false,
        };
        (memory, frame)
    }
}

const fn layer_bits(bits: u32) -> u8 {
    bits.to_le_bytes()[0]
}

fn registers(registers: Registers) -> PpuRegisters {
    let Registers {
        forced_blank,
        brightness,
        objects,
        mode,
        mosaic,
        tilemaps,
        tile_bases: [bg12, bg34],
        scroll,
        mode7,
        windows,
        main_screen,
        sub_screen,
        main_window_mask,
        sub_window_mask,
        colour_math,
        settings,
    } = registers;
    let [aa, ab, ba, bb] = mode7.matrix;
    let [centre_x, centre_y] = mode7.centre;
    let [bg1, ..] = scroll;
    PpuRegisters {
        inidisp: (u8::from(forced_blank) << 7) | (brightness.0 & 15),
        obsel: objects.0,
        bgmode: mode.0,
        mosaic: mosaic.0,
        bg_sc: tilemaps.map(|base| base.0),
        bg12nba: bg12.0,
        bg34nba: bg34.0,
        bg_scroll: scroll.map(|layer| [layer.x, layer.y]),
        m7_scroll: [bg1.x, bg1.y],
        m7sel: mode7.select.0,
        m7: [aa, ab, ba, bb, centre_x, centre_y],
        window_select: windows.select.map(|select| select.0),
        window_positions: windows.edges,
        wbglog: windows.background_logic.0,
        wobjlog: windows.object_logic.0,
        screens: [main_screen, sub_screen, main_window_mask, sub_window_mask]
            .map(|layers| layer_bits(layers.bits)),
        cgwsel: colour_math.select.0,
        cgadsub: colour_math.layers.0,
        fixed_color: [
            colour_math.fixed.red,
            colour_math.fixed.green,
            colour_math.fixed.blue,
        ],
        setini: settings.0,
    }
}

#[cfg(test)]
mod tests {
    use super::Split;
    use crate::state::video::{
        BgMode, Brightness, ColourMathLayers, Layer, Layers, OamEntry, Video,
    };
    use data::video::Line;

    #[test]
    fn the_hud_shows_bg3_alone_until_the_playfield_takes_its_layers() {
        let mut video = Video::default();
        let mut playfield = Layers::default();
        playfield.insert(Layer::Bg1);
        playfield.insert(Layer::Objects);
        video.committed.main_screen = playfield;
        video.committed.mode = BgMode(9);
        video.committed.brightness = Brightness(15);
        video.committed.colour_math.layers = ColourMathLayers(0x24);
        let (_, frame) = video.display(Split {
            playfield: video.committed,
            hud_mode: BgMode(9),
            first: Line(32),
        });
        assert_eq!(frame.start.screens[0], 0x04);
        assert_eq!(frame.start.cgadsub, 0);
        assert_eq!((frame.start.bgmode, frame.start.inidisp), (9, 0x0f));
        let written = |port| {
            frame
                .writes
                .iter()
                .find(|write| write.port == port)
                .map(|write| (write.line.0, write.value))
        };
        assert_eq!(written(0x2c), Some((32, 0x11)));
        assert_eq!(written(0x31), Some((32, 0x24)));
    }

    #[test]
    fn oam_goes_out_as_the_low_table_then_the_high_table() {
        let mut video = Video::default();
        video.memory.oam.low[1] = OamEntry {
            x: 1,
            y: 2,
            tile: 3,
            attributes: 4,
        };
        video.memory.oam.high[0] = 0x55;
        let (memory, _) = video.display(Split {
            playfield: video.committed,
            hud_mode: BgMode(9),
            first: Line(32),
        });
        assert_eq!(memory.oam.get(4..8), Some(&[1, 2, 3, 4][..]));
        assert_eq!(memory.oam.get(512), Some(&0x55));
    }
}
