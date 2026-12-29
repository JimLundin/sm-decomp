use super::{MovementSkip, Receipt, SkipReason};

const CUT: &str = r#"
format = 1
id = "trial"
source_start = 3
source_completion = 4
video_frame = 5
inside = []
"#;

#[test]
fn skip_presence_and_reason_agree() {
    for (presence, reason, status, skip) in [
        ("Absent", "", MovementSkip::Absent, None),
        (
            "Present",
            "movement_skip = 'FacingPlayer'",
            MovementSkip::Present,
            Some(SkipReason::FacingPlayer),
        ),
    ] {
        let header = format!("{CUT}movement_skip_status = '{presence}'\n");
        let receipt: Receipt = toml::from_str(&format!("{header}{reason}")).unwrap();
        assert_eq!(receipt.movement_skip_status, status);
        assert_eq!(receipt.movement_skip, skip);
        for extra in [
            "movement_skip_present = false",
            "movement_skip = false",
            "movement_skip = 'Unknown'",
            "[[work]]\nplacement_present = true",
            "[[collision_tests]]\noverlap = false",
        ] {
            assert_ne!(
                toml::from_str::<Receipt>(&format!("{header}{extra}")).err(),
                None,
                "accepted {extra}"
            );
        }
    }
}

#[test]
fn disagreeing_skip_fields_parse_and_retired_fields_refuse() {
    for (fields, status, skip) in [
        (
            "movement_skip_status = 'Present'",
            MovementSkip::Present,
            None,
        ),
        (
            "movement_skip_status = 'Absent'\nmovement_skip = 'FacingPlayer'",
            MovementSkip::Absent,
            Some(SkipReason::FacingPlayer),
        ),
    ] {
        let receipt: Receipt = toml::from_str(&format!("{CUT}{fields}")).unwrap();
        assert_eq!(receipt.movement_skip_status, status);
        assert_eq!(receipt.movement_skip, skip);
    }
    for retired in [
        "movement_skip_present = false",
        "movement_skip_status = 'Unknown'",
    ] {
        assert_ne!(
            toml::from_str::<Receipt>(&format!("{CUT}{retired}")).err(),
            None,
            "accepted {retired}"
        );
    }
}
