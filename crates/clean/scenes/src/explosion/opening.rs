use crate::explosion::state::{
    DarkFrames, ExplosionScene, ExplosionStage, ExplosionState, PictureAge, PlaneView,
};
use crate::fading::fades;
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, ScreenLight, Way};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use sound::{MusicAdmission, MusicReply, MusicRequest, MusicSet, MusicTrack};
use types::Pair;

use crate::explosion::events::SceneEvent;
use crate::explosion::{plane, sky};
use crate::music::AFTER_ITS_SET;

const INITIAL_POSE: PlanePose = PlanePose::at(
    PlaneAngle::SQUARE,
    PlaneZoom::AT_SIZE,
    Pair { x: -44, y: -112 },
);

pub(crate) const STATION_BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::ONE,
        due: Due::AtZero,
    },
    at_end: AtEnd::Settles,
};

const STATION_PICTURE_ARRIVES: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::CERES,
    MusicTrack::ESCAPE,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

impl ExplosionState {
    pub(crate) fn wait_in_dark(
        &mut self,
        dark: DarkFrames,
        scene: &ExplosionScene,
    ) -> Vec<SceneEvent> {
        match dark.one_fewer() {
            Some(left) => {
                self.stage = ExplosionStage::Pending(left);
                Vec::new()
            }
            None => self.prepare(scene),
        }
    }

    fn prepare(&mut self, scene: &ExplosionScene) -> Vec<SceneEvent> {
        let asteroids = sky::starting_asteroids(&scene.sky);
        let mut bursts = core::mem::take(&mut self.bursts);
        bursts.clear();
        *self = Self {
            stage: ExplosionStage::WaitingForMusic,
            light: ScreenLight::BLACK,
            fade: STATION_BRIGHTENS.begins(),
            pose: INITIAL_POSE,
            view: PlaneView::Station,
            age: PictureAge(1),
            asteroids,
            bursts,
        };
        let [music_set, music_track] = STATION_PICTURE_ARRIVES;
        Vec::from([
            SceneEvent::InstallArt(scene.art.clone()),
            SceneEvent::ReplaceSpacePalette(scene.space_palette.clone()),
            SceneEvent::StopColourEffects,
            SceneEvent::StartColourEffect(scene.navigation_light),
            SceneEvent::Music(MusicRequest::stop()),
            SceneEvent::Music(music_set),
            SceneEvent::Music(music_track),
        ])
    }

    pub(crate) const fn await_music(&mut self, music: &MusicReply) {
        if !music.waiting.is_waiting() {
            self.stage = ExplosionStage::Revealing;
        }
    }

    pub(super) fn brighten(&mut self) {
        self.pose = plane::receding(self.pose);
        if fades(&mut self.light, &mut self.fade, STATION_BRIGHTENS) == Progress::Done {
            self.stage = ExplosionStage::Station;
        }
    }
}
