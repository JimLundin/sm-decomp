use crate::replay::index::Index;

const INDEX: &str = include_str!("../../../../../../scenarios/replay/index.toml");

#[test]
fn indexes_declare_every_played_witness_table() {
    let mut document: toml::Table = toml::from_str(INDEX).unwrap();
    document["case"]
        .as_array_mut()
        .unwrap()
        .retain(|case| case["id"].as_str() == Some("ridley/alternate-rise-hit"));
    for omitted in ["played_witnesses", "room_video", "shaft", "front_end"] {
        let mut partial = document.clone();
        if omitted == "played_witnesses" {
            partial.remove(omitted).unwrap();
        } else {
            partial["played_witnesses"]
                .as_table_mut()
                .unwrap()
                .remove(omitted)
                .unwrap();
        }
        let text = toml::to_string(&partial).unwrap();
        assert!(Index::parse(&text).is_err(), "{omitted}");
        assert!(super::parse(&text).is_err(), "{omitted}");
    }

    let mut local = document["played_witnesses"].clone();
    local["room_video"]["overlay_pieces"] = 10.into();
    document["case"][0]
        .as_table_mut()
        .unwrap()
        .insert("played_witnesses".into(), local);
    let index = Index::parse(&toml::to_string(&document).unwrap()).unwrap();
    let resolved = super::selected(&index.cases[0]).unwrap();
    assert_eq!(resolved.room_video().unwrap().overlay_pieces, 10);

    document["format"] = 1.into();
    assert!(Index::parse(&toml::to_string(&document).unwrap()).is_err());
    assert!(super::parse(&toml::to_string(&document).unwrap()).is_err());
}

#[test]
fn unrelated_current_recipes_can_omit_the_shared_played_witnesses() {
    let mut document: toml::Table = toml::from_str(INDEX).unwrap();
    document["case"]
        .as_array_mut()
        .unwrap()
        .retain(|case| case["id"].as_str() == Some("audio/native-control"));
    document.remove("played_witnesses").unwrap();
    assert!(Index::parse(&toml::to_string(&document).unwrap()).is_ok());
}
