use super::{MovieSeeds, Path, Room, RoomSeed, RoomSeeds};

const SEED: &str = "[[seed]]\nroom_index = 7\nroom = \"ABCD\"\nmovie_frame = 40\n";
const SHARED: &str = r#"
[[seed]]
room = "ABCD"
movie_frame = 40
capture.any = { room_index = 7 }
capture.any-boundary = { room_index = 9, nmi = 0 }

[[seed]]
room = "ABCE"
movie_frame = 50
capture.any = { room_index = 2, nmi = 10 }
"#;

#[test]
fn a_seed_reads_its_room_as_hexadecimal() {
    let table = RoomSeeds::parse(SEED).unwrap();
    let first = table.seed.first().expect("the table holds a seed");
    assert_eq!(first.room_index, 7);
    assert_eq!(first.room, Room(0xABCD));
    assert_eq!(first.movie_frame, 40);
}

#[test]
fn an_unknown_field_is_refused() {
    assert_eq!(
        RoomSeeds::parse(&format!("{SEED}region = \"wram\"\n"))
            .ok()
            .map(|table| table.seed.first().map(|row| row.room_index)),
        None
    );
    assert_eq!(
        MovieSeeds::parse(&SHARED.replace("nmi = 10", "region = 10"))
            .ok()
            .map(|table| table.into_captures().remove("any")),
        None
    );
}

#[test]
fn an_index_given_twice_is_refused_within_a_capture() {
    assert_eq!(
        RoomSeeds::parse(&format!("{SEED}\n{SEED}"))
            .ok()
            .map(|table| table.seed.first().map(|row| row.room_index)),
        None
    );
    assert_eq!(
        MovieSeeds::parse(&SHARED.replace("room_index = 2", "room_index = 7"))
            .ok()
            .map(|table| table.into_captures().remove("any")),
        None
    );
    let shared = MovieSeeds::parse(&SHARED.replace("room_index = 9", "room_index = 7")).unwrap();
    assert_eq!(
        shared
            .capture("any")
            .and_then(|rows| rows.first())
            .map(|row| row.room_index),
        Some(7)
    );
    assert_eq!(
        shared
            .capture("any-boundary")
            .and_then(|rows| rows.first())
            .map(|row| row.room_index),
        Some(7)
    );
}

#[test]
fn capture_projections_keep_order_membership_and_optional_nmi() {
    let table = MovieSeeds::parse(SHARED).unwrap();
    assert_eq!(
        table.capture("any").unwrap(),
        [
            RoomSeed {
                room_index: 7,
                room: Room(0xABCD),
                movie_frame: 40,
                nmi: None
            },
            RoomSeed {
                room_index: 2,
                room: Room(0xABCE),
                movie_frame: 50,
                nmi: Some(10)
            }
        ]
    );
    assert_eq!(
        table.capture("any-boundary").unwrap(),
        [RoomSeed {
            room_index: 9,
            room: Room(0xABCD),
            movie_frame: 40,
            nmi: Some(0)
        }]
    );
    assert_eq!(table.capture("any-opening"), None);
}

fn movie_table_captures(path: &Path) -> Option<usize> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    if name.starts_with("room-seeds-")
        && matches!(path.extension(), Some(extension) if extension == "toml")
    {
        let table = MovieSeeds::read(path).unwrap().into_captures();
        assert_ne!(table.len(), 0, "{name}");
        Some(table.len())
    } else {
        None
    }
}

#[test]
fn every_committed_movie_table_parses() {
    let movies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../movies");
    let captures: Vec<usize> = std::fs::read_dir(&movies)
        .unwrap()
        .filter_map(|entry| movie_table_captures(&entry.unwrap().path()))
        .collect();
    assert_eq!(captures.len(), 4);
    assert_eq!(captures.iter().sum::<usize>(), 10);
}

#[test]
fn a_room_of_other_than_four_uppercase_digits_is_refused() {
    for room in ["abcd", "BCD", "0ABCD", "ABCG"] {
        assert_ne!(
            RoomSeeds::parse(&SEED.replace("ABCD", room)).err(),
            None,
            "{room}"
        );
    }
}
