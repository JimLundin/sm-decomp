use super::passage::{Room, Timing};
use crate::exact::tilemap::{commit_exposures, expose};
use crate::intent::{BlockLine, BlockLook, LayerExposure, LevelLayer};
use crate::state::render::BlockPoint;
use crate::state::video::{Scroll, VramWord};
use camera::ViewPosition;
use data::assets::tilesets::Tilesets;
use data::level::Tile;
use render::level_lines::{
    BackPreparation, FrontDeparture, FrontPicture, LevelLine, PassagePicture, PictureCut,
    PlacedLine,
};
use rooms::doors::{EscapeContext, Exports, PassagePublication};
use types::{Pair, Parts, Position};

impl super::State {
    pub(super) fn escape_picture_context(&self) -> EscapeContext {
        if self.station.stage == actors::ceres::Stage::Escape {
            EscapeContext::Escaping
        } else {
            EscapeContext::NoEscape
        }
    }

    pub(super) fn apply_passage_view(
        &mut self,
        content: &super::Content,
        exports: &Exports,
        timing: Timing,
    ) {
        let Exports { scene, report, .. } = exports;
        let prior_front_scroll = self.room_video.video.batch.registers.scroll[0].pixels();
        let lines = self.exposure.passage(report.exposure);
        let cut = PictureCut {
            form: self.front_picture(),
            passage: report.picture,
            departure: report.aligned_start.map(|aligned_start| FrontDeparture {
                aligned_start,
                prior_front_scroll,
            }),
            lines,
            shaft_departure: report.shaft_departure,
            back: report.back,
        };
        let latch = if report.back.is_some() {
            timing.shaft_slide_latch
        } else {
            timing.publishes
        };
        self.prepare_room_picture(content, cut, latch);
        if report.layer_2.is_some() {
            commit_exposures(&mut self.room_video.video);
        }
        self.prepare_front_scroll(scene.camera, effects::quake::NO_OFFSET);
        self.camera = self.camera.passed(ViewPosition(scene.camera), scene.seen);
    }

    pub(super) fn prepare_play_picture(
        &mut self,
        content: &super::Content,
        view: ViewPosition,
        shake: effects::quake::Offset,
    ) {
        let lines = self.exposure.play(view);
        let cut = PictureCut {
            lines,
            ..self.ordinary_picture_cut()
        };
        self.prepare_room_picture(content, cut, PassagePublication::Held);
        self.prepare_front_scroll(view.0, shake);
    }

    pub(super) fn prepare_ordinary_back_scroll(
        &mut self,
        quake: Option<effects::quake::Effects>,
        publication: PassagePublication,
    ) {
        let cut = PictureCut {
            back: quake.map(|effects| BackPreparation::Ordinary {
                view: self.camera.position(),
                shake: effects.back,
            }),
            ..self.ordinary_picture_cut()
        };
        let update = self.room_video.picture.step(&cut);
        self.room_video.back_scroll(update.back, publication);
    }

    fn prepare_room_picture(
        &mut self,
        content: &super::Content,
        cut: PictureCut,
        publication: PassagePublication,
    ) {
        let update = self.room_video.picture.step(&cut);
        let sources = cut.lines.into_iter().flat_map(|offer| offer.lines);
        for (line, placed) in sources.zip(update.front_lines) {
            self.expose_bg1(content, line, placed);
        }
        self.room_video.back_scroll(update.back, publication);
    }

    const fn ordinary_picture_cut(&self) -> PictureCut {
        PictureCut {
            form: self.front_picture(),
            passage: PassagePicture::FollowsDestination,
            departure: None,
            lines: None,
            shaft_departure: None,
            back: None,
        }
    }

    const fn front_picture(&self) -> FrontPicture {
        if self.passage.room.entry.view.affine() {
            FrontPicture::Turning
        } else {
            FrontPicture::Tiled
        }
    }

    fn prepare_front_scroll(&mut self, view: Position, shake: Pair<i16>) {
        let offset = self.room_video.picture.alignment.0;
        self.room_video.video.batch.registers.scroll[0] = Scroll {
            x: (view.x.pixel() + offset.x).0.wrapping_add_signed(shake.x),
            y: (view.y.pixel() + offset.y).0.wrapping_add_signed(shake.y),
        };
    }

    fn expose_bg1(&mut self, content: &super::Content, line: LevelLine, placed: PlacedLine) {
        let room = &self.passage.room;
        let level = BlockPoint {
            x: line.first_block.x.cast_unsigned(),
            y: line.first_block.y.cast_unsigned(),
        };
        let Some(looks) = line_looks(room, &content.rooms.tilesets, line.axis, level) else {
            return;
        };
        expose(
            &mut self.room_video.video.batch.level,
            &LayerExposure {
                layer: LevelLayer::One,
                line: placed.axis,
                level,
                background: BlockPoint {
                    x: placed.first_block.x,
                    y: placed.first_block.y,
                },
            },
            VramWord::default(),
            looks,
        );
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
