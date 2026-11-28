//! Immutable clean rule contexts whose model types do not yet expose comparison traits.

use std::sync::Arc;

/// Complete following-camera parameters bound to their immutable identity.
#[derive(Clone, Debug)]
pub struct CameraRules(Arc<world_camera::Rules>);

impl CameraRules {
    /// Bind the complete model rules once.
    #[must_use]
    pub fn new(rules: world_camera::Rules) -> Self {
        Self(Arc::new(rules))
    }

    pub(super) fn get(&self) -> &world_camera::Rules {
        &self.0
    }
}

impl PartialEq for CameraRules {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CameraRules {}
