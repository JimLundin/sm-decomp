use std::path::Path;

#[test]
fn a_domain_s_file_is_in_the_vectors_folder() {
    let path = super::path(None, "demo");
    assert!(path.ends_with("scenarios/vectors/demo.toml"));
    assert!(path.parent().unwrap().is_dir(), "{}", path.display());
}

#[test]
fn the_variable_names_the_file_in_its_place() {
    let chosen = super::path(Some("/probe/vectors.toml".into()), "samus-health");
    assert_eq!(chosen, Path::new("/probe/vectors.toml"));
}

#[test]
fn a_domain_cannot_leave_the_vectors_folder() {
    for domain in ["../vectors/demo", "a/b", ".."] {
        for read in [super::read, super::companion] {
            let error = read(domain).unwrap_err();
            assert!(error.contains("holds no"), "{error}");
        }
    }
}

#[test]
fn an_unread_file_names_its_path() {
    let error = super::read("no-such-domain").unwrap_err();
    assert!(
        error.contains("scenarios/vectors/no-such-domain.toml"),
        "{error}"
    );
}

#[test]
fn checks_each_case_once_and_in_order() {
    let ids = ["first", "second", "third"];
    let mut checked = Vec::new();
    let count = super::check_cases(ids.into_iter().map(|id| {
        checked.push(id);
        super::case_result(id, &[])
    }));
    assert_eq!(count, Ok(3));
    assert_eq!(checked, ids);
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
        super::check_cases([]).unwrap_err(),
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
fn a_vector_list_has_only_the_vector_field() {
    let text = "vector = ['case']";
    let file = toml::from_str::<super::VectorList<String>>(text).unwrap();
    assert_eq!(file.vector.first(), "case");

    let extra_field = "vector = ['case']\nadditional = []";
    assert!(toml::from_str::<super::VectorList<String>>(extra_field).is_err());
    assert!(toml::from_str::<super::VectorList<String>>("").is_err());
}

#[test]
fn decoded_cases_require_a_first_entry_and_preserve_order() {
    type List = super::VectorList<u8>;
    assert!(toml::from_str::<List>("vector = []").is_err());
    assert!(super::NonEmpty::<u8>::try_from(Vec::new()).is_err());
    let cases = toml::from_str::<List>("vector = [4, 2, 3]").unwrap().vector;
    assert_eq!(cases.len(), 3);
    assert!(!cases.is_empty());
    assert_eq!(*cases.first(), 4);
    assert_eq!((&cases).into_iter().copied().collect::<Vec<_>>(), [4, 2, 3]);
    assert_eq!(cases.into_iter().collect::<Vec<_>>(), [4, 2, 3]);
}

#[test]
fn editing_cases_preserves_the_first_and_the_order() {
    let mut cases = super::NonEmpty::try_from(vec![4_u8, 2, 3]).unwrap();
    for case in &mut cases {
        *case = case.strict_add(1);
    }
    assert_eq!(*cases.first(), 5);
    assert_eq!(cases.into_iter().collect::<Vec<_>>(), [5, 3, 4]);
}

#[test]
fn tagged_empty_tables_refuse_surplus_fields() {
    #[derive(serde::Deserialize)]
    #[serde(tag = "kind", deny_unknown_fields)]
    enum Request {
        Stop(super::EmptyTable),
    }
    assert!(matches!(
        toml::from_str::<Request>("kind = 'Stop'"),
        Ok(Request::Stop(_))
    ));
    assert!(toml::from_str::<Request>("kind = 'Stop'\nextra = 1").is_err());
    assert!(toml::from_str::<super::EmptyTable>("extra = 1").is_err());
}
