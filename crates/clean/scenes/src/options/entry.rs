use crate::options::frame::FileStart;
use save_files::RunSnapshot;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HandOn {
    pub file: FileStart,
    pub run: Box<RunSnapshot>,
}
