#![cfg(test)]

use flow::modes::{
    AdmittedIntroCut, FirstIntroWork, IntroAdmission, IntroCutTiming, Mode, admit_intro_cut,
};
use scenes::cut::CutEnd;
use scenes::intro::{CutPermissions, Offer};
use serde::Deserialize;
use serde::de::IgnoredAny;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "vector")]
    _frames: IgnoredAny,
    timing_vector: Vec<TimingVector>,
}

#[derive(Deserialize)]
struct TimingVector {
    id: String,
    admission: Option<AdmissionPart>,
    expected_admission: Option<ExpectedAdmission>,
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
    admit_intro_cut(part.active, first_work, timing, completion(part.completion)).map_or(
        ExpectedAdmission {
            offer: None,
            completion: None,
            unsupported: Some(Refusal::Coverage),
        },
        observed,
    )
}

#[test]
fn every_admission_vector_passes() {
    let file: VectorFile = toml::from_str(&vector_file::read("screens-intro").unwrap())
        .expect("the vector file reads");
    let mut checked = 0;
    let mut failures = Vec::new();
    for vector in &file.timing_vector {
        let (Some(part), Some(expected)) = (&vector.admission, &vector.expected_admission) else {
            continue;
        };
        checked += 1;
        let actual = admitted(part);
        if &actual != expected {
            failures.push(format!(
                "{}: expected {expected:?}, got {actual:?}",
                vector.id
            ));
        }
    }
    assert!(checked > 0, "the file holds admission vectors");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_cut_that_withholds_work_still_reports_its_completion() {
    let admitted = admit_intro_cut(
        Mode::Title,
        FirstIntroWork::Eligible,
        IntroCutTiming::Exceptional(&[]),
        CutEnd::Finished,
    );
    assert_eq!(
        admitted,
        Ok(AdmittedIntroCut {
            admission: IntroAdmission::Withheld,
            completion: CutEnd::Finished,
        })
    );
}
