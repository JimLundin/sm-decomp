#![cfg(test)]

use core::num::Wrapping;

use camera::{ExposureState, ExposureTurn, ViewPosition};
use render::level_lines::{
    BackPreparation, BackgroundPicture, FrontDeparture, FrontLine, FrontPicture, LineAxis,
    PassagePicture, PictureCut, PictureRequest, PlacedLine, ShaftDeparture,
};
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{
    Arrival, ColourGroup, ContentsProgress, Door, Doors, EscapeContext, EscapeRoute, FrameOfPlay,
    Inputs, ItemVisibility, Passage, Phase, Report, RoomMusic, Rules, Scene, WorkFrames,
};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::{DoorwayId, Heading, Pair, Side, fixed};

fn at(x: u16, y: u16) -> types::Position {
    Pair {
        x: fixed(Wrapping(x), 0),
        y: fixed(Wrapping(y), 0),
    }
}

fn setting_off() -> Doors {
    Doors::Passing(Passage {
        phase: Phase::BeforeTheSlide(WorkFrames::new(2).unwrap()),
        door: Door {
            doorway: DoorwayId(1),
            items_dark: ItemVisibility::Visible,
        },
        arrival: Some(Arrival {
            way: Heading::Left,
            view: Pair {
                x: Wrapping(0),
                y: Wrapping(512),
            },
            speed: None,
            spawn: None,
            escape_route: EscapeRoute::FallingTilesToElevator,
        }),
        slide_frames: 0,
        contents: ContentsProgress::BeforeSet,
        pending_music: Vec::new(),
        pending_draws: 0,
    })
}

fn departure_scene() -> Scene {
    Scene {
        her: at(0x80, 0x2A0),
        seen: Pair {
            x: Wrapping(0x80),
            y: Wrapping(0x2A0),
        },
        camera: at(0x400, 0x200),
        palettes: Palettes::BLACK,
    }
}

fn departure_cut(escape: EscapeContext) -> Report {
    let reply = MusicReply {
        waiting: MusicWaiting::Ready,
        set: None,
        track: MusicHeard::Silence,
    };
    let room_music = RoomMusic {
        set: None,
        track: None,
    };
    let inputs = Inputs {
        play: FrameOfPlay {
            reached: &[],
            door_cells: &[],
            here_dark: ItemVisibility::Visible,
        },
        turn_ready: rooms::doors::PassageWork::Ready,
        publishes: rooms::doors::PassagePublication::Publishes,
        sounds_sent: rooms::doors::PassageSounds::Sent,
        timer_running: rooms::doors::PassageTimer::Dormant,
        doorway: None,
        groups: [ColourGroup::Other; PALETTE_SLOTS],
        music_reply: &reply,
        room_music: &room_music,
        contents: ContentsProgress::BeforeSet,
        escape,
    };
    let (_, _, report) = setting_off()
        .step(departure_scene(), &inputs, &Rules::default())
        .into_parts()
        .unwrap();
    report
}

#[test]
fn the_escape_departure_toward_the_elevator_anchors_the_back_picture() {
    let report = departure_cut(EscapeContext::Escaping);
    let service = ViewPosition(at(252, 512));
    assert_eq!(
        report.exposure,
        ExposureTurn::Depart {
            service,
            travel: Side::Left,
        }
    );
    assert_eq!(report.picture, PassagePicture::KeepsOldFront);
    assert_eq!(report.aligned_start, Some(at(256, 512)));
    assert_eq!(
        report.shaft_departure,
        Some(ShaftDeparture {
            aligned_start: at(256, 512),
        })
    );
    assert_eq!(report.back, Some(BackPreparation::ShaftSlide(service.0)));
    check_anchored_back(&report);
}

fn check_anchored_back(report: &Report) {
    let mut exposure = ExposureState {
        serviced: Pair { x: 0, y: 0 },
    };
    let lines = exposure.passage(report.exposure);
    assert_eq!(exposure.serviced, Pair { x: 15, y: 32 });

    let mut picture = BackgroundPicture::fresh(Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    });
    let request = picture.step(&PictureCut {
        form: FrontPicture::Turning,
        passage: report.picture,
        departure: report.aligned_start.map(|aligned_start| FrontDeparture {
            aligned_start,
            prior_front_scroll: Pair {
                x: Wrapping(256),
                y: Wrapping(512),
            },
        }),
        lines,
        shaft_departure: report.shaft_departure,
        back: report.back,
    });
    check_picture_request(&request);
}

fn check_picture_request(request: &PictureRequest) {
    assert_eq!(
        request.front_lines,
        [FrontLine {
            source: Pair { x: 15, y: 32 },
            destination: PlacedLine {
                axis: LineAxis::Column,
                first_block: Pair { x: 15, y: 32 },
            },
        }]
    );
    let back = Pair {
        x: Wrapping(65532),
        y: Wrapping(0),
    };
    assert_eq!(request.back.prepared, Some(back));
    assert_eq!(request.back.publishable, Some(back));
}

#[test]
fn another_leftward_departure_gives_no_shaft_departure() {
    let report = departure_cut(EscapeContext::NoEscape);
    assert_eq!(
        report.exposure,
        ExposureTurn::Depart {
            service: ViewPosition(at(252, 512)),
            travel: Side::Left,
        }
    );
    assert_eq!(report.aligned_start, Some(at(256, 512)));
    assert_eq!(report.shaft_departure, None);
    assert_eq!(report.back, None);
}
