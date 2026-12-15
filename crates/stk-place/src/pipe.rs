//! `pipe.create` und `pipe.create_polyline` (Paket 50): Rohrzüge mit demselben Schema wie die
//! Kanäle (C §6.0.4) plus Gefälle `slope` (`SlopeSpec`). Die Kette (Bögen, Nippel, Schnittlängen,
//! Kollision) ist dieselbe wie bei `duct.create_polyline`; der Katalogtyp muss Kategorie `pipe`
//! haben, die Elemente bekommen Kategorie `pipe`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};

use crate::polyline::{DuctCreatePolyline, Kit, load_kit_cat, plan};

/// Rohrzug aus `route` (C §6.0.4, mit `slope`).
#[command(name = "pipe.create_polyline", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren", "hlk"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeCreatePolyline {
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub system: String,
    pub route: Value,
    pub insulation: Option<Value>,
    pub fittings: Option<Value>,
    pub slope: Option<Value>,
}

/// Rohrstück zwischen zwei Punkten bzw. Anschlüssen (dasselbe Schema, genau zwei Punkte).
#[command(name = "pipe.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["hlk", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeCreate {
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub system: String,
    pub route: Value,
    pub insulation: Option<Value>,
    pub fittings: Option<Value>,
    pub slope: Option<Value>,
}

fn schema(two: bool) -> Schema {
    let points = if two {
        json!({"description": "genau zwei Punkte (Anfang, Ende)"})
    } else {
        json!({})
    };
    let mut s = json_schema!({
        "type": "object",
        "required": ["type", "size", "system", "route"],
        "additionalProperties": false,
        "properties": {
            "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
            "size":       {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
            "system":     {"$ref": "struktura://schema/ref/entity", "description": "Teilsystem, z. B. 'SY-0002'"},
            "route":      {"$ref": "struktura://schema/place/v1#/$defs/Route"},
            "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec", "default": null},
            "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"},
            "slope":      {"$ref": "struktura://schema/place/v1#/$defs/SlopeSpec", "description": "nur pipe.*"}
        }
    });
    if two && let Some(o) = s.as_object_mut() {
        o.insert("description".into(), points["description"].clone());
    }
    s
}

impl JsonSchema for PipeCreatePolyline {
    fn schema_name() -> Cow<'static, str> {
        "PipeCreatePolyline".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schema(false)
    }
}

impl JsonSchema for PipeCreate {
    fn schema_name() -> Cow<'static, str> {
        "PipeCreate".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schema(true)
    }
}

impl Execute for PipeCreatePolyline {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "pipe.create_polyline läuft nur über die Sitzung",
        ))
    }
}

impl Execute for PipeCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "pipe.create läuft nur über die Sitzung",
        ))
    }
}

fn to_chain(input: &Value, two: bool) -> Result<DuctCreatePolyline, CommandError> {
    let p: PipeCreatePolyline = serde_json::from_value(input.clone())
        .map_err(|e| CommandError::validation("", &e.to_string()))?;
    if two {
        let n = p.route["points"].as_array().map_or(0, Vec::len);
        if n != 2 {
            return Err(CommandError::validation(
                "/route/points",
                &format!("pipe.create braucht genau zwei Punkte, nicht {n}"),
            )
            .suggest("pipe.create_polyline", json!({})));
        }
    }
    Ok(DuctCreatePolyline {
        type_ref: p.type_ref,
        size: p.size,
        system: p.system,
        route: p.route,
        roll: None,
        insulation: p.insulation,
        fittings: p.fittings,
        slope: p.slope,
    })
}

/// Planer für `pipe.create_polyline` (`two = false`) und `pipe.create` (`two = true`).
#[derive(Debug, Default)]
pub struct PipePlanner {
    pub two: bool,
}

impl ExternalPlanner for PipePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp = to_chain(input, self.two)?;
        Ok(Box::new(load_kit_cat(
            &inp.type_ref,
            &inp.size,
            services.library.as_deref(),
            "pipe",
        )?))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let kit = *prepared
            .downcast::<Kit>()
            .map_err(|_| CommandError::internal("pipe: falsche Vorbereitung"))?;
        let inp = to_chain(&input, self.two)?;
        plan(&inp, &kit, ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}
