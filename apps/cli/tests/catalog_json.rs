//! `generated/catalog.json` ist aktuell (alle implementierten Befehle sind gelinkt).
//! Neu erzeugen mit `cargo xtask regen`.

use std::path::PathBuf;

#[test]
fn catalog_json_is_current() {
    // Bezug auf stk-core, damit dessen Befehle gelinkt und registriert sind.
    assert_eq!(stk_core::cmds::order_from_name("EG"), Some(0));
    // Ebenso die Befehle aus stk-ifc (über die Adapter, `ifc.inspect`).
    let _attach: fn(&mut stk_core::Session<stk_adapters::SystemClock>) =
        stk_adapters::attach_workers::<stk_adapters::SystemClock>;
    let export = stk_catalog::Catalog::export();
    assert!(
        export["implemented"].as_u64().unwrap_or(0) >= 8,
        "{}",
        export["implemented"]
    );
    let text = serde_json::to_string_pretty(&export).expect("json") + "\n";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../generated/catalog.json");
    let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        on_disk == text,
        "generated/catalog.json ist veraltet: `cargo xtask regen` ausführen"
    );
}
