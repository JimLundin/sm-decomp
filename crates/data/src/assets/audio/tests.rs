use super::*;

#[test]
fn cue_alias_keys_encode_as_registry_names() {
    let alias = CueAlias {
        group: SoundGroup::Contact,
        byte: 1,
    };
    let aliases = CueAliases::from([(cue_name(CueId::Land).to_owned(), alias)]);
    let decoded = canonical::from_bytes::<BTreeMap<String, CueAlias>>(
        &canonical::try_to_bytes(&aliases).unwrap(),
    );
    assert_eq!(
        decoded.unwrap(),
        BTreeMap::from([("Land".to_owned(), alias)])
    );
}
