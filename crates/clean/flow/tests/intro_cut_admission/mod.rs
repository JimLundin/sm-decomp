use flow::modes::{
    AdmittedIntroCut, FirstIntroWork, IntroAdmission, IntroCutTiming, IntroWorkTiming, Mode,
    OpeningWorkTiming, admit_intro_cut,
};
use scenes::cut::CutEnd;
use scenes::intro::{CutPermissions, Offer};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntroCutVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    admission: AdmissionPart,
    expected_admission: ExpectedAdmission,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum CutKind {
    Ordinary,
    Exceptional,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AdmissionPart {
    active: Mode,
    first_eligible: Eligibility,
    cut: CutKind,
    completion: u8,
    declarations: Option<Vec<[bool; 3]>>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Refusal {
    Coverage,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ExpectedAdmission {
    offer: Option<[bool; 3]>,
    scene_work_end: Option<bool>,
    completion: Option<u8>,
    unsupported: Option<Refusal>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(from = "bool")]
enum Eligibility {
    Eligible,
    NotYet,
}

impl From<bool> for Eligibility {
    fn from(eligible: bool) -> Self {
        if eligible {
            Self::Eligible
        } else {
            Self::NotYet
        }
    }
}

fn permissions(offer: [bool; 3]) -> CutPermissions {
    let [new_work, room_advance, publication] = offer.map(|offered| {
        if offered {
            Offer::Offered
        } else {
            Offer::Withheld
        }
    });
    CutPermissions {
        new_work,
        scene_work_end: Offer::Withheld,
        room_advance,
        publication,
    }
}

const fn offered(permissions: CutPermissions) -> [bool; 3] {
    [
        permissions.new_work.offered(),
        permissions.room_advance.offered(),
        permissions.publication.offered(),
    ]
}

const fn completion(frames: u8) -> CutEnd {
    if frames == 0 {
        CutEnd::Unfinished
    } else {
        CutEnd::Finished
    }
}

const fn frames(end: CutEnd) -> u8 {
    match end {
        CutEnd::Finished => 1,
        CutEnd::Unfinished => 0,
    }
}

fn observed(admitted: AdmittedIntroCut) -> ExpectedAdmission {
    ExpectedAdmission {
        offer: match admitted.admission {
            IntroAdmission::Admitted(permissions) => Some(offered(permissions)),
            IntroAdmission::Withheld => None,
        },
        scene_work_end: match admitted.admission {
            IntroAdmission::Admitted(permissions) => Some(permissions.scene_work_end.offered()),
            IntroAdmission::Withheld => None,
        },
        completion: Some(frames(admitted.completion)),
        unsupported: None,
    }
}

fn admitted(part: &AdmissionPart) -> ExpectedAdmission {
    let declarations: Vec<CutPermissions> = part
        .declarations
        .iter()
        .flatten()
        .copied()
        .map(permissions)
        .collect();
    let timing = match part.cut {
        CutKind::Ordinary => IntroCutTiming::Ordinary,
        CutKind::Exceptional => IntroCutTiming::Exceptional(&declarations),
    };
    let first_work = match part.first_eligible {
        Eligibility::Eligible => FirstIntroWork::Eligible,
        Eligibility::NotYet => FirstIntroWork::NotYet,
    };
    let Ok(admission) = admit_intro_cut(
        part.active,
        first_work,
        timing,
        IntroWorkTiming {
            completion: completion(part.completion),
            work: OpeningWorkTiming::AtFrameEnd,
        },
    ) else {
        return ExpectedAdmission {
            offer: None,
            scene_work_end: None,
            completion: None,
            unsupported: Some(Refusal::Coverage),
        };
    };
    observed(admission)
}

pub fn failures(vectors: &[IntroCutVector]) -> Vec<String> {
    vectors
        .iter()
        .filter_map(|vector| {
            let actual = admitted(&vector.admission);
            let expected = &vector.expected_admission;
            if &actual == expected {
                return None;
            }
            Some(format!(
                "{}: expected {expected:?}, got {actual:?}",
                vector.id
            ))
        })
        .collect()
}

#[test]
fn a_cut_that_withholds_work_still_reports_its_completion() {
    let admitted = admit_intro_cut(
        Mode::Title,
        FirstIntroWork::Eligible,
        IntroCutTiming::Exceptional(&[]),
        IntroWorkTiming {
            completion: CutEnd::Finished,
            work: OpeningWorkTiming::AtFrameEnd,
        },
    );
    assert_eq!(
        admitted,
        Ok(AdmittedIntroCut {
            admission: IntroAdmission::Withheld,
            completion: CutEnd::Finished,
        })
    );
}
