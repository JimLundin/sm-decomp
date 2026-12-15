use super::AdmissionFault;
use crate::exact::checkpoint_identity::Identity;
use data::assets::samus::{key::shown_as, map::MAP};
use player::pose::{FiringDirection, Pose};
use types::Radius;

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
        let conflict = self.poses.iter().enumerate().find(|(index, entry)| {
            self.poses
                .iter()
                .take(*index)
                .any(|prior| prior.pose == entry.pose && prior != *entry)
        });
        if let Some((_, entry)) = conflict {
            return Err(AdmissionFault::ConflictingPose(entry.pose));
        }
        if let Some(entry) = MAP.iter().find(|entry| self.pose(entry.key).is_none()) {
            return Err(AdmissionFault::MissingPose(entry.key));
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ProductionContent {
    Escape(Box<super::escape_departure::Content>),
    Blackout(Box<super::blackout::Content>),
    #[serde(skip_serializing)]
    Intro(Box<scenes::intro::IntroContent>),
    IntroRooms(Box<super::played::intro_rooms::ScopedContent>),
    Flashback(Box<data::assets::flashback::Scene>),
    Playback(super::playback::Content),
    IntroMissiles(Box<super::played::intro_missiles::Content>),
    Discovery(Box<super::played::discovery::Discovery>),
    Departure(Box<super::played::departure::Content>),
    LandingSite(Box<data::assets::landing_site::Graphics>),
    Zebes(Box<data::assets::zebes::Zebes>),
    MovementTouchdown(MovementContent, Box<super::audio::Content>),
    Audio(Box<super::audio::Content>),
    WeaponsContact(Box<crate::weapons_projectiles_bridge::PowerContent>),
    Systems(Box<super::Content>),
    Progress,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ProductionRules {
    Blackout,
    #[serde(skip_serializing)]
    Intro(scenes::intro::Rules),
    IntroRooms(Box<super::played::intro_rooms::ScopedRules>),
    Flashback(super::played::flashback::Rules),
    Playback,
    IntroMissiles(projectiles::Rules),
    Discovery,
    Departure(super::played::departure::Rules),
    LandingSite,
    Zebes(crate::production::played::zebes::Rules),
    MovementTouchdown(player::movement::MovementRules),
    Audio,
    WeaponsContact(projectiles::Rules),
    Systems(Box<super::Rules>),
    Progress(session::progress::Rules),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Context {
    pub content: ProductionContent,
    pub rules: ProductionRules,
    pub identity: Option<Identity>,
}

#[cfg(test)]
#[path = "tests/missing_selected_pose.rs"]
mod tests;
