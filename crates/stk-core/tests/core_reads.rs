//! Paket 10: die zwölf neuen `core`-Befehle über die Sitzung. Kontrakttests nach B-12.2.1
//! (1) Beispiele der Doku laufen, (2) lesende Aufrufe ändern nichts, (5) Stufe, dazu Fehlerpfade.

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

const TWELVE: [&str; 12] = [
    "session.info",
    "command.execute",
    "job.status",
    "job.result",
    "model.summary",
    "model.query",
    "model.get",
    "model.resolve",
    "proposal.create",
    "proposal.list",
    "proposal.show",
    "proposal.status",
];

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

/// Fixture wie Paket 9: EG (GE-0001) übernommen (VS-0001), offener Vorschlag VS-0002 «1.OG»
/// (reserviert GE-0002).
fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let mut s =
        Session::create(&path, "PR-0001", clock(), 7, Principal::human("u:mk")).expect("create");
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    s.call(
        "level.create",
        json!({"name": "1.OG", "storey_height": "3000 mm"}),
    )
    .expect("1.OG");
    s
}

fn code(e: &Value) -> &str {
    e["error"]["code"].as_str().unwrap_or("")
}

#[test]
fn contract_1_examples_run_on_fixture() {
    for name in TWELVE {
        let e = Catalog::get(name).unwrap_or_else(|| panic!("{name} nicht registriert"));
        let exs = contract::doc_examples(e).unwrap_or_else(|err| panic!("{name}: {err}"));
        for (i, ex) in exs.iter().enumerate() {
            assert_eq!(ex.tool, name.replace('.', "_"), "{name} Beispiel {i}");
            schema::validate(&(e.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{name} Beispiel {i}: {v:?}"));
            let dir = tempfile::tempdir().expect("tmp");
            let mut s = fixture(&dir);
            let got = s.call(name, ex.input.clone());
            let expected_ok = ex.output.as_ref().is_none_or(|o| o["ok"] != json!(false));
            match (got, expected_ok) {
                (Ok(env), true) => {
                    assert_eq!(env["ok"], true, "{name} {i}");
                    // Jeder Schlüssel des dokumentierten `result` kommt in der Antwort vor.
                    if let Some(Value::Object(want)) = ex.output.as_ref().map(|o| &o["result"]) {
                        for k in want.keys() {
                            assert!(
                                env["result"].get(k).is_some(),
                                "{name} Beispiel {i}: result.{k} fehlt in {env}"
                            );
                        }
                    }
                }
                (Err(env), false) => {
                    let want = ex.output.as_ref().map(|o| &o["error"]["code"]);
                    assert_eq!(Some(&env["error"]["code"]), want, "{name} {i}");
                }
                (other, _) => panic!("{name} Beispiel {i}: unerwartet {other:?}"),
            }
        }
    }
}

#[test]
fn contract_2_reads_change_nothing() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let (h, n) = (s.state_hash(), s.actor().changeset_count().expect("n"));
    for (name, input) in [
        ("session.info", json!({})),
        ("model.summary", json!({"scope": "project"})),
        ("model.query", json!({})),
        ("model.get", json!({"refs": ["GE-0001"]})),
        ("model.resolve", json!({"ref": "GE-0001"})),
        ("proposal.list", json!({})),
        ("proposal.show", json!({"proposal": "VS-0002"})),
        ("proposal.status", json!({"proposal": "VS-0002"})),
        (
            "command.execute",
            json!({"command": "model.get", "input": {"refs": ["GE-0001"]}}),
        ),
    ] {
        s.call(name, input)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            (s.state_hash(), s.actor().changeset_count().expect("n")),
            (h, n),
            "{name}"
        );
    }
}

#[test]
fn contract_5_permission() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    s.principal = Principal::agent("claude", "lesen");
    let e = s
        .call("proposal.create", json!({"title": "x"}))
        .expect_err("lesen");
    assert_eq!(code(&e), "E_PERMISSION");
    // Über command.execute gilt die Stufe des Zielbefehls.
    let e = s
        .call(
            "command.execute",
            json!({"command": "proposal.create", "input": {"title": "x"}}),
        )
        .expect_err("lesen");
    assert_eq!(code(&e), "E_PERMISSION");
    // Lesen geht.
    s.call("model.summary", json!({"scope": "project"}))
        .expect("lesen");
}

#[test]
fn proposal_create_bundles_commands() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let p = s
        .call("proposal.create", json!({"title": "Obergeschosse"}))
        .expect("create");
    let id = p["proposal"]["id"].as_str().expect("id").to_string();
    assert_eq!(id, "VS-0003");
    for n in ["2.OG", "3.OG"] {
        let r = s
            .call(
                "level.create",
                json!({"name": n, "storey_height": "3000 mm", "proposal_id": id}),
            )
            .expect(n);
        assert_eq!(r["proposal"]["id"], json!(id));
    }
    let show = s
        .call("proposal.show", json!({"proposal": id}))
        .expect("show");
    assert_eq!(show["result"]["title"], "Obergeschosse");
    assert_eq!(show["result"]["diff"]["created"], 2);
    let list = s
        .call("proposal.list", json!({"status": "pending"}))
        .expect("list");
    assert_eq!(list["result"]["total"], 2, "{list}");
    let e = s
        .call("proposal.create", json!({"title": "x", "apply": true}))
        .expect_err("apply");
    assert_eq!(code(&e), "E_VALIDATION");
}

#[test]
fn query_paginates_with_stale_cursor() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    s.call(
        "level.create",
        json!({"stack": {"from": "1.OG", "to": "4.OG", "storey_height": ["3000 mm"]}, "fbok": "3000 mm", "apply": true}),
    )
    .expect("stack");
    let a = s
        .call(
            "model.query",
            json!({"filter": {"category": "level"}, "limit": 2, "fields": ["/id"]}),
        )
        .expect("q");
    assert_eq!(a["result"]["total"], 5, "{a}");
    assert_eq!(a["result"]["returned"], 2);
    assert_eq!(
        a["result"]["items"],
        json!([{"id": "GE-0001"}, {"id": "GE-0003"}])
    );
    assert_eq!(a["result"]["facets"]["category"]["level"], 5);
    let cur = a["result"]["next_cursor"]
        .as_str()
        .expect("cursor")
        .to_string();
    let b = s
        .call(
            "model.query",
            json!({"filter": {"category": "level"}, "limit": 2, "cursor": cur}),
        )
        .expect("q2");
    assert_eq!(b["result"]["items"][0]["id"], "GE-0004");
    // Neuer Stand → Cursor veraltet.
    s.call(
        "entity.set",
        json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}, "apply": true}),
    )
    .expect("set");
    let e = s
        .call("model.query", json!({"cursor": cur}))
        .expect_err("stale");
    assert_eq!(code(&e), "E_CURSOR_STALE");
    // CEL-Nachfilter (Paket 14): gültig → Treffer, ungültig → E_VALIDATION auf /where.
    let r = s
        .call(
            "model.query",
            json!({"where": "has(e.level) && e.name != 'EG'"}),
        )
        .expect("cel");
    let all = s
        .call("model.query", json!({"filter": {"category": "level"}}))
        .expect("alle");
    assert_eq!(
        r["result"]["total"].as_u64(),
        all["result"]["total"].as_u64().map(|n| n - 1)
    );
    let e = s
        .call("model.query", json!({"where": "e.level.order >"}))
        .expect_err("cel");
    assert_eq!(
        (code(&e), e["error"]["field"].as_str()),
        ("E_VALIDATION", Some("/where"))
    );
    let summary = s
        .call("model.summary", json!({"scope": "project"}))
        .expect("summary");
    let text = summary["result"]["text"].as_str().expect("text");
    assert!(
        text.contains("GE-0001 EG ±0.00 | GE-0003 1.OG 3.00 | GE-0004 2.OG 6.00"),
        "{text}"
    );
    assert!(
        text.ends_with(&format!("Stand {}", s.actor().head())),
        "{text}"
    );
}

#[test]
fn resolve_and_get_errors_help_the_agent() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let r = s
        .call("model.resolve", json!({"ref": "GE-0001.fbok"}))
        .expect("part");
    assert_eq!(r["result"]["canonical"], "GE-0001.fbok");
    assert_eq!(r["result"]["part"], "fbok");
    let e = s
        .call("model.resolve", json!({"ref": "level:E"}))
        .expect_err("unbekannt");
    assert_eq!(code(&e), "E_NOT_FOUND");
    assert!(
        e["error"]["hint"]
            .as_str()
            .unwrap_or("")
            .contains("level:EG"),
        "{e}"
    );
    // Auch die interne ID (UUID) ist eine gültige Referenz (A07, C §1.3).
    let uuid = s
        .actor()
        .snapshot()
        .state
        .entities
        .values()
        .find(|e| e.short_id.map(|x| x.to_string()).as_deref() == Some("GE-0001"))
        .map(|e| e.id.0.to_string())
        .expect("GE-0001");
    let g = s.call("model.get", json!({"refs": [uuid]})).expect("uuid");
    assert_eq!(g["result"]["items"][0]["id"], "GE-0001");
    let e = s
        .call("model.get", json!({"refs": ["GE-0001", "GE-0099"]}))
        .expect_err("fehlt");
    assert_eq!(
        (code(&e), e["error"]["field"].as_str()),
        ("E_NOT_FOUND", Some("/refs/1"))
    );
    let e = s
        .call(
            "command.execute",
            json!({"command": "model.get", "input": {"refs": []}}),
        )
        .expect_err("leer");
    assert_eq!(code(&e), "E_VALIDATION");
    assert!(
        e["error"]["field"]
            .as_str()
            .unwrap_or("")
            .starts_with("/input"),
        "{e}"
    );
    let e = s
        .call(
            "command.execute",
            json!({"command": "command.execute", "input": {}}),
        )
        .expect_err("rekursiv");
    assert_eq!(code(&e), "E_VALIDATION");
    let e = s
        .call("session.info", json!({"session_id": "ses_fremd"}))
        .expect_err("fremde Sitzung");
    assert_eq!(code(&e), "E_SESSION_EXPIRED");
    let sid = s.session_id.clone();
    let info = s
        .call("session.info", json!({"session_id": sid}))
        .expect("info");
    assert_eq!(info["result"]["project"], "PR-0001");
}
