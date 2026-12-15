//! Paket 19: Fixtures entstehen deterministisch (zweimal erzeugen, gleicher Hash) und
//! jeder Fehlerpfad der Befehlsfolge bricht mit Ort ab.

use std::path::{Path, PathBuf};

use stk_adapters::fixture::generate;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

#[test]
fn all_fixtures_are_deterministic() {
    let mut n = 0;
    for e in std::fs::read_dir(fixtures()).expect("fixtures/") {
        let src = e.expect("Eintrag").path();
        if !src.to_string_lossy().ends_with(".cmds.jsonl") {
            continue;
        }
        let dir = tempfile::tempdir().expect("tmp");
        let a = generate(&src, &dir.path().join("a.stk")).expect("erste Erzeugung");
        let b = generate(&src, &dir.path().join("b.stk")).expect("zweite Erzeugung");
        assert_eq!(a, b, "{}", src.display());
        assert!(a.state.starts_with("b3:"));
        n += 1;
    }
    assert!(n >= 2, "fx-mini und fx-katalog erwartet");
}

#[test]
fn katalog_fixture_imports_both_catalogs() {
    let dir = tempfile::tempdir().expect("tmp");
    let r = generate(
        &fixtures().join("fx-katalog.cmds.jsonl"),
        &dir.path().join("k.stk"),
    )
    .expect("fx-katalog");
    let keys: Vec<&str> = r
        .catalogs
        .iter()
        .filter_map(|c| c.split(' ').next())
        .collect();
    assert_eq!(keys, ["test.eckig", "test.rund"]);
}

fn run_lines(lines: &str) -> Result<(), String> {
    let dir = tempfile::tempdir().expect("tmp");
    let src = dir.path().join("x.cmds.jsonl");
    std::fs::write(&src, lines).expect("schreiben");
    generate(&src, &dir.path().join("x.stk")).map(|_| ())
}

#[test]
fn errors_name_the_line() {
    let e = run_lines("# Kommentar\n{\"call\": \"level.create\", \"input\": {\"name\": \"EG\"}}\n")
        .expect_err("E_VALIDATION");
    assert!(
        e.contains("x.cmds.jsonl:2") && e.contains("E_VALIDATION"),
        "{e}"
    );
    let e = run_lines("{\"call\": \"session.info\", \"expect_error\": \"E_NOT_FOUND\"}\n")
        .expect_err("ok statt Fehler");
    assert!(e.contains("erwartet"), "{e}");
    let e = run_lines("{\"foo\": 1}\n").expect_err("unbekannt");
    assert!(e.contains("weder"), "{e}");
    let e = run_lines("kein json\n").expect_err("JSON");
    assert!(e.contains(":1:"), "{e}");
}

#[test]
fn existing_output_is_refused() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("da.stk");
    std::fs::write(&out, b"x").expect("schreiben");
    let e = generate(&fixtures().join("fx-mini.cmds.jsonl"), &out).expect_err("existiert");
    assert!(e.contains("existiert"), "{e}");
}
