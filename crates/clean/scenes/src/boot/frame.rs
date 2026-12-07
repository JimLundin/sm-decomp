use crate::boot::state::PowerOnState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameWork {
    Finished,
    Unfinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverUpload {
    Ended,
    Continuing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameEnd {
    pub work: FrameWork,
    pub upload: DriverUpload,
}

impl FrameEnd {
    #[must_use]
    pub const fn without_upload_end(work: FrameWork) -> Self {
        Self {
            work,
            upload: DriverUpload::Continuing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    PowerOn(PowerOnState),
    TitleBegins,
}
