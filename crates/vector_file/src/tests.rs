use std::path::Path;

#[test]
fn a_domain_s_file_is_in_the_vectors_folder() -> Result<(), String> {
    let path = super::path(None, "demo");
    let suffix = "scenarios/vectors/demo.toml";
    if path.ends_with(suffix) {
        Ok(())
    } else {
        Err(format!("{} does not end with {suffix}", path.display()))
    }?;
    if path.parent().unwrap().is_dir() {
        Ok(())
    } else {
        Err(format!("parent of {} is not a directory", path.display()))
    }
}

#[test]
fn the_variable_names_the_file_in_its_place() {
    let chosen = super::path(Some("/probe/vectors.toml".into()), "samus-health");
    assert_eq!(chosen, Path::new("/probe/vectors.toml"));
}

#[test]
fn a_domain_cannot_leave_the_vectors_folder() -> Result<(), String> {
    for domain in ["../vectors/demo", "a/b", ".."] {
        for read in [super::read, super::companion] {
            let error = read(domain).unwrap_err();
            error_contains(&error, "holds no")?;
        }
    }
    Ok(())
}

#[test]
fn an_unread_file_names_its_path() -> Result<(), String> {
    let error = super::read("no-such-domain").unwrap_err();
    error_contains(&error, "scenarios/vectors/no-such-domain.toml")
}

fn error_contains(error: &str, expected: &str) -> Result<(), String> {
    if error.contains(expected) {
        Ok(())
    } else {
        Err(format!("expected {expected:?} in {error:?}"))
    }
}

#[test]
fn checks_each_case_once_and_in_order() {
    let ids = ["first", "second", "third"];
    let passed = super::check_cases(ids.map(|id| super::case_result(id, &[])));
    assert_eq!(passed, Ok(3));
    let failed = super::check_cases(ids.map(|id| super::case_result(id, &["differs".into()])));
    assert_eq!(
        failed,
        Err(String::from(
            "3 of 3 cases failed:\nfirst:\ndiffers\nsecond:\ndiffers\nthird:\ndiffers"
        ))
    );
}

#[test]
fn groups_all_mismatches_by_case_and_counts_failed_cases() {
    let cases = [
        super::case_result(
            "first",
            &["position differs".into(), "frame differs".into()],
        ),
        super::case_result("second", &[]),
        super::case_result("third", &["time differs".into()]),
    ];
    let message = super::check_cases(cases).unwrap_err();
    assert_eq!(
        message,
        "2 of 3 cases failed:\nfirst:\nposition differs\nframe differs\nthird:\ntime differs"
    );
}

#[test]
fn an_empty_run_fails() {
    assert_eq!(
        super::check_cases(Vec::new()).unwrap_err(),
        "the file holds no cases"
    );
}

#[test]
fn only_the_two_known_sources_are_accepted() {
    assert_eq!(super::check_source("first", "constructed"), Ok(()));
    assert_eq!(super::check_source("second", "recorded"), Ok(()));
    assert_eq!(
        super::check_source("third", "invented").unwrap_err(),
        "third: unknown source invented"
    );
}

#[test]
fn a_vector_list_has_only_the_vector_field() -> Result<(), String> {
    let text = "vector = ['case']";
    let file = toml::from_str::<super::VectorList<String>>(text).unwrap();
    assert_eq!(file.vector.first(), "case");

    let extra_field = "vector = ['case']\nadditional = []";
    let _ = toml::from_str::<super::VectorList<String>>(extra_field)
        .err()
        .ok_or_else(|| format!("decoded a vector list with surplus fields: {extra_field}"))?;
    let _ = toml::from_str::<super::VectorList<String>>("")
        .err()
        .ok_or("decoded a vector list with no vector field")?;
    Ok(())
}

#[test]
fn decoded_cases_require_a_first_entry_and_preserve_order() -> Result<(), String> {
    let _ = toml::from_str::<super::VectorList<u8>>("vector = []")
        .err()
        .ok_or("decoded a vector list with no entries")?;
    let _ = super::NonEmpty::<u8>::try_from(Vec::new())
        .err()
        .ok_or("constructed NonEmpty from an empty Vec")?;
    let cases = toml::from_str::<super::VectorList<u8>>("vector = [4, 2, 3]")
        .unwrap()
        .vector;
    assert_eq!(cases.len(), 3);
    if cases.is_empty() {
        Err("a vector list with three entries reports itself as empty")
    } else {
        Ok(())
    }?;
    assert_eq!(cases.first(), &4);
    assert_eq!((&cases).into_iter().copied().collect::<Vec<_>>(), [4, 2, 3]);
    assert_eq!(cases.into_iter().collect::<Vec<_>>(), [4, 2, 3]);
    Ok(())
}

#[test]
fn editing_cases_preserves_the_first_and_the_order() {
    let mut cases = super::NonEmpty::try_from(Vec::from([4_u8, 2, 3])).unwrap();
    for case in &mut cases {
        *case = case.strict_add(1);
    }
    assert_eq!(cases.first(), &5);
    assert_eq!(cases.into_iter().collect::<Vec<_>>(), [5, 3, 4]);
}

#[test]
fn tagged_empty_tables_refuse_surplus_fields() -> Result<(), String> {
    #[derive(serde::Deserialize)]
    #[serde(tag = "kind", deny_unknown_fields)]
    enum Request {
        Stop(super::EmptyTable),
    }
    let Request::Stop(_) =
        toml::from_str::<Request>("kind = 'Stop'").map_err(|error| error.to_string())?;
    let _ = toml::from_str::<Request>("kind = 'Stop'\nextra = 1")
        .err()
        .ok_or("decoded a Stop request with a surplus field")?;
    let _ = toml::from_str::<super::EmptyTable>("extra = 1")
        .err()
        .ok_or("decoded an EmptyTable with a surplus field")?;
    Ok(())
}
