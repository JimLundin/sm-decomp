use flow::modes::{
    AdmittedIntroCut, FirstIntroWork, IntroAdmission, IntroCutTiming, IntroWorkTiming, Mode,
    OpeningWorkTiming, admit_intro_cut,
};
use scenes::cut::CutEnd;
use scenes::intro::{CutPermissions, Offer};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IntroCutVector {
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
    first_work: FirstIntroWork,
    cut: CutKind,
    completion: CutEnd,
    declarations: Option<Vec<WorkOffers>>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Refusal {
    Coverage,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ExpectedAdmission {
    offer: Option<WorkOffers>,
    scene_work_end: Option<Offer>,
    completion: Option<CutEnd>,
    unsupported: Option<Refusal>,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct WorkOffers {
    new_work: Offer,
    room_advance: Offer,
    publication: Offer,
}

impl WorkOffers {
    const fn permissions(self) -> CutPermissions {
        CutPermissions {
            new_work: self.new_work,
            scene_work_end: Offer::Withheld,
            room_advance: self.room_advance,
            publication: self.publication,
        }
    }

    const fn from_permissions(permissions: CutPermissions) -> Self {
        Self {
            new_work: permissions.new_work,
            room_advance: permissions.room_advance,
            publication: permissions.publication,
        }
    }
}

fn observed(admitted: AdmittedIntroCut) -> ExpectedAdmission {
    ExpectedAdmission {
        offer: match admitted.admission {
            IntroAdmission::Admitted(permissions) => {
                Some(WorkOffers::from_permissions(permissions))
            }
            IntroAdmission::Withheld => None,
        },
        scene_work_end: match admitted.admission {
            IntroAdmission::Admitted(permissions) => Some(permissions.scene_work_end),
            IntroAdmission::Withheld => None,
        },
        completion: Some(admitted.completion),
        unsupported: None,
    }
}

fn admitted(part: &AdmissionPart) -> ExpectedAdmission {
    let declarations: Vec<CutPermissions> = part
        .declarations
        .iter()
        .flatten()
        .copied()
        .map(WorkOffers::permissions)
        .collect();
    let timing = match part.cut {
        CutKind::Ordinary => IntroCutTiming::Ordinary,
        CutKind::Exceptional => IntroCutTiming::Exceptional(&declarations),
    };
    let Ok(admission) = admit_intro_cut(
        part.active,
        part.first_work,
        timing,
        IntroWorkTiming {
            completion: part.completion,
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

pub(crate) fn failures(vectors: &[IntroCutVector]) -> Vec<String> {
    vectors
        .iter()
        .filter_map(|vector| {
            let actual = admitted(&vector.admission);
            let expected = &vector.expected_admission;
            if &actual == expected {
                None
            } else {
                Some(format!(
                    "{}: expected {expected:?}, got {actual:?}",
                    vector.id
                ))
            }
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
