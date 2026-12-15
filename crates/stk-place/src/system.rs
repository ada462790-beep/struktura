//! Anlage und Teilsystem anlegen (Paket 21, B-8.2.2). Eingabefelder freigegeben vom Auftraggeber
//! am 15.12.2026: `system.create {name, medium, classification?}`,
//! `system.create_subsystem {system, kind, name, design_temp?, tightness?}`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

/// Medium einer Anlage (B-8.2.2).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Medium {
    Air,
    Water,
    Glycol,
    Refrigerant,
    Wastewater,
    DrinkingWater,
}

/// Art eines Teilsystems: Luftarten (Lüftung) bzw. Vorlauf/Rücklauf (Rohrnetze, B-8.24;
/// VL/RL/KON von Claude am 15.12.2026 im Auftrag «alles selber» ergänzt).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub enum SubsystemKind {
    #[serde(rename = "ZUL")]
    Zul,
    #[serde(rename = "ABL")]
    Abl,
    #[serde(rename = "AUL")]
    Aul,
    #[serde(rename = "FOL")]
    Fol,
    #[serde(rename = "UML")]
    Uml,
    #[serde(rename = "VL")]
    Vl,
    #[serde(rename = "RL")]
    Rl,
    /// Kondensat (C §6.0.4, Beispiel `system:KON-1`).
    #[serde(rename = "KON")]
    Kon,
}

/// Dichtheitsklasse (B-8.10.3).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub enum Tightness {
    A,
    B,
    C,
    D,
}

/// Legt eine Anlage an (Lüftung, Heizung, Kälte, Sanitär).
#[command(name = "system.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_rechnen", "lueftung_planen", "hlk"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SystemCreate {
    /// Name der Anlage, eindeutig im Projekt (z. B. «Lüftung Wohnen»).
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    /// Medium: air, water, glycol, refrigerant, wastewater, drinking_water.
    pub medium: Medium,
    /// Klassifikation als Codes (F09), z. B. {"bkp": "244"}.
    pub classification: Option<BTreeMap<String, String>>,
}

/// Legt ein Teilsystem einer Anlage an (ZUL/ABL/AUL/FOL/UML bzw. VL/RL/KON).
#[command(name = "system.create_subsystem", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_rechnen", "lueftung_planen", "hlk"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SystemCreateSubsystem {
    /// Anlage (Kurz-ID `AN-…` oder `system:<Name>`).
    #[schemars(length(min = 1))]
    pub system: String,
    /// Art: ZUL, ABL, AUL, FOL, UML (Luft) bzw. VL, RL, KON (Rohrnetze).
    pub kind: SubsystemKind,
    /// Name, eindeutig im Projekt (z. B. «ZUL-1»); Ansprache dann `subsystem:ZUL-1`.
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    /// Auslegungstemperatur, z. B. "20 °C" (F10).
    pub design_temp: Option<String>,
    /// Dichtheitsklasse A–D.
    pub tightness: Option<Tightness>,
}

impl Execute for SystemCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "system.create läuft nur über die Sitzung (Session::call)",
        ))
    }
}

impl Execute for SystemCreateSubsystem {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "system.create_subsystem läuft nur über die Sitzung (Session::call)",
        ))
    }
}

fn name_taken(ctx: &PlanCtx<'_>, category: &str, name: &str) -> bool {
    ctx.state
        .entities
        .values()
        .any(|e| e.category == category && e.name.as_deref() == Some(name))
}

fn parse_temp(s: &str) -> Result<f64, CommandError> {
    let t = s
        .trim()
        .trim_end_matches("°C")
        .trim_end_matches("° C")
        .trim();
    t.replace('−', "-").parse::<f64>().map_err(|_| {
        CommandError::new(ErrorCode::E_UNIT, format!("«{s}» ist keine Temperatur"))
            .field("/design_temp")
            .hint("z. B. \"20 °C\"")
    })
}

/// Planer für `system.create`.
#[derive(Debug, Default)]
pub struct SystemCreatePlanner;

impl ExternalPlanner for SystemCreatePlanner {
    fn prepare(
        &self,
        _: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        Ok(Box::new(()))
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: SystemCreate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if name_taken(ctx, "system", &inp.name) {
            return Err(CommandError::validation(
                "/name",
                &format!("Anlage «{}» gibt es schon", inp.name),
            )
            .suggest("model.query", json!({"where": "e.category == 'system'"})));
        }
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("AN")?;
        let mut data = json!({"medium": inp.medium});
        if let Some(c) = &inp.classification {
            data["classification"] = json!(c);
        }
        let mut components = BTreeMap::new();
        components.insert("plant".to_string(), Component::new(1, data));
        Ok(Planned {
            ops: vec![Op::Create {
                id,
                short_id: Some(sid),
                category: "system".into(),
                name: Some(inp.name.clone()),
                components,
                ref_model: None,
            }],
            result: json!({"id": sid.to_string(), "name": inp.name}),
            next: vec!["system_create_subsystem".into()],
            ..Default::default()
        })
    }
}

/// Planer für `system.create_subsystem`.
#[derive(Debug, Default)]
pub struct SubsystemCreatePlanner;

impl ExternalPlanner for SubsystemCreatePlanner {
    fn prepare(
        &self,
        _: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        Ok(Box::new(()))
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: SystemCreateSubsystem = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let plant = stk_core::cmds::resolve(ctx.state, &inp.system, "/system")?;
        let pe = ctx
            .state
            .entity(&plant)
            .ok_or_else(|| CommandError::internal("Anlage fehlt"))?;
        if pe.category != "system" {
            return Err(CommandError::validation(
                "/system",
                &format!("«{}» ist keine Anlage", inp.system),
            )
            .suggest("system.create", json!({"name": "Lüftung", "medium": "air"})));
        }
        let medium = pe.components.get("plant").map(|c| c.data["medium"].clone());
        let air = medium == Some(json!("air"));
        let pipe_kind = matches!(
            inp.kind,
            SubsystemKind::Vl | SubsystemKind::Rl | SubsystemKind::Kon
        );
        if air && pipe_kind {
            return Err(CommandError::validation(
                "/kind",
                "VL/RL/KON gibt es nur in Rohrnetz-Anlagen (Medium nicht «air»)",
            ));
        }
        if !air && !pipe_kind {
            return Err(CommandError::validation(
                "/kind",
                "ZUL/ABL/AUL/FOL/UML gibt es nur in Anlagen mit Medium «air»",
            ));
        }
        if name_taken(ctx, "subsystem", &inp.name) {
            return Err(CommandError::validation(
                "/name",
                &format!("Teilsystem «{}» gibt es schon", inp.name),
            ));
        }
        let mut data = json!({"kind": inp.kind});
        if let Some(t) = &inp.design_temp {
            data["design_temp"] = json!({"value": parse_temp(t)?, "unit": "°C"});
        }
        if let Some(t) = inp.tightness {
            data["tightness"] = json!(t);
        }
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("SY")?;
        let mut components = BTreeMap::new();
        components.insert("subsystem".to_string(), Component::new(1, data));
        let rel = Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "part_of".into(),
            from: id,
            from_part: None,
            to: plant,
            to_part: None,
            attrs: None,
        };
        Ok(Planned {
            ops: vec![
                Op::Create {
                    id,
                    short_id: Some(sid),
                    category: "subsystem".into(),
                    name: Some(inp.name.clone()),
                    components,
                    ref_model: None,
                },
                rel,
            ],
            result: json!({"id": sid.to_string(), "name": inp.name, "system": pe.short_id.map(|s| s.to_string())}),
            next: vec!["duct_create_polyline".into()],
            ..Default::default()
        })
    }
}
