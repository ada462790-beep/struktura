//! Job-Muster (C §1.7) und Planer ausserhalb von `stk-core` (z. B. `ifc.import` in `stk-ifc`).
//!
//! Ein externer Planer hat zwei Teile: `prepare` ist langsam, läuft in einem eigenen Thread und hat
//! keinen Modellzugriff (er spricht nur mit Hilfsprozessen, A14); `plan` ist schnell, läuft in der
//! Sitzung und erzeugt die Ops wie jeder andere Befehl. So bleibt der Schreibpfad einer (A01):
//! Changeset → Vorschlag → Model Actor.

use std::any::Any;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use stk_catalog::{CommandError, Services};

use crate::cmds::{PlanCtx, Planned};

/// Vorbereitete Daten eines externen Planers (z. B. die gelesenen IFC-Objekte).
pub type Prepared = Box<dyn Any + Send>;

/// Fortschritt eines Jobs, vom Job-Thread geschrieben.
#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub phase: String,
    pub done: u64,
    pub total: Option<u64>,
    pub message: Option<String>,
}

/// Geteilter Fortschritt.
#[derive(Debug, Clone, Default)]
pub struct ProgressHandle(pub Arc<Mutex<Progress>>);

impl ProgressHandle {
    pub fn set(&self, phase: &str, done: u64, total: Option<u64>) {
        if let Ok(mut p) = self.0.lock() {
            p.phase = phase.into();
            p.done = done;
            p.total = total;
        }
    }

    pub fn get(&self) -> Progress {
        self.0.lock().map(|p| p.clone()).unwrap_or_default()
    }
}

/// Planer für einen Befehl, der nicht in `stk-core` liegt.
pub trait ExternalPlanner: Send + Sync {
    /// Langsamer Teil ohne Modellzugriff. `input` ist die eigene Eingabe ohne gemeinsame Felder.
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        progress: &ProgressHandle,
    ) -> Result<Prepared, CommandError>;

    /// Schneller Teil: Ops aus den vorbereiteten Daten.
    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError>;

    /// `true`: Der Befehl ändert nichts im Modell, sondern etwas daneben (z. B. die
    /// Bürobibliothek, A25). Dann gibt es weder Ops noch Vorschlag: ohne `apply` nur den Bericht
    /// aus `plan`, mit `apply` (und ohne `dry_run`) zusätzlich [`ExternalPlanner::commit`].
    fn outside_model(&self) -> bool {
        false
    }

    /// `true`: `plan` braucht die Meshes der Referenzschicht (Höhenbezug, Kollision). Die Sitzung
    /// lädt dann alle Netz-Blobs (`ref_geometry`, `geometry`) des Stands vor und reicht sie über `PlanCtx::blobs`.
    fn wants_blobs(&self) -> bool {
        false
    }

    /// Schreibt den Seiteneffekt ausserhalb des Modells. `result` ist das Ergebnis von `plan`.
    fn commit(
        &self,
        _input: &Value,
        _result: &Value,
        _services: &Services,
    ) -> Result<Value, CommandError> {
        Ok(Value::Null)
    }
}

/// Wie lange ein Befehl mit «Job ja» höchstens auf das Ergebnis wartet (C §1.7).
pub const SYNC_WAIT: Duration = Duration::from_secs(5);

/// Ein laufender oder fertiger Job der Sitzung.
pub(crate) struct Job {
    pub command: String,
    pub version: u32,
    pub input: Value,
    pub rx: Option<Receiver<Result<Prepared, CommandError>>>,
    pub progress: ProgressHandle,
    /// Hülle bzw. Fehler-Envelope nach Abschluss.
    pub outcome: Option<Result<Value, Value>>,
}

pub(crate) enum Poll {
    Running,
    Ready(Result<Prepared, CommandError>),
}

impl Job {
    /// Wartet höchstens `wait` auf den vorbereitenden Teil.
    pub fn poll(&mut self, wait: Duration) -> Poll {
        let Some(rx) = &self.rx else {
            return Poll::Running;
        };
        let r = if wait.is_zero() {
            rx.try_recv().map_err(|e| match e {
                std::sync::mpsc::TryRecvError::Empty => RecvTimeoutError::Timeout,
                std::sync::mpsc::TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
            })
        } else {
            rx.recv_timeout(wait)
        };
        match r {
            Ok(v) => {
                self.rx = None;
                Poll::Ready(v)
            }
            Err(RecvTimeoutError::Timeout) => Poll::Running,
            Err(RecvTimeoutError::Disconnected) => {
                self.rx = None;
                Poll::Ready(Err(CommandError::new(
                    stk_catalog::ErrorCode::E_JOB_FAILED,
                    "Job-Thread ist ohne Ergebnis beendet",
                )))
            }
        }
    }

    pub fn running_envelope(&self, job_id: &str) -> Value {
        let p = self.progress.get();
        json!({
            "ok": true, "status": "running", "job_id": job_id, "command": self.command,
            "progress": {"phase": p.phase, "done": p.done, "total": p.total},
            "message": p.message, "poll": "job_status"
        })
    }
}

/// Lesebefehl ausserhalb von `stk-core`, der mehr als den Snapshot braucht (z. B. Blobs der
/// Referenzschicht für `model.snap_points`). Rechnet nur, schreibt nie (A01).
pub trait ExternalReader: Send + Sync {
    fn read(
        &self,
        input: Value,
        snapshot: &stk_model::Snapshot,
        blobs: &dyn Fn(&stk_model::Hash) -> Option<Vec<u8>>,
        services: &Services,
    ) -> Result<Value, CommandError>;
}
