use super::passage::{Room, Timing};
use crate::exact::encode::tiles::{ExposureTarget, commit_exposures, expose};
use crate::production::played::{FrontScrollSink, PictureSinks, room_video::RoomVideo};
use camera::ViewPosition;
use data::assets::art::BlockLook;
use data::assets::tilesets::Tilesets;
use data::level::Tile;
use render::level_lines::{
    BackPreparation, BackScroll, FrontDeparture, FrontLine, FrontPicture, FrontPreparation,
    LineAxis, PassagePicture, PictureCut, PictureRequest,
};
use rooms::doors::{EscapeContext, Exports, PassagePublication};
use types::Cell;

pub(super) struct PassageView<'a> {
    pub exports: &'a Exports,
    pub timing: Timing,
    pub sinks: PictureSinks,
}

struct RoomPicture {
    request: PictureRequest,
    back_publication: PassagePublication,
    front_scroll: FrontScrollSink,
    slide_step: Option<types::Position>,
}

impl super::State {
    pub(super) fn escape_picture_context(&self) -> EscapeContext {
        if self.station.stage == actors::population::stage::Stage::Escape {
            EscapeContext::Escaping
        } else {
            EscapeContext::NoEscape
        }
    }

    pub(super) fn apply_passage_view(
        &mut self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        PassageView {
            exports,
            timing,
            sinks,
        }: PassageView<'_>,
    ) {
        let Exports { scene, report, .. } = exports;
        let cut = self.passage_cut(report, scene.camera);
        self.camera = self.camera.passed(ViewPosition(scene.camera), scene.seen);
        let picture = RoomPicture {
            request: room_video.picture.step(&cut),
            back_publication: if report.back.is_some() {
                timing.shaft_slide_latch
            } else {
                timing.publishes
            },
            front_scroll: sinks.front_scroll,
            slide_step: report.layer_2,
        };
        sinks
            .display
            .stage(|| self.encode_room_picture(room_video, content, picture));
    }

    pub(super) fn passage_cut(
        &mut self,
        report: &rooms::doors::Report,
        view: types::Position,
    ) -> PictureCut {
        PictureCut {
            form: self.front_picture(),
            passage: report.picture,
            departure: report
                .aligned_start
                .map(|aligned_start| FrontDeparture { aligned_start }),
            front: Some(FrontPreparation {
                view,
                shake: effects::quake::NO_OFFSET,
            }),
            lines: self.exposure.passage(report.exposure),
            shaft_departure: report.shaft_departure,
            back: report.back,
        }
    }

    pub(super) fn prepare_play_picture(
        &mut self,
        work: &mut super::frame::RoomTurnFrame<'_>,
        view: ViewPosition,
        shake: effects::quake::Offset,
    ) {
        let cut = PictureCut {
            front: Some(FrontPreparation {
                view: view.0,
                shake,
            }),
            lines: self.exposure.play(view),
            ..self.ordinary_picture_cut()
        };
        let picture = RoomPicture {
            request: work.room_video.picture.step(&cut),
            back_publication: PassagePublication::Held,
            front_scroll: work.sinks.front_scroll,
            slide_step: None,
        };
        work.sinks
            .display
            .stage(|| self.encode_room_picture(work.room_video, work.content, picture));
    }

    pub(super) fn prepare_back_scroll(
        &self,
        room_video: &mut RoomVideo,
        quake: Option<effects::quake::Effects>,
    ) -> BackScroll {
        let cut = PictureCut {
            back: quake.map(|effects| BackPreparation::Ordinary {
                view: self.camera.position(),
                shake: effects.back,
            }),
            ..self.ordinary_picture_cut()
        };
        room_video.picture.step(&cut).back
    }

    fn encode_room_picture(
        &self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        picture: RoomPicture,
    ) {
        for line in picture.request.front_lines {
            self.expose_bg1(room_video, content, line);
        }
        room_video.back_scroll(picture.request.back, picture.back_publication);
        if picture.slide_step.is_some() {
            commit_exposures(&mut room_video.video);
        }
        picture
            .front_scroll
            .prepare(&mut room_video.video, room_video.picture.prepared_front);
    }

    const fn ordinary_picture_cut(&self) -> PictureCut {
        PictureCut {
            form: self.front_picture(),
            passage: PassagePicture::FollowsDestination,
            departure: None,
            front: None,
            lines: None,
            shaft_departure: None,
            back: None,
        }
    }

    const fn front_picture(&self) -> FrontPicture {
        if self.passage.room.entry.view.is_affine() {
            FrontPicture::Turning
        } else {
            FrontPicture::Tiled
        }
    }

    fn expose_bg1(
        &self,
        room_video: &mut RoomVideo,
        content: &super::Content,
        FrontLine {
            source,
            destination,
        }: FrontLine,
    ) {
        let room = &self.passage.room;
        let level = Cell {
            x: source.x.cast_unsigned(),
            y: source.y.cast_unsigned(),
        };
        if let Some(looks) = line_looks(room, &content.rooms.tilesets, destination.axis, level) {
            expose(
                &mut room_video.video.batch.level,
                ExposureTarget::Front,
                destination,
                looks,
            );
        }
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
        .strict_mul(width)
        .strict_add(usize::from(start.x));
    let stride = match line {
        LineAxis::Column => width,
        LineAxis::Row => 1,
    };
    (0..usize::from(line.blocks()))
        .map(|offset| first.strict_add(offset.strict_mul(stride)))
        .map(|index| block_look(room, tilesets, tileset, index))
        .collect()
}

fn block_look(
    room: &Room,
    tilesets: &Tilesets,
    tileset: rooms::loader::TilesetId,
    index: usize,
) -> Option<BlockLook> {
    let tile = data::level::cell::tile(room.blocks.cells.cells().get(index)?.look);
    let data::level::TileNumber(number) = tile.number;
    let look = tilesets.block(tileset, number)?;
    Some(oriented(tile, look))
}

fn oriented(tile: Tile, look: BlockLook) -> BlockLook {
    let [mut tl, mut tr, mut bl, mut br] = look.cells().map(|cell| data::assets::art::Cell {
        flip_x: cell.flip_x.combined(tile.x_flip),
        flip_y: cell.flip_y.combined(tile.y_flip),
        ..cell
    });
    if tile.x_flip.is_reversed() {
        core::mem::swap(&mut tl, &mut tr);
        core::mem::swap(&mut bl, &mut br);
    }
    if tile.y_flip.is_reversed() {
        core::mem::swap(&mut tl, &mut bl);
        core::mem::swap(&mut tr, &mut br);
    }
    BlockLook::from_cells([tl, tr, bl, br])
}
