use crate::modes::scene::Mode;
use scenes::cut::CutEnd;
use scenes::intro::CutPermissions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstIntroWork {
    Eligible,
    NotYet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroCutTiming<'declared> {
    Ordinary,
    Exceptional(&'declared [CutPermissions]),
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
}

// Spec: IntroCutAdmission.
pub fn admit_intro_cut(
    active: Mode,
    first_work: FirstIntroWork,
    timing: IntroCutTiming<'_>,
    completion: CutEnd,
) -> Result<AdmittedIntroCut, UnsupportedCutCoverage> {
    let admission = match (active, first_work) {
        (Mode::Intro, FirstIntroWork::Eligible) => {
            IntroAdmission::Admitted(permissions(timing, completion)?)
        }
        _ => IntroAdmission::Withheld,
    };
    Ok(AdmittedIntroCut {
        admission,
        completion,
    })
}

fn permissions(
    timing: IntroCutTiming<'_>,
    completion: CutEnd,
) -> Result<CutPermissions, UnsupportedCutCoverage> {
    match (timing, completion) {
        (IntroCutTiming::Ordinary, CutEnd::Finished) => Ok(CutPermissions::ALL),
        (IntroCutTiming::Ordinary, CutEnd::Unfinished) => Ok(CutPermissions::NONE),
        (IntroCutTiming::Exceptional(declared), _) => declaration(declared),
    }
}

fn declaration(declared: &[CutPermissions]) -> Result<CutPermissions, UnsupportedCutCoverage> {
    let Some((first, rest)) = declared.split_first() else {
        return Err(UnsupportedCutCoverage::DeclarationMissing);
    };
    if rest.iter().any(|other| other != first) {
        return Err(UnsupportedCutCoverage::DeclarationsConflict);
    }
    Ok(*first)
}
