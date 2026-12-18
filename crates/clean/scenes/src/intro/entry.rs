use save_files::PlayerProfile;
use types::options::Settings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOn {
    pub settings: Settings,
    pub profile: Box<PlayerProfile>,
}
