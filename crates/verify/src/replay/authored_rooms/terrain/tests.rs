use super::{Geometry, LoadFault, Placement, Shape, Stage, TerrainCase, place};
use data::level::{Block, BlockKind, Slope};
use types::Flip;
use types::room_cell::RoomMarkFlag;

const STEPPED: &str = r#"stepped = ["Open", "Solid", "Open", "Solid"]"#;
const FLOOR: &str = "floor = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]";
const CEILING: &str = "ceiling = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]";

#[test]
fn terrain_placement_rejects_columns_before_they_can_alias_another_row() {
    let blank = Block::default();
    let mut level = [blank; 6];
    let valid = Placement {
        at: [1, 0],
        shape: 1,
        flip: Flip::None,
    };
    let rejected = [[2, 0], [3, 0], [0, 3]];
    for at in rejected {
        let outside = Placement { at, ..valid };
        assert_eq!(place(&mut level, 2, &outside), Err(LoadFault::Geometry));
    }
    assert_eq!(level, [blank; 6]);

    place(&mut level, 2, &valid).unwrap();
    let [_, shifted, next_row, ..] = level;
    assert_eq!(
        shifted,
        Block {
            kind: BlockKind::Slope(Slope::packed(valid.shape, valid.flip, RoomMarkFlag::Clear)),
            ..blank
        }
    );
    assert_eq!(next_row, blank);
}

#[test]
fn terrain_geometry_rejects_mixed_and_unknown_fields() {
    for geometry in [
        format!("{FLOOR}\nfactor = 2"),
        format!("{CEILING}\nfactor = 2"),
        STEPPED.to_owned(),
    ] {
        assert_eq!(
            toml::from_str::<Geometry>(&geometry).err(),
            None,
            "{geometry}"
        );
    }
    for geometry in [
        format!("{FLOOR}\n{CEILING}\nfactor = 2"),
        format!("{FLOOR}\n{STEPPED}\nfactor = 2"),
        format!("{STEPPED}\nflor = 2"),
    ] {
        assert_ne!(
            toml::from_str::<Geometry>(&geometry).err(),
            None,
            "{geometry}"
        );
    }
}

#[test]
fn terrain_shapes_reject_mixed_and_unknown_fields() {
    let key = "key = 1";
    let surface = "depths = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]\nfactor = 2";
    let square = r#"square = ["Open", "Solid", "Open", "Solid"]"#;
    for shape in [surface, square] {
        assert_eq!(
            toml::from_str::<Shape>(&format!("{key}\n{shape}")).err(),
            None,
            "complete terrain shape"
        );
    }
    for shape in [
        format!("{key}\n{surface}\n{square}"),
        format!("{key}\n{square}\nfactor = 2"),
    ] {
        assert_ne!(toml::from_str::<Shape>(&shape).err(), None, "{shape}");
    }
}

#[test]
fn terrain_stages_reject_mixed_and_unknown_fields() {
    let stage = format!("meets = {{ {STEPPED} }}\nmovement = \"Skip\"");
    let replace = format!("replace = {{ at = [0, 0], {STEPPED} }}\nsave = \"Omitted\"");
    let restore =
        format!("fresh = {{ meets = {{ {STEPPED} }} }}\nat = [0, 0]\nrestore = \"Requested\"");
    for action in [&replace, &restore] {
        assert_eq!(
            toml::from_str::<Stage>(&format!("{stage}\n{action}")).err(),
            None,
            "complete terrain stage"
        );
    }
    for action in [
        format!("{replace}\n{restore}"),
        format!("{replace}\nextra = true"),
        format!("{restore}\nextra = true"),
        replace.replacen("{ at = [0, 0],", "{ at = [0, 0], extra = true,", 1),
        restore.replacen("{ meets =", "{ extra = true, meets =", 1),
    ] {
        assert_ne!(
            toml::from_str::<Stage>(&format!("{stage}\n{action}")).err(),
            None,
            "{action}"
        );
    }
}

#[test]
fn current_terrain_vectors_decode() {
    let _ = super::super::case("C-terrain-wide", TerrainCase::id);
    let _ = super::super::case("C-terrain-missing", TerrainCase::id);
}
