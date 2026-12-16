//! `ahu.place` (Paket 73): Lüftungsgerät aus dem Katalog setzen und seine Anschlüsse den
//! Teilsystemen zuordnen.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026; C nennt für `ahu.place` keine Felder):
//! `type` (TypeRef, Katalogkategorie `equipment`), `size` (SizeSpec), `placement` (Placement mit
//! `point`, `height`, `rotation`, optional `host` – wie `part.place`; `insert_into` und `connector`
//! gibt es für Geräte nicht), `systems?` (Anschluss → Teilsystem, z. B.
//! `{"port[a]": "subsystem:AUL-1"}`), `design?`.
//!
//! Ein Gerät gehört zu mehreren Teilsystemen (AUL, FOL, ZUL, ABL). `part_of` ist für eine
//! Zugehörigkeit gedacht (A22); deshalb steht die Zuordnung je Anschluss als EntityId-Feld in der
//! Komponente `ahu` (`systems`), wie der Host nach A20. Körper und Ports kommen aus dem Katalogtyp,
//! z. B. aus einem Hersteller-IFC (`struktura library from-ifc`): Ursprung Mitte, Unterkante.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::place::{PartKit, PartPlace, load_part_kit};

/// Lüftungsgerät platzieren und mit Teilsystemen verbinden.
#[command(name = "ahu.place", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I2", profiles = ["lueftung_planen"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AhuPlace {
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub placement: Value,
    pub systems: Option<BTreeMap<String, String>>,
    pub design: Option<BTreeMap<String, Value>>,
}

impl JsonSchema for AhuPlace {
    fn schema_name() -> Cow<'static, str> {
        "AhuPlace".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "required": ["type", "size", "placement"],
            "properties": {
                "type":      {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":      {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "placement": {"$ref": "struktura://schema/place/v1#/$defs/Placement"},
                "systems":   {"type": "object", "description": "Anschluss → Teilsystem, z. B. {\"port[a]\": \"subsystem:AUL-1\"}",
                              "propertyNames": {"pattern": "^port\\[[a-z0-9_]+\\]$"},
                              "additionalProperties": {"$ref": "struktura://schema/ref/entity"}},
                "design":    {"type": "object", "description": "Auslegungswerte, z. B. {\"flow\": \"350 m3/h\"} (Normvolumenstrom, F10)",
                              "additionalProperties": {"type": ["string", "number"]}}
            }
        })
    }
}

impl Execute for AhuPlace {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "ahu.place läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

struct Prep {
    part: PartKit,
    library: Option<std::path::PathBuf>,
}

fn parse(input: &Value) -> Result<AhuPlace, CommandError> {
    serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("", &e.to_string()))
}

/// Planer: Gerätetyp im Vorbereiten, Lage und Zuordnung im Planen.
#[derive(Debug, Default)]
pub struct AhuPlacePlanner;

impl ExternalPlanner for AhuPlacePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp = parse(input)?;
        Ok(Box::new(Prep {
            part: load_part_kit(
                "equipment",
                &inp.type_ref,
                &inp.size,
                services.library.as_deref(),
            )?,
            library: services.library.clone(),
        }))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let prep = *prepared
            .downcast::<Prep>()
            .map_err(|_| CommandError::internal("ahu.place: falsche Vorbereitung"))?;
        let inp = parse(&input)?;
        if inp.placement.get("point").is_none() {
            return Err(CommandError::validation(
                "/placement",
                "Ein Gerät steht frei: Lage als point mit height (und rotation) angeben",
            )
            .hint("insert_into und connector gibt es nur für Inline-Bauteile (part.place)"));
        }
        // Zuordnung prüfen, bevor etwas entsteht
        let ports: Vec<&str> = prep.part.ports.iter().map(|p| p.name.as_str()).collect();
        let mut systems = serde_json::Map::new();
        for (port, sys) in inp.systems.iter().flatten() {
            let field = format!("/systems/{port}");
            if !ports.contains(&port.as_str()) {
                return Err(CommandError::validation(
                    &field,
                    &format!("{} hat keinen Anschluss {port}", prep.part.type_ref),
                )
                .hint(format!("Anschlüsse: {}", ports.join(", "))));
            }
            let id = stk_core::cmds::resolve(ctx.state, sys, &field)?;
            let is_sub = ctx
                .state
                .entity(&id)
                .is_some_and(|e| e.category == "subsystem");
            if !is_sub {
                return Err(CommandError::validation(
                    &field,
                    &format!("«{sys}» ist kein Teilsystem"),
                )
                .suggest("system.create_subsystem", json!({})));
            }
            systems.insert(port.clone(), json!(id));
        }
        let part = PartPlace {
            category: "equipment".into(),
            type_ref: inp.type_ref.clone(),
            size: inp.size.clone(),
            system: None,
            placement: inp.placement.clone(),
            design: inp.design.clone(),
            insulation: None,
            fittings: None,
        };
        let mut planned =
            crate::place::plan_place(&part, &prep.part, prep.library.as_deref(), ctx)?;
        let n = systems.len();
        for op in &mut planned.ops {
            if let Op::Create {
                category,
                components,
                ..
            } = op
                && category == "equipment"
            {
                components.insert(
                    "ahu".into(),
                    Component::new(1, json!({"systems": Value::Object(systems.clone())})),
                );
            }
        }
        planned.notes.retain(|s| !s.starts_with("Ohne system"));
        planned.notes.push(if n == 0 {
            "Anschlüsse noch keinem Teilsystem zugeordnet (Feld systems)".into()
        } else {
            format!(
                "{n} von {} Anschlüssen Teilsystemen zugeordnet",
                ports.len()
            )
        });
        planned.next = vec!["duct_create_polyline".into(), "connector_connect".into()];
        Ok(planned)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}
