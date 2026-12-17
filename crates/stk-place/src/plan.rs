//! `view.create_plan` (Paket 61): Grundriss oder Deckenspiegel eines Geschosses als Ansicht `PL-…`.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `level`, `kind` (`floor_plan`,
//! `ceiling_plan`), `name?`, `scale?` (`1:20`, `1:50`, `1:100`, `1:200`), `area?` {from, to},
//! `reference?`. Die Ansicht speichert nur ihre Einstellungen; gezeichnet wird bei jeder Ausgabe
//! neu aus dem Modell (`view.render_svg`, `pdf.export`), damit Pläne nie veralten.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::svg::{Area, DrawIn, draw};

/// Art der Ansicht.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlanKind {
    /// Grundriss (Blick nach unten, Schnitt über dem Boden).
    FloorPlan,
    /// Deckenspiegel (Lage der Installationen unter der Decke, von oben gesehen).
    CeilingPlan,
}

/// Massstab.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub enum PlanScale {
    #[serde(rename = "1:20")]
    S20,
    #[serde(rename = "1:50")]
    S50,
    #[serde(rename = "1:100")]
    S100,
    #[serde(rename = "1:200")]
    S200,
}

impl PlanScale {
    pub fn denominator(self) -> f64 {
        match self {
            PlanScale::S20 => 20.0,
            PlanScale::S50 => 50.0,
            PlanScale::S100 => 100.0,
            PlanScale::S200 => 200.0,
        }
    }
}

/// Ausschnitt als zwei Ecken (PointRef).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanArea {
    pub from: Value,
    pub to: Value,
}

/// Grundriss oder Deckenspiegel (kind) für Geschoss anlegen.
#[command(name = "view.create_plan", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["plan"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewCreatePlan {
    /// Geschoss, z. B. `level:EG`.
    #[schemars(length(min = 1))]
    pub level: String,
    pub kind: PlanKind,
    /// Name der Ansicht, eindeutig; ohne Angabe «<Geschoss> Grundriss» bzw. «… Deckenspiegel».
    #[schemars(length(min = 1, max = 200))]
    pub name: Option<String>,
    /// Massstab; Standard 1:50.
    pub scale: Option<PlanScale>,
    /// Ausschnitt; ohne Angabe alles auf dem Geschoss.
    pub area: Option<PlanArea>,
    /// Referenzschicht zeigen (Standard `true`).
    pub reference: Option<bool>,
    /// Planart im Plankopf: EIN Einlagen, MON Montage, AUS Ausführung, VOR Vorabzug.
    pub plan_type: Option<PlanType>,
    /// Index (Revision) im Plankopf, z. B. «A».
    #[schemars(length(min = 1, max = 5))]
    pub revision: Option<String>,
}

/// Planart (Plankopf), wie in Montageplänen üblich.
#[allow(clippy::upper_case_acronyms)]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub enum PlanType {
    EIN,
    MON,
    AUS,
    VOR,
}

impl Execute for ViewCreatePlan {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "view.create_plan läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Kleinstes Papierformat (quer, ISO A, 10 mm Rand je Seite), das den Ausschnitt fasst.
pub(crate) fn paper_for(w_mm: f64, h_mm: f64, scale: f64) -> Option<&'static str> {
    let (w, h) = (w_mm / scale + 20.0, h_mm / scale + 20.0);
    [
        ("A4", 297.0, 210.0),
        ("A3", 420.0, 297.0),
        ("A2", 594.0, 420.0),
        ("A1", 841.0, 594.0),
        ("A0", 1189.0, 841.0),
    ]
    .into_iter()
    .find(|(_, pw, ph)| (w <= *pw && h <= *ph) || (w <= *ph && h <= *pw))
    .map(|(n, _, _)| n)
}

/// Planer für `view.create_plan`.
#[derive(Debug, Default)]
pub struct ViewCreatePlanPlanner;

impl ExternalPlanner for ViewCreatePlanPlanner {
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
        let inp: ViewCreatePlan = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let area = inp.area.as_ref().map(|a| Area {
            from: a.from.clone(),
            to: a.to.clone(),
        });
        let reference = inp.reference.unwrap_or(true);
        let dr = draw(
            st,
            ctx.blobs,
            &DrawIn {
                level: &inp.level,
                area: area.as_ref(),
                labels: true,
                reference,
                plan: None,
                annotations: &[],
            },
        )?;
        let lid = stk_core::cmds::resolve(st, &inp.level, "/level")?;
        let level_sid = st
            .entity(&lid)
            .and_then(|e| e.short_id)
            .map(|s| s.to_string())
            .unwrap_or_else(|| lid.0.to_string());
        let kind_word = match inp.kind {
            PlanKind::FloorPlan => "Grundriss",
            PlanKind::CeilingPlan => "Deckenspiegel",
        };
        let name = inp
            .name
            .clone()
            .unwrap_or_else(|| format!("{} {kind_word}", dr.level));
        if st
            .entities
            .values()
            .any(|e| e.category == "view" && e.name.as_deref() == Some(&name))
        {
            return Err(CommandError::validation(
                "/name",
                &format!("Ansicht «{name}» gibt es schon"),
            )
            .hint("Anderen Namen angeben, z. B. mit Zusatz «Lüftung»."));
        }
        let scale = inp.scale.unwrap_or(PlanScale::S50);
        let (w, h) = (dr.hi[0] - dr.lo[0], dr.hi[1] - dr.lo[1]);
        let paper = paper_for(w, h, scale.denominator());
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("PL")?;
        let data = json!({
            "kind": inp.kind,
            "level": level_sid,
            "scale": scale,
            "area": inp.area.as_ref().map(|a| json!({"from": a.from, "to": a.to})),
            "reference": reference,
            "plan_type": inp.plan_type,
            "revision": inp.revision,
        });
        let mut components = BTreeMap::new();
        components.insert("view".to_string(), Component::new(1, data));
        let mut notes = Vec::new();
        if paper.is_none() {
            notes.push(
                "Ausschnitt passt auch auf A0 nicht: kleineren Massstab oder Ausschnitt wählen"
                    .to_string(),
            );
        }
        let sid_s = sid.to_string();
        Ok(Planned {
            ops: vec![Op::Create {
                id,
                short_id: Some(sid),
                category: "view".into(),
                name: Some(name.clone()),
                components,
                ref_model: None,
            }],
            result: json!({
                "id": sid_s,
                "name": name,
                "kind": inp.kind,
                "level": dr.level,
                "scale": scale,
                "extent": {"width": format!("{} mm", w.round()), "height": format!("{} mm", h.round())},
                "paper": paper,
                "counts": {"spaces": dr.count("space"), "walls": dr.count("wall"), "beams": dr.count("beam"),
                           "ducts": dr.count("duct"), "pipes": dr.count("pipe"), "fittings": dr.count("fitting"), "parts": dr.count("part")},
            }),
            notes,
            next: vec!["pdf_export".into(), "view_render_svg".into()],
            ..Default::default()
        })
    }
}
