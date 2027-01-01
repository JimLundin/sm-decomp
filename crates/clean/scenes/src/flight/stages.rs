use crate::music::AFTER_ITS_SET;
use core::num::Wrapping;
use effects::palette::Request;
use types::program::Program;
use types::program::clip::Clip;

use crate::flight::state::{
    DriftingSprite, FlightSprites, FlightStage, Keystroke, Scene, SceneSetup, SpritePlacement,
    StarRush, State, TypedLetter, VortexSprite, place_at,
};
use render::Colour;
use render::light::{Progress, ScreenLight};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use sound::{MusicAdmission, MusicReply, MusicRequest, MusicSet, MusicTrack};
use types::program::{self, Cursor};
use types::{Fixed, Pair, Parts};

use crate::fade_rhythm::Rules;
use crate::flight::sprites::vortex_turn;
use types::program::clip;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightPictureRequest {
    InstallFlightArt,
    ShowGunshipRear,
    ClearStationLabel,
    ColourEffect(Request),
}

pub(crate) struct StageEvents {
    pub picture_requests: Vec<FlightPictureRequest>,
    pub typed: Option<TypedLetter>,
    pub music: Vec<MusicRequest>,
    pub music_sample: Option<MusicReply>,
}

impl StageEvents {
    const NONE: Self = Self {
        picture_requests: Vec::new(),
        typed: None,
        music: Vec::new(),
        music_sample: None,
    };

    const fn typing(typed: Option<TypedLetter>) -> Self {
        Self {
            typed,
            picture_requests: Vec::new(),
            music: Vec::new(),
            music_sample: None,
        }
    }
}

const FLIGHT_READY_MUSIC: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::CERES,
    MusicTrack::STATION_THEME,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

const RUSH_ZOOM_STEP: i16 = -16;
const TURN_ZOOM: u16 = 32;

struct ZoomBand {
    below: u16,
    step: i16,
}

const AWAY_BANDS: [ZoomBand; 2] = [
    ZoomBand {
        below: 3072,
        step: 16,
    },
    ZoomBand {
        below: 8192,
        step: 32,
    },
];
const PLANE_DRIFT_LEFT: Fixed = Wrapping(8192);

const FLASH_WHITE: Colour = Colour::from_channels([31, 31, 31]);

const PLANE_AT_REST: PlanePose =
    PlanePose::at(PlaneAngle::SQUARE, PlaneZoom::AT_SIZE, Pair { x: 0, y: 0 });

fn placed(placement: SpritePlacement) -> DriftingSprite {
    DriftingSprite {
        place: place_at(placement.place),
        drift: placement.drift,
        wrap: placement.wrap,
    }
}

fn faded(flash: Colour) -> Colour {
    Colour::from_channels(flash.channels().map(|level| level.saturating_sub(1)))
}

impl State {
    pub(crate) fn advance_stage(
        &mut self,
        scene: &Scene,
        music: &MusicReply,
        rules: Rules,
    ) -> StageEvents {
        match self.stage {
            FlightStage::FlyingAway => self.fly_away(scene, rules),
            FlightStage::Label(progress) => {
                StageEvents::typing(self.type_label(progress, &scene.label, rules))
            }
            FlightStage::Starting => self.make_ready(&scene.setup),
            FlightStage::WaitingForMusic => self.appear(music),
            FlightStage::RushingIn => self.rush_in(scene),
            FlightStage::FadingOut => {
                self.fade_out(rules);
                StageEvents::NONE
            }
            FlightStage::Done => StageEvents::NONE,
        }
    }

    fn make_ready(&mut self, setup: &SceneSetup) -> StageEvents {
        self.stage = FlightStage::WaitingForMusic;
        self.pose = PlanePose::at(setup.angle, setup.zoom, setup.plane);
        self.sprites = FlightSprites {
            rushing_stars: Some(StarRush {
                place: place_at(setup.stars),
                speed: setup.speed,
            }),
            ..FlightSprites::default()
        };
        self.flash = Colour::BLACK;
        self.brightness = ScreenLight::BLACK;
        StageEvents {
            picture_requests: Vec::from([
                FlightPictureRequest::InstallFlightArt,
                FlightPictureRequest::ColourEffect(Request::StopAll),
            ]),
            music: FLIGHT_READY_MUSIC.to_vec(),
            ..StageEvents::NONE
        }
    }

    fn appear(&mut self, music: &MusicReply) -> StageEvents {
        if !music.waiting.is_waiting() {
            self.stage = FlightStage::RushingIn;
            self.brightness = ScreenLight::FULL;
        }
        StageEvents {
            music_sample: Some(music.clone()),
            ..StageEvents::NONE
        }
    }

    fn rush_in(&mut self, scene: &Scene) -> StageEvents {
        let pose = self.pose;
        if pose.zoom.get() >= TURN_ZOOM {
            self.pose = PlanePose {
                zoom: pose.zoom.shifted(RUSH_ZOOM_STEP),
                ..pose
            };
            StageEvents::NONE
        } else {
            self.turn_away(scene)
        }
    }

    fn turn_away(&mut self, scene: &Scene) -> StageEvents {
        let turn = &scene.turn;
        let scroll = self.pose.scroll;
        let pose = PlanePose::at(turn.angle, self.pose.zoom, turn.plane);
        self.stage = FlightStage::FlyingAway;
        self.pose = PlanePose {
            scroll: Pair {
                x: pose.scroll.x.with_sub(scroll.x.sub()),
                y: pose.scroll.y.with_sub(scroll.y.sub()),
            },
            ..pose
        };
        self.flash = FLASH_WHITE;
        self.sprites = FlightSprites {
            rushing_stars: None,
            drifting: turn.sprites.map(|_, placement| placement.map(placed)),
            vortex: turn.vortex.map(|placement| VortexSprite {
                motion: placed(placement),
                cursor: vortex_turn(clip::START, &scene.vortex),
            }),
        };
        StageEvents {
            picture_requests: Vec::from([
                FlightPictureRequest::ShowGunshipRear,
                FlightPictureRequest::ColourEffect(Request::Start(turn.engine_accent)),
                FlightPictureRequest::ColourEffect(Request::Start(turn.navigation_light)),
            ]),
            ..StageEvents::NONE
        }
    }

    fn fly_away(&mut self, scene: &Scene, rules: Rules) -> StageEvents {
        self.flash = faded(self.flash);
        let pose = self.pose;
        let scroll = pose.scroll;
        let drifted = PlanePose {
            scroll: Pair {
                x: scroll.x - PLANE_DRIFT_LEFT,
                ..scroll
            },
            ..pose
        };
        self.pose = drifted;
        let zoom = drifted.zoom;
        let Some(band) = AWAY_BANDS.iter().find(|band| zoom.get() < band.below) else {
            return self.start_station_label(&scene.label, rules);
        };
        self.pose = PlanePose {
            zoom: zoom.shifted(band.step),
            ..drifted
        };
        StageEvents::NONE
    }

    fn start_station_label(
        &mut self,
        label: &Program<Clip<Keystroke>>,
        rules: Rules,
    ) -> StageEvents {
        self.pose = PLANE_AT_REST;
        StageEvents {
            picture_requests: Vec::from([FlightPictureRequest::ClearStationLabel]),
            typed: self.type_label(clip::START, label, rules),
            ..StageEvents::NONE
        }
    }

    fn type_label(
        &mut self,
        cursor: Cursor,
        label: &Program<Clip<Keystroke>>,
        rules: Rules,
    ) -> Option<TypedLetter> {
        let ran = clip::run(cursor, label);
        self.stage = match ran.after {
            Some(after) => FlightStage::Label(after),
            None => {
                self.fade_count = rules.rhythm;
                FlightStage::FadingOut
            }
        };
        ran.handed.iter().find_map(|event| match event {
            &program::Event::Show {
                shows: &Keystroke::Letter(letter),
                ..
            } => Some(letter),
            program::Event::Show {
                shows: Keystroke::Pause,
                ..
            }
            | program::Event::Signal(_)
            | program::Event::Spawn(_) => None,
        })
    }

    fn fade_out(&mut self, rules: Rules) {
        let fading = render::light::fade(self.brightness, self.fade_count, rules.picture_darkens());
        self.brightness = fading.light;
        self.fade_count = fading.count;
        if fading.progress == Progress::Done {
            self.end();
        }
    }

    fn end(&mut self) {
        self.stage = FlightStage::Done;
        self.pose = PlanePose::CLEARED;
        self.sprites = FlightSprites::default();
    }
}
