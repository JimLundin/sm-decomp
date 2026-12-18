use super::passage::{Room, Timing};
use crate::exact::encode::tiles::{ExposureTarget, commit_exposures, expose};
use crate::production::played::{FrontScrollSink, room_video::RoomVideo};
use crate::state::video::Scroll;
use camera::ViewPosition;
use data::assets::art::BlockLook;
use data::assets::tilesets::Tilesets;
use data::level::Tile;
use render::level_lines::{
    BackPreparation, FrontDeparture, FrontPicture, LevelLine, LineAxis, PassagePicture, PictureCut,
    PlacedLine,
};
use rooms::doors::{EscapeContext, Exports, PassagePublication};
use types::{Cell, Pair, Parts, Position};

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
        room_video: &mut RoomVideo,
        content: &super::Content,
        (exports, timing, front_scroll): (&Exports, Timing, FrontScrollSink),
    ) {
        let Exports { scene, report, .. } = exports;
        let prior_front_scroll = room_video.video.batch.registers.scroll[0].pixels();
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
        self.prepare_room_picture(room_video, content, cut, latch);
        if report.layer_2.is_some() {
            commit_exposures(&mut room_video.video);
        }
        Self::prepare_front_scroll(
            room_video,
            scene.camera,
            effects::quake::NO_OFFSET,
            front_scroll,
        );
        self.camera = self.camera.passed(ViewPosition(scene.camera), scene.seen);
    }

    pub(super) fn prepare_play_picture(
        &mut self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        (view, shake, front_scroll): (ViewPosition, effects::quake::Offset, FrontScrollSink),
    ) {
        let lines = self.exposure.play(view);
        let cut = PictureCut {
            lines,
            ..self.ordinary_picture_cut()
        };
        self.prepare_room_picture(room_video, content, cut, PassagePublication::Held);
        Self::prepare_front_scroll(room_video, view.0, shake, front_scroll);
    }

    pub(super) fn prepare_ordinary_back_scroll(
        &self,
        room_video: &mut RoomVideo,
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
        let update = room_video.picture.step(&cut);
        room_video.back_scroll(update.back, publication);
    }

    fn prepare_room_picture(
        &self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        cut: PictureCut,
        publication: PassagePublication,
    ) {
        let update = room_video.picture.step(&cut);
        let sources = cut.lines.into_iter().flat_map(|offer| offer.lines);
        for (line, placed) in sources.zip(update.front_lines) {
            self.expose_bg1(room_video, content, line, placed);
        }
        room_video.back_scroll(update.back, publication);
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

    fn prepare_front_scroll(
        room_video: &mut RoomVideo,
        view: Position,
        shake: Pair<i16>,
        sink: FrontScrollSink,
    ) {
        let offset = room_video.picture.alignment.0;
        sink.write(
            &mut room_video.video.batch.registers,
            Scroll {
                x: (view.x.pixel() + offset.x).0.wrapping_add_signed(shake.x),
                y: (view.y.pixel() + offset.y).0.wrapping_add_signed(shake.y),
            },
        );
    }

    fn expose_bg1(
        &self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        line: LevelLine,
        placed: PlacedLine,
    ) {
        let room = &self.passage.room;
        let level = Cell {
            x: line.first_block.x.cast_unsigned(),
            y: line.first_block.y.cast_unsigned(),
        };
        let Some(looks) = line_looks(room, &content.rooms.tilesets, line.axis, level) else {
            return;
        };
        expose(
            &mut room_video.video.batch.level,
            ExposureTarget::Front,
            placed,
            looks,
        );
    }
}

fn line_looks(
    room: &Room,
    tilesets: &Tilesets,
    line: LineAxis,
    start: Cell,
) -> Option<Vec<BlockLook>> {
    let tileset = room.tileset?;
    let cells = &room.blocks.cells;
    let width = usize::from(cells.width());
    let first = usize::from(start.y)
        .wrapping_mul(width)
        .wrapping_add(usize::from(start.x));
    let stride = match line {
        LineAxis::Column => width,
        LineAxis::Row => 1,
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
