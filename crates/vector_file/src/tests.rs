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
        let error = super::read(domain).unwrap_err();
        assert!(error.contains("holds no"), "{error}");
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
