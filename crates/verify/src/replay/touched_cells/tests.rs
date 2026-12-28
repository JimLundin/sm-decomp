use super::Receipt;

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
    for (presence, reason) in [
        ("Absent", ""),
        ("Present", "movement_skip = 'FacingPlayer'"),
    ] {
        let header = format!("{CUT}movement_skip_status = '{presence}'\n");
        let receipt: Receipt = toml::from_str(&format!("{header}{reason}")).unwrap();
        assert!(receipt.has_consistent_skip());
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
                "the receipt with an extra key must be refused"
            );
        }
    }
    for fields in [
        "movement_skip_status = 'Present'",
        "movement_skip_status = 'Absent'\nmovement_skip = 'FacingPlayer'",
    ] {
        let receipt: Receipt = toml::from_str(&format!("{CUT}{fields}")).unwrap();
        assert!(!receipt.has_consistent_skip());
    }
    for retired in [
        "movement_skip_present = false",
        "movement_skip_status = 'Unknown'",
    ] {
        assert_ne!(
            toml::from_str::<Receipt>(&format!("{CUT}{retired}")).err(),
            None,
            "the receipt with a retired key must be refused"
        );
    }
}
