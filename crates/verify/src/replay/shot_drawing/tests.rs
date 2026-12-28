use super::{Capture, ExpectedCut, InputCut};

const INPUT: &str = r#"
row = "test"
admission_cut = 4
[[cut]]
cut = 5
shoot = "Held"
new_press = "New"
previous_new_press = "None"
draw_camera = [0, 0]
draw_phase = "Even"
scoped_insertion_cursor_bytes = 4
[[cut.actor]]
kind = "CeresDoor"
slot = 1
centre = [8, 12]
radius = [2, 3]
box_kind = "Normal"
box_state = "Live"
tangibility = "Solid"
protection_remaining = 0
actor_updates = "Enabled"
interactions = "Enabled"
samus_time = "Running"
enemies_time = "Running"
"#;

#[test]
fn named_controls_exclude_retired_shot_fields() {
    let read = |text: &str| toml::from_str::<Capture<InputCut>>(text);
    let _ = read(INPUT).unwrap();
    for changed in [
        INPUT.replace("shoot = \"Held\"", "shoot_held = true"),
        INPUT.replacen("new_press =", "shoot_held = true\nnew_press =", 1),
        INPUT.replace("Live", "Unknown"),
        INPUT.replace("[[cut]]", "[[opportunity]]"),
        format!("{INPUT}active = true"),
    ] {
        assert_ne!(read(&changed).err(), None, "read(&changed) must be refused");
    }
}

#[test]
fn shot_pixels_reject_undeclared_fields() {
    let cut = r#"
row = "test"
admission_cut = 4
[[cut]]
number = 5
events = ["Trail"]
hit_actor_and_shot = []
[cut.sprite]
shot_slot = 1
picture = 7
screen_centre = [1, 2]
oam_index = 0
low = [0, 0, 0, 0]
high_pair = 1
"#;
    let read = |text: &str| toml::from_str::<Capture<ExpectedCut>>(text);
    let _ = read(cut).unwrap();
    assert_ne!(
        read(&format!("{cut}visible = true")).err(),
        None,
        "the visible cut must be refused"
    );
    assert_ne!(
        read(&cut.replace("Trail", "Unknown")).err(),
        None,
        "read(&cut.replace(\"Trail\", \"Unknown\")) must be refused"
    );
}
