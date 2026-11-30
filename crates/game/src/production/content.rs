use super::AdmissionFault;
use data::assets::samus::{key::shown_as, map::MAP};
use types::{FiringDirection, Pose, Radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PoseContent {
    pub pose: Pose,
    pub radius: Radius,
    pub cannon_heading: Option<FiringDirection>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MovementContent {
    poses: Vec<PoseContent>,
}

impl MovementContent {
    pub fn new(poses: Vec<PoseContent>) -> Result<Self, AdmissionFault> {
        let content = Self { poses };
        content.validate()?;
        Ok(content)
    }

    pub(super) fn validate(&self) -> Result<(), AdmissionFault> {
        for (index, entry) in self.poses.iter().enumerate() {
            if self
                .poses
                .iter()
                .take(index)
                .any(|prior| prior.pose == entry.pose && prior != entry)
            {
                return Err(AdmissionFault::ConflictingPose(entry.pose));
            }
        }
        for entry in MAP {
            if self.pose(entry.key).is_none() {
                return Err(AdmissionFault::MissingPose(entry.key));
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) const fn unread() -> Self {
        Self { poses: Vec::new() }
    }

    #[must_use]
    pub fn radius(&self, pose: Pose) -> Option<Radius> {
        self.pose(pose).map(|entry| entry.radius)
    }

    #[must_use]
    pub fn cannon_heading(&self, pose: Pose) -> Option<FiringDirection> {
        self.pose(pose).and_then(|entry| entry.cannon_heading)
    }

    pub(super) fn pose(&self, pose: Pose) -> Option<&PoseContent> {
        self.poses
            .iter()
            .find(|entry| entry.pose == pose)
            .or_else(|| self.poses.iter().find(|entry| entry.pose == shown_as(pose)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductionContent {
    Escape(Box<super::escape_departure::Content>),
    Blackout(Box<super::blackout::Content>),
    Intro(Box<screens_intro::IntroContent>),
    IntroRooms(Box<super::played::intro_rooms::ScopedContent>),
    Flashback(Box<data::assets::flashback::Scene>),
    Playback(super::playback::Content),
    SaveFiles(Box<crate::exact::save_files::Format>),
    IntroMissiles(Box<super::played::intro_missiles::Content>),
    Discovery(Box<super::played::discovery::Discovery>),
    Departure(Box<super::played::departure::Content>),
    LandingSite(Box<data::assets::landing_site::Graphics>),
    Zebes(Box<data::assets::zebes::Zebes>),
    Connected(Box<super::connected::Content>),
    HealthTail(Box<super::health_tail::Content>),
    Movement(MovementContent),
    MovementTouchdown(MovementContent, Box<super::audio::Content>),
    Audio(Box<super::audio::Content>),
    WeaponsContact(Box<crate::weapons_projectiles_bridge::PowerContent>),
    Camera,
    Appearance(Box<super::AppearanceContent>),
    Progress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductionRules {
    Blackout,
    Intro(screens_intro::Rules),
    IntroRooms(Box<super::played::intro_rooms::ScopedRules>),
    Flashback(super::played::flashback::Rules),
    Playback,
    SaveFiles,
    IntroMissiles(weapons_projectiles::Rules),
    Discovery,
    Departure(super::played::departure::Rules),
    LandingSite,
    Zebes(crate::production::played::zebes::Rules),
    Connected(Box<super::connected::Rules>),
    HealthTail(Box<super::health_tail::Rules>),
    Movement(samus_movement::Rules),
    MovementTouchdown(samus_movement::Rules),
    Audio,
    WeaponsContact(weapons_projectiles::Rules),
    Camera(super::CameraRules),
    Appearance(samus_appearance::Rules),
    Progress(run_progress::Rules),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Context {
    pub content: ProductionContent,
    pub rules: ProductionRules,
}

#[cfg(test)]
#[path = "tests/missing_selected_pose.rs"]
mod tests;
