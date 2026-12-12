use super::*;

#[test]
fn every_shell_gets_a_script_naming_waysip() {
    for shell in Shell::value_variants() {
        let mut out = Vec::new();
        write(*shell, &mut out);
        let script = String::from_utf8(out).unwrap();
        assert!(script.contains("waysip"), "{shell:?}");
        assert!(script.contains("edit-selection"), "{shell:?}");
    }
}
