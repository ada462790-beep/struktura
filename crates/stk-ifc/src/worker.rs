//! Supervisor für den IFC-Worker `workers/stk-ifcd` (A14, Paket 12).
//!
//! Der Worker ist ein eigener Python-Prozess mit IfcOpenShell (LGPL, nie im Kern gelinkt). Er spricht
//! JSON-Lines über stdin/stdout (Protokoll v1, siehe `workers/stk-ifcd/stk_ifcd.py`). Der Supervisor
//! startet ihn beim ersten Aufruf, setzt je Anfrage eine Frist und beendet ihn bei Absturz, EOF oder
//! Fristüberschreitung. Der Aufruf endet dann mit `E_WORKER_UNAVAILABLE` (wiederholbar); der nächste
//! Aufruf startet einen frischen Worker.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use serde_json::{Value, json};
use stk_catalog::{CommandError, ErrorCode, Extension};

/// Protokollversion, die dieser Supervisor spricht.
pub const PROTOCOL: u64 = 1;

/// Wie der Worker gestartet wird.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    /// Python-Interpreter (`STK_IFCD_PYTHON`, Standard `python3` bzw. `python` unter Windows).
    pub python: String,
    /// Pfad zu `stk_ifcd.py` (`STK_IFCD_SCRIPT`).
    pub script: PathBuf,
    /// Frist je Anfrage (`STK_IFCD_DEADLINE_S`, Standard 60 s).
    pub deadline: Duration,
    /// Frist für den Start bis zur `ready`-Zeile (Standard 30 s).
    pub start_deadline: Duration,
    /// Zusätzliche Umgebung, z. B. `STK_IFCD_TEST=1` für Absturz-Injektion in Tests.
    pub env: Vec<(String, String)>,
}

impl WorkerConfig {
    /// Konfiguration aus der Umgebung. Das Skript wird gesucht: `STK_IFCD_SCRIPT`, dann
    /// `stk-ifcd/stk_ifcd.py` neben der ausführbaren Datei, dann der Quellbaum (Entwicklung).
    pub fn from_env() -> Self {
        let python = std::env::var("STK_IFCD_PYTHON")
            .unwrap_or_else(|_| if cfg!(windows) { "python" } else { "python3" }.to_string());
        let script = std::env::var_os("STK_IFCD_SCRIPT")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|e| e.parent().map(|d| d.join("stk-ifcd").join("stk_ifcd.py")))
                    .filter(|p| p.is_file())
            })
            .unwrap_or_else(Self::source_script);
        let deadline = std::env::var("STK_IFCD_DEADLINE_S")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map_or(Duration::from_secs(60), Duration::from_secs);
        WorkerConfig {
            python,
            script,
            deadline,
            start_deadline: Duration::from_secs(30),
            env: Vec::new(),
        }
    }

    /// `workers/stk-ifcd/stk_ifcd.py` im Quellbaum.
    pub fn source_script() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../workers/stk-ifcd/stk_ifcd.py")
    }
}

#[derive(Debug)]
struct Running {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
}

impl Running {
    fn kill(mut self) -> String {
        let _ = self.child.kill();
        match self.child.wait() {
            Ok(s) => s
                .code()
                .map_or_else(|| "beendet".into(), |c| format!("Exit-Code {c}")),
            Err(_) => "unbekannt".into(),
        }
    }
}

#[derive(Debug, Default)]
struct State {
    running: Option<Running>,
    starts: u64,
    ifcopenshell: Option<String>,
}

/// Der IFC-Worker hinter [`Extension`]. Ein Prozess je Supervisor; Anfragen laufen nacheinander.
#[derive(Debug)]
pub struct IfcWorker {
    config: WorkerConfig,
    state: Mutex<State>,
}

fn unavailable(msg: impl Into<String>) -> CommandError {
    CommandError::new(ErrorCode::E_WORKER_UNAVAILABLE, msg)
        .hint("Der IFC-Worker wird beim nächsten Aufruf neu gestartet; Aufruf wiederholen.")
}

impl IfcWorker {
    pub fn new(config: WorkerConfig) -> Self {
        IfcWorker {
            config,
            state: Mutex::new(State::default()),
        }
    }

    /// Wie oft der Worker bisher gestartet wurde (für Tests und `session.info`).
    pub fn starts(&self) -> u64 {
        self.state.lock().map(|s| s.starts).unwrap_or(0)
    }

    /// Version von IfcOpenShell aus der `ready`-Zeile des laufenden oder letzten Workers.
    pub fn ifcopenshell_version(&self) -> Option<String> {
        self.state.lock().ok().and_then(|s| s.ifcopenshell.clone())
    }

    /// Prozess-ID des laufenden Workers.
    pub fn pid(&self) -> Option<u32> {
        self.state
            .lock()
            .ok()
            .and_then(|s| s.running.as_ref().map(|r| r.child.id()))
    }

    /// Beendet den Worker (z. B. nach Leerlauf). Der nächste Aufruf startet ihn neu.
    pub fn shutdown(&self) {
        if let Ok(mut s) = self.state.lock()
            && let Some(r) = s.running.take()
        {
            let _ = r.kill();
        }
    }

    fn spawn(&self, st: &mut State) -> Result<(), CommandError> {
        let c = &self.config;
        if !c.script.is_file() {
            return Err(
                unavailable(format!("IFC-Worker nicht gefunden: {}", c.script.display()))
                    .hint("STK_IFCD_SCRIPT auf workers/stk-ifcd/stk_ifcd.py setzen."),
            );
        }
        let mut cmd = Command::new(&c.python);
        cmd.arg("-I")
            .arg(&c.script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUNBUFFERED", "1");
        for (k, v) in &c.env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().map_err(|e| {
            unavailable(format!("IFC-Worker startet nicht ({}): {e}", c.python))
                .hint("Python mit workers/stk-ifcd/requirements.lock installieren oder STK_IFCD_PYTHON setzen.")
        })?;
        st.starts += 1;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(unavailable("IFC-Worker ohne stdin/stdout"));
        };
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("stk-ifcd-reader".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| unavailable(format!("Lesefaden: {e}")))?;
        let run = Running {
            child,
            stdin,
            lines: rx,
            next_id: 1,
        };
        let ready = match run.lines.recv_timeout(c.start_deadline) {
            Ok(l) => serde_json::from_str::<Value>(&l).unwrap_or(Value::Null),
            Err(RecvTimeoutError::Timeout) => {
                run.kill();
                return Err(unavailable(format!(
                    "IFC-Worker meldet sich nicht innert {} s",
                    c.start_deadline.as_secs()
                )));
            }
            Err(RecvTimeoutError::Disconnected) => {
                let how = run.kill();
                return Err(unavailable(format!(
                    "IFC-Worker beim Start beendet ({how}); fehlt IfcOpenShell?"
                ))
                .hint("Python mit workers/stk-ifcd/requirements.lock installieren oder STK_IFCD_PYTHON setzen."));
            }
        };
        if ready["ready"] != json!(true) || ready["protocol"].as_u64() != Some(PROTOCOL) {
            run.kill();
            return Err(unavailable(format!(
                "IFC-Worker spricht Protokoll {}, erwartet {PROTOCOL}",
                ready["protocol"]
            )));
        }
        st.ifcopenshell = ready["ifcopenshell"].as_str().map(str::to_string);
        st.running = Some(run);
        Ok(())
    }
}

impl Extension for IfcWorker {
    fn call(&self, method: &str, params: Value) -> Result<Value, CommandError> {
        self.call_with_deadline(method, params, self.config.deadline)
    }

    fn call_with_deadline(
        &self,
        method: &str,
        params: Value,
        deadline: Duration,
    ) -> Result<Value, CommandError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| CommandError::internal("IFC-Worker-Sperre vergiftet"))?;
        if st.running.is_none() {
            self.spawn(&mut st)?;
        }
        let Some(run) = st.running.as_mut() else {
            return Err(unavailable("IFC-Worker nicht gestartet"));
        };
        let id = run.next_id;
        run.next_id += 1;
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        let sent = run
            .stdin
            .write_all(line.as_bytes())
            .and_then(|()| run.stdin.write_all(b"\n"))
            .and_then(|()| run.stdin.flush());
        if sent.is_err() {
            let how = st.running.take().map(Running::kill).unwrap_or_default();
            return Err(unavailable(format!("IFC-Worker abgestürzt ({how})")));
        }
        loop {
            let Some(run) = st.running.as_mut() else {
                return Err(unavailable("IFC-Worker nicht gestartet"));
            };
            match run.lines.recv_timeout(deadline) {
                Ok(l) => {
                    let Ok(resp) = serde_json::from_str::<Value>(&l) else {
                        continue; // fremde Ausgabe (z. B. Warnung einer Bibliothek) überspringen
                    };
                    if resp["id"].as_u64() != Some(id) {
                        continue;
                    }
                    if resp["ok"] == json!(true) {
                        return Ok(resp["result"].clone());
                    }
                    let code = resp["error"]["code"]
                        .as_str()
                        .and_then(ErrorCode::from_code)
                        .unwrap_or(ErrorCode::E_INTERNAL);
                    let msg = resp["error"]["message"]
                        .as_str()
                        .unwrap_or("Fehler im IFC-Worker")
                        .to_string();
                    return Err(CommandError::new(code, msg));
                }
                Err(RecvTimeoutError::Timeout) => {
                    st.running.take().map(Running::kill);
                    return Err(unavailable(format!(
                        "IFC-Worker antwortet nicht innert {} s und wurde beendet",
                        deadline.as_secs()
                    )));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let how = st.running.take().map(Running::kill).unwrap_or_default();
                    return Err(unavailable(format!("IFC-Worker abgestürzt ({how})")));
                }
            }
        }
    }
}

impl Drop for IfcWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}
