use crate::modes::scene::Mode;
use scenes::cut::CutEnd;
use scenes::intro::{CutPermissions, Offer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum OpeningWorkTiming {
    AtFrameEnd,
    MayEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntroWorkTiming {
    pub completion: CutEnd,
    pub work: OpeningWorkTiming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum FirstIntroWork {
    Eligible,
    NotYet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroCutTiming {
    Ordinary,
    Exceptional(CutDeclaration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutDeclaration {
    Missing,
    Conflicting,
    Agreed(CutPermissions),
}

impl IntroCutTiming {
    #[must_use]
    pub fn exceptional(declared: &[CutPermissions]) -> Self {
        Self::Exceptional(CutDeclaration::from(declared))
    }
}

impl From<&[CutPermissions]> for CutDeclaration {
    fn from(declared: &[CutPermissions]) -> Self {
        let Some((&first, rest)) = declared.split_first() else {
            return Self::Missing;
        };
        if rest.iter().any(|&other| is_conflicting(first, other)) {
            Self::Conflicting
        } else {
            Self::Agreed(first)
        }
    }
}

impl CutDeclaration {
    const fn permissions(self) -> Result<CutPermissions, UnsupportedCutCoverage> {
        match self {
            Self::Missing => Err(UnsupportedCutCoverage::DeclarationMissing),
            Self::Conflicting => Err(UnsupportedCutCoverage::DeclarationsConflict),
            Self::Agreed(permissions) => Ok(permissions),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroAdmission {
    Admitted(CutPermissions),
    Withheld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmittedIntroCut {
    pub admission: IntroAdmission,
    pub completion: CutEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedCutCoverage {
    DeclarationMissing,
    DeclarationsConflict,
    EarlyFrameEnd,
}

pub fn admit_intro_cut(
    active: Mode,
    first_work: FirstIntroWork,
    timing: IntroCutTiming,
    end: IntroWorkTiming,
) -> Result<AdmittedIntroCut, UnsupportedCutCoverage> {
    let admission = match (active, first_work) {
        (Mode::Intro, FirstIntroWork::Eligible) => {
            IntroAdmission::Admitted(permissions(timing, end)?)
        }
        _ => IntroAdmission::Withheld,
    };
    Ok(AdmittedIntroCut {
        admission,
        completion: end.completion,
    })
}

fn permissions(
    timing: IntroCutTiming,
    end: IntroWorkTiming,
) -> Result<CutPermissions, UnsupportedCutCoverage> {
    let scene_work_end = match (end.completion, end.work) {
        (CutEnd::Finished, OpeningWorkTiming::MayEnd) => Err(UnsupportedCutCoverage::EarlyFrameEnd),
        (CutEnd::Finished, OpeningWorkTiming::AtFrameEnd)
        | (CutEnd::Unfinished, OpeningWorkTiming::MayEnd) => Ok(Offer::Offered),
        (CutEnd::Unfinished, OpeningWorkTiming::AtFrameEnd) => Ok(Offer::Withheld),
    }?;
    let permissions = match (timing, end.completion) {
        (IntroCutTiming::Ordinary, CutEnd::Finished) => CutPermissions::ALL,
        (IntroCutTiming::Ordinary, CutEnd::Unfinished) => CutPermissions::NONE,
        (IntroCutTiming::Exceptional(declared), _) => declared.permissions()?,
    };
    Ok(CutPermissions {
        scene_work_end,
        ..permissions
    })
}

fn is_conflicting(first: CutPermissions, other: CutPermissions) -> bool {
    other.new_work != first.new_work
        || other.room_advance != first.room_advance
        || other.publication != first.publication
}
