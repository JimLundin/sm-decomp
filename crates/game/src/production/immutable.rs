use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CameraRules(Arc<camera::Rules>);

impl CameraRules {
    #[must_use]
    pub fn new(rules: camera::Rules) -> Self {
        Self(Arc::new(rules))
    }

    pub(super) fn get(&self) -> &camera::Rules {
        &self.0
    }
}

impl PartialEq for CameraRules {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CameraRules {}
