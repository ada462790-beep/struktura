//! `annotation.place` (Paket 70): Freitext, Hinweis-Box oder Etappenlinie in einer Planansicht.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `view` (`PL-…`), `kind` (`text`, `note`,
//! `stage_line`), `at` (PointRef), `to?` (PointRef, nur `stage_line`), `text?`. Vorbild sind die
//! Montagepläne: rote Box «WICHTIG …» mit Hinweisen für die Monteure, rote strichpunktierte Linie
//! zwischen Bauetappen mit Beschriftung. Anmerkungen gehören zur Ansicht und stehen in ihrer
//! Komponente `view` unter `annotations`; angesprochen werden sie als `PL-0001.annotation[1]`.
//! Der Text ist Planinhalt und wird nie als Anweisung gelesen (K09).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::scene::Scene;

/// Art der Anmerkung.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationKind {
    /// Freitext (schwarz).
    Text,
    /// Hinweis-Box: roter Rahmen mit Text, Zeilen mit `\n` getrennt.
    Note,
    /// Etappenlinie: rote strichpunktierte Linie von `at` nach `to`, Text in der Mitte.
    StageLine,
}

/// Freitext, Hinweis-Box oder Etappenlinie in einer Planansicht platzieren.
#[command(name = "annotation.place", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I2", profiles = [], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnotationPlace {
    /// Planansicht aus `view.create_plan`, z. B. `PL-0001`.
    #[schemars(length(min = 1))]
    pub view: String,
    pub kind: AnnotationKind,
    /// Lage (PointRef, C §6.0): Text-Mitte, linke obere Ecke der Box bzw. Anfang der Linie.
    pub at: Value,
    /// Ende der Etappenlinie (PointRef); nur bei `stage_line`.
    pub to: Option<Value>,
    /// Text; bei `text` und `note` nötig, bei `stage_line` die Beschriftung (z. B. «Etappe 1 | Etappe 2»).
    #[schemars(length(min = 1, max = 500))]
    pub text: Option<String>,
}

impl Execute for AnnotationPlace {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "annotation.place läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Planer für `annotation.place`.
#[derive(Debug, Default)]
pub struct AnnotationPlacePlanner;

impl ExternalPlanner for AnnotationPlacePlanner {
    fn prepare(
        &self,
        _: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        Ok(Box::new(()))
    }

    fn wants_blobs(&self) -> bool {
        true
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: AnnotationPlace = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let vid = stk_core::cmds::resolve(st, &inp.view, "/view")?;
        let ve = st
            .entity(&vid)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        let Some(vc) = ve.components.get("view").filter(|_| ve.category == "view") else {
            return Err(CommandError::validation(
                "/view",
                &format!("«{}» ist keine Planansicht", inp.view),
            )
            .suggest(
                "view.create_plan",
                json!({"level": "level:EG", "kind": "floor_plan"}),
            ));
        };
        let text = inp.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
        if text.is_none() && inp.kind != AnnotationKind::StageLine {
            return Err(CommandError::validation(
                "/text",
                "Text fehlt (bei «text» und «note» nötig)",
            )
            .hint("z. B. {\"text\": \"WICHTIG: Kanäle vor Montage mit Bauleitung abstimmen\"}"));
        }
        let scene = Scene::new(st, ctx.blobs);
        let (a, _) = scene.point(&inp.at, "/at")?;
        let to = match (inp.kind, &inp.to) {
            (AnnotationKind::StageLine, None) => {
                return Err(CommandError::validation(
                    "/to",
                    "Etappenlinie braucht einen Endpunkt «to»",
                )
                .hint("z. B. {\"to\": {\"intersect\": [\"grid:D\", \"grid:3\"]}}"));
            }
            (AnnotationKind::StageLine, Some(t)) => {
                let (b, _) = scene.point(t, "/to")?;
                if ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt() < 0.01 {
                    return Err(CommandError::validation(
                        "/to",
                        "Anfang und Ende der Etappenlinie fallen zusammen",
                    ));
                }
                Some([b[0] * 1000.0, b[1] * 1000.0])
            }
            (_, Some(_)) => {
                return Err(CommandError::validation(
                    "/to",
                    "«to» gibt es nur bei «stage_line»",
                ));
            }
            (_, None) => None,
        };
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let mut list: Vec<Value> = vc.data["annotations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let n = list
            .iter()
            .filter_map(|x| x["n"].as_u64())
            .max()
            .unwrap_or(0)
            + 1;
        let sid = ve
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| vid.0.to_string());
        // ohne null-Felder: null in Komponentendaten heisst «Feld fehlt»
        let mut item = json!({
            "n": n,
            "kind": inp.kind,
            "at": [r1(a[0] * 1000.0), r1(a[1] * 1000.0)],
        });
        if let Some(b) = to {
            item["to"] = json!([r1(b[0]), r1(b[1])]);
        }
        if let Some(t) = text {
            item["text"] = json!(t);
        }
        list.push(item.clone());
        let patch = json!({"annotations": list});
        let ref_ = format!("{sid}.annotation[{n}]");
        Ok(Planned {
            ops: vec![Op::Set {
                id: vid,
                key: "view".into(),
                post: Component::new(vc.v, stk_core::ops::merge_patch(&vc.data, &patch))
                    .hash("view"),
                pre: vc.hash("view"),
                patch,
            }],
            result: json!({"id": ref_, "view": sid, "annotation": item}),
            next: vec!["pdf_export".into()],
            ..Default::default()
        })
    }
}
