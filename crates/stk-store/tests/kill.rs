//! Kill-Test (Paket 7, Abnahme): 1'000 Übernahmen mit zufälligem SIGKILL, kein gemeldetes
//! Changeset geht verloren, die Datei bleibt konsistent, eine zweite Instanz liest.
//! Der Zufall ist geseedet, damit ein Fehlschlag reproduzierbar ist.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use stk_store::{MAIN_VARIANT, Mode, Store};

const TARGET: i64 = 1000;

fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[test]
fn thousand_accepts_with_random_sigkill() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("kill.stk");
    let bin = env!("CARGO_BIN_EXE_stk-store-killtest");
    let mut seed = 0x5354_524B_u64;
    let mut confirmed: i64 = 0;
    let mut kills = 0;
    let deadline = Instant::now() + Duration::from_secs(300);

    while confirmed < TARGET {
        assert!(Instant::now() < deadline, "Kill-Test zu langsam");
        // Sperre einer getöteten Instanz ist verwaist und wird übernommen (gleicher Rechner).
        let mut child = Command::new(bin)
            .arg(&path)
            .arg((TARGET - confirmed).to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn");
        let stdout = child.stdout.take().expect("stdout");
        let kill_after = 1 + next(&mut seed) % 120;
        let mut seen = 0;
        for line in BufReader::new(stdout).lines() {
            let line = line.expect("line");
            let rev: i64 = line
                .strip_prefix("ok ")
                .expect("format")
                .parse()
                .expect("rev");
            assert_eq!(rev, confirmed + 1, "Lücke in den Revisionen");
            confirmed = rev;
            seen += 1;
            if seen == kill_after && confirmed < TARGET {
                child.kill().expect("SIGKILL");
                kills += 1;
                break;
            }
        }
        let _ = child.wait();

        // Nach jedem Abbruch: zweite Instanz liest, nichts Gemeldetes fehlt.
        let r = Store::open(&path, Mode::Read).expect("Leser");
        let head = r.head_rev(&MAIN_VARIANT).expect("head");
        assert!(
            head >= confirmed,
            "verloren: gemeldet {confirmed}, Datei {head}"
        );
        confirmed = head; // eine Übernahme kann vor der Meldung committet sein
    }

    assert!(kills >= 5, "zu wenige Abbrüche: {kills}");
    let r = Store::open(&path, Mode::Read).expect("Leser");
    assert_eq!(r.integrity_check().expect("ic"), "ok");
    assert_eq!(
        r.changeset_count().expect("n"),
        r.head_rev(&MAIN_VARIANT).expect("head")
    );
    assert_eq!(
        r.verify_audit().expect("audit"),
        r.changeset_count().expect("n")
    );
}
