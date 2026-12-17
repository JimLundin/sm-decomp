use super::passage::Room;
use crate::exact::tilemap::{commit_exposures, expose};
use crate::intent::{BlockLine, BlockLook, LayerExposure, LevelLayer};
use crate::state::render::BlockPoint;
use crate::state::video::{Scroll, VramWord};
use data::assets::tilesets::Tilesets;
use data::level::Tile;
use rooms::doors::{Doors, Passage, Phase, Scene, WorkFrames};
use types::{Pair, Parts, Position};

const BLOCK_PIXEL_SHIFT: u32 = 4;

impl super::State {
    pub(super) fn apply_passage_view(
        &mut self,
        content: &super::Content,
        scene: &Scene,
        step: Option<Position>,
    ) {
        if let Some(step) = step {
            self.prepare_passage_bg1(content, scene.camera, step);
            commit_exposures(&mut self.room_video.video);
        }
        self.camera = self
            .camera
            .passed(camera::ViewPosition(scene.camera), scene.seen);
    }

    fn prepare_passage_bg1(&mut self, content: &super::Content, view: Position, step: Position) {
        let before = self.camera.position();
        let setting_off = matches!(
            self.passage.doors,
            Doors::Passing(Passage {
                phase: Phase::BeforeTheSlide(_),
                ..
            })
        );
        if setting_off && step.x.0 != 0 {
            self.start_horizontal_bg1(content, view, step);
        } else if view.x == before.x + step.x && view.y == before.y + step.y {
            self.prepare_bg1(content, view);
        }
    }

    fn start_horizontal_bg1(&mut self, content: &super::Content, view: Position, step: Position) {
        let before = self.camera.position();
        let starting = Pair {
            x: view.x - step.x,
            y: view.y - step.y,
        };
        if step.x.negative()
            && self.station.stage == actors::ceres::Stage::Escape
            && self.passage.held() == Some(data::assets::world::doorways::FALLING_TILE_TO_ELEVATOR)
        {
            self.room_video.start_shaft_bg2_scroll(starting);
        }
        let offset = &mut self.room_video.bg1_offset;
        offset.x = offset
            .x
            .wrapping_add(before.x.pixel().0.wrapping_sub(starting.x.pixel().0));
        offset.y = offset
            .y
            .wrapping_add(before.y.pixel().0.wrapping_sub(starting.y.pixel().0));
        let layer = block_at(view, Scroll::default());
        let background = block_at(view, *offset);
        self.expose_bg1(
            content,
            edge(BlockLine::Column, layer, background, step.x.0.cast_signed()),
        );
    }

    pub(super) fn prepare_bg1(&mut self, content: &super::Content, view: Position) {
        let before = block_at(self.camera.position(), Scroll::default());
        let layer = block_at(view, Scroll::default());
        let background = block_at(view, self.room_video.bg1_offset);
        let motions = [
            (
                BlockLine::Column,
                layer.x.wrapping_sub(before.x).cast_signed(),
            ),
            (BlockLine::Row, layer.y.wrapping_sub(before.y).cast_signed()),
        ];
        for (line, motion) in motions.into_iter().filter(|&(_, motion)| motion != 0) {
            self.expose_bg1(content, edge(line, layer, background, i32::from(motion)));
        }
    }

    fn expose_bg1(&mut self, content: &super::Content, exposure: LayerExposure) {
        let room = &self.passage.room;
        if room.entry.view.affine() && !self.shows_the_old_mode() {
            return;
        }
        let Some(looks) = line_looks(room, &content.rooms.tilesets, exposure.line, exposure.level)
        else {
            return;
        };
        expose(
            &mut self.room_video.video.batch.level,
            &exposure,
            VramWord::default(),
            looks,
        );
    }

    const fn shows_the_old_mode(&self) -> bool {
        matches!(
            self.passage.doors,
            Doors::Passing(Passage {
                phase: Phase::BeforeTheSlide(_)
                    | Phase::Arriving {
                        n: WorkFrames::LOWEST,
                        ..
                    },
                ..
            })
        )
    }
}

fn block_at(view: Position, offset: Scroll) -> BlockPoint {
    let block = |pixel: u16, offset: u16| {
        (pixel.wrapping_add(offset).cast_signed() >> BLOCK_PIXEL_SHIFT).cast_unsigned()
    };
    BlockPoint {
        x: block(view.x.pixel().0, offset.x),
        y: block(view.y.pixel().0, offset.y),
    }
}

fn edge(line: BlockLine, level: BlockPoint, background: BlockPoint, motion: i32) -> LayerExposure {
    let [back, forward] = match line {
        BlockLine::Column => [0u16, 16],
        BlockLine::Row => [1, 15],
    };
    let ahead = if motion < 0 { back } else { forward };
    let shift = |mut at: BlockPoint| {
        let coordinate = match line {
            BlockLine::Column => &mut at.x,
            BlockLine::Row => &mut at.y,
        };
        *coordinate = coordinate.wrapping_add(ahead);
        at
    };
    LayerExposure {
        layer: LevelLayer::One,
        line,
        level: shift(level),
        background: shift(background),
    }
}

fn line_looks(
    room: &Room,
    tilesets: &Tilesets,
    line: BlockLine,
    start: BlockPoint,
) -> Option<Vec<BlockLook>> {
    let tileset = room.tileset?;
    let cells = &room.blocks.cells;
    let width = usize::from(cells.width());
    let first = usize::from(start.y)
        .wrapping_mul(width)
        .wrapping_add(usize::from(start.x));
    let stride = match line {
        BlockLine::Column => width,
        BlockLine::Row => 1,
    };
    (0..usize::from(line.blocks()))
        .map(|offset| {
            let index = first.wrapping_add(offset.wrapping_mul(stride));
            let tile = data::level::cell::tile(cells.cells().get(index)?.look);
            let look = tilesets.block(tileset, tile.number.0)?;
            Some(oriented(tile, look))
        })
        .collect()
}

fn oriented(tile: Tile, look: BlockLook) -> BlockLook {
    let [mut tl, mut tr, mut bl, mut br] = look.cells().map(|mut cell| {
        cell.flip_x = cell.flip_x.combined(tile.x_flip);
        cell.flip_y = cell.flip_y.combined(tile.y_flip);
        cell
    });
    if tile.x_flip.reversed() {
        core::mem::swap(&mut tl, &mut tr);
        core::mem::swap(&mut bl, &mut br);
    }
    if tile.y_flip.reversed() {
        core::mem::swap(&mut tl, &mut bl);
        core::mem::swap(&mut tr, &mut br);
    }
    BlockLook::from_cells([tl, tr, bl, br])
}
