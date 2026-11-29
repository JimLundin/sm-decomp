use super::module_of;

#[test]
fn a_file_is_its_module() {
    assert_eq!(module_of("lib.rs"), "crate");
    assert_eq!(module_of("a/mod.rs"), "crate::a");
    assert_eq!(module_of("a/b.rs"), "crate::a::b");
    assert_eq!(module_of("library.rs"), "crate::library");
}
