use crate::boot::state::PowerOnState;
use crate::cut::CutEnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverUpload {
    Ended,
    Continuing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameEnd {
    pub work: CutEnd,
    pub upload: DriverUpload,
}

impl FrameEnd {
    #[must_use]
    pub const fn without_upload_end(work: CutEnd) -> Self {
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
