use super::{SemanticObservation, declared_kind};

#[test]
fn typed_audio_rows_match_their_fields() -> Result<(), toml::de::Error> {
    for text in [
        r#"field = "effect.Contact.part0.release_active"
value = { release_phase = "Active" }"#,
        r#"field = "effect.Contact.part0.release_remaining"
value = { quantity = 2 }"#,
        r#"field = "mix.echo_voice0"
value = { echo_input = "Included" }"#,
        r#"field = "mix.echo_enabled"
value = { echo_writes = "Disabled" }"#,
    ] {
        let row: SemanticObservation = toml::from_str(text)?;
        assert_eq!(row.value.kind(), declared_kind(&row.field), "{text}");
    }
    Ok(())
}

#[test]
fn audio_flags_reject_old_scalar_values_and_numeric_wrappers() -> Result<(), toml::de::Error> {
    for text in [
        "field = \"mix.echo_enabled\"\nvalue = 1",
        "field = \"mix.echo_enabled\"\nvalue = true",
        "field = \"mix.echo_enabled\"\nvalue = \"Enabled\"",
    ] {
        assert_ne!(
            toml::from_str::<SemanticObservation>(text).err(),
            None,
            "{text}"
        );
    }
    let number: SemanticObservation =
        toml::from_str("field = \"mix.echo_enabled\"\nvalue = { quantity = 1 }")?;
    assert_ne!(number.value.kind(), declared_kind(&number.field));
    Ok(())
}
