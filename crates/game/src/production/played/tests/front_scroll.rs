use super::{
    Content, Doors, Frame, Pair, PictureSinks, Progress, RoomDisplay, RoomSnapshot, RoomTurnFrame,
    RoomVideo, Rules, ViewPosition, clock, content, hud_frame, inputs, passing, quiet_snapshot,
    rules, state, with_doors,
};
use crate::production::played::{FrontScrollSink, RidleyBodySink, ShaftPictureSink};
use crate::production::{RoomAdmission, RoomCut, SceneFrame, SceneOutputs};
use render::level_lines::{BackgroundPicture, FrontLine};
use rooms::doors::{BeforeSlideFrames, Phase};

const SKIP: PictureSinks = PictureSinks {
    display: RoomDisplay::Discard,
    front_scroll: FrontScrollSink::Discard,
    shaft: ShaftPictureSink::Discard,
    ridley_body: RidleyBodySink::Discard,
};

#[derive(Clone, Copy)]
struct Previous {
    offset: i16,
    pictures: PictureSinks,
}

impl Previous {
    fn before_departure(self, content: &Content, rules: &Rules) -> RoomSnapshot {
        let mut room = state(Vec::new());
        let view = ViewPosition(room.camera.position());
        let mut video = RoomVideo::default();
        let mut progress = Progress::default();
        let mut work = RoomTurnFrame {
            room_video: &mut video,
            clock: &mut clock(),
            progress: &mut progress,
            turn: Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing(),
                hud: hud_frame(),
            },
            content,
            rules,
            sinks: self.pictures,
        };
        room.prepare_play_picture(
            &mut work,
            view,
            Pair {
                x: self.offset,
                y: 0,
            },
        );
        let ready = with_doors(room, departing(content));
        quiet_snapshot(&ready, &video, &progress)
    }
}

fn departing(content: &Content) -> Doors {
    let door = rooms::doors::Door {
        doorway: types::DoorwayId(0),
        items_dark: rooms::doors::ItemVisibility::Visible,
    };
    Doors::Passing(rooms::doors::Passage {
        arrival: Some(
            crate::production::room_loading::arrival(&content.rooms.world, door.doorway).unwrap(),
        ),
        phase: Phase::BeforeTheSlide(BeforeSlideFrames::HIGHEST),
        ..rooms::doors::Passage::through(door)
    })
}

#[derive(Clone, Copy)]
enum Resume {
    Live,
    FromSave,
}

struct Step {
    snapshot: RoomSnapshot,
    turn: Turn,
}

struct Passage {
    admission: RoomAdmission,
    resume: Resume,
}

#[derive(Debug, PartialEq, Eq)]
struct Turn {
    room: Box<super::State>,
    picture: BackgroundPicture,
    lines: Vec<FrontLine>,
}

impl Passage {
    fn input(&self, before: &RoomSnapshot) -> RoomSnapshot {
        if matches!(self.resume, Resume::FromSave) {
            self.admission
                .restore(&self.admission.save(before).unwrap())
                .unwrap()
        } else {
            before.clone()
        }
    }

    fn advance(&self, mut before: RoomSnapshot, pictures: PictureSinks) -> Step {
        let input = self.input(&before);
        let mut game = self.admission.admit(input).unwrap();
        let cut = RoomCut {
            frame: Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing(),
                hud: hud_frame(),
            },
            pictures,
            language: None,
        };
        let output = game.advance(SceneFrame::Played(cut).into()).unwrap();
        let report = output
            .scene
            .and_then(SceneOutputs::played)
            .unwrap()
            .room
            .doors;
        let after = RoomAdmission::into_room(game).unwrap();
        let plan = before
            .room
            .passage_cut(&report, after.room.camera.position());
        let lines = before.video.picture.step(&plan).front_lines;
        assert_eq!(before.video.picture, after.video.picture);
        assert_eq!(before.room.exposure, after.room.exposure);
        let turn = Turn {
            room: Box::new(after.room.clone()),
            picture: after.video.picture,
            lines,
        };
        Step {
            snapshot: after,
            turn,
        }
    }
}

fn slide(previous: Previous, departure: PictureSinks, resume: Resume) -> [Turn; 2] {
    let content = content();
    let rules = rules();
    let start = previous.before_departure(&content, &rules);
    let passage = Passage {
        admission: RoomAdmission::new(content, rules).unwrap(),
        resume,
    };
    let Step {
        snapshot: middle,
        turn: first,
    } = passage.advance(start, departure);
    let Step {
        snapshot: end,
        turn: second,
    } = passage.advance(middle, PictureSinks::ENCODE);
    assert_eq!(first.lines.len(), 1);
    assert_eq!(
        first.picture.alignment.0.x.0,
        256_u16.wrapping_add_signed(previous.offset)
    );
    assert_eq!(second.picture.alignment, first.picture.alignment);
    assert_eq!(
        second.picture.prepared_front.x.0,
        4_u16.wrapping_add_signed(previous.offset)
    );
    assert_eq!(
        end.video.video.batch.registers.scroll[0].pixels(),
        second.picture.prepared_front
    );
    [first, second]
}

#[test]
fn departure_keeps_shaken_scroll_and_lines_across_skips_and_restore() {
    for offset in [0, 2] {
        compare_presentations(offset);
    }
}

fn compare_presentations(offset: i16) {
    let encode = PictureSinks::ENCODE;
    let baseline = slide(
        Previous {
            offset,
            pictures: encode,
        },
        encode,
        Resume::Live,
    );
    for resume in [Resume::Live, Resume::FromSave] {
        for [pictures, departure] in [
            [encode, encode],
            [SKIP, encode],
            [encode, SKIP],
            [SKIP, SKIP],
        ] {
            assert_eq!(
                slide(Previous { offset, pictures }, departure, resume),
                baseline
            );
        }
    }
}
