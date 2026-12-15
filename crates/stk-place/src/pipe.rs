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

/// Rohr ändern: Höhe, Seite, Dämmung, Typ oder Nennweite (Felder: Claude, Auftrag «alles
/// selber», 15.12.2026). Höhe/Seite/Dämmung/Typ wie `duct.update`, `size` wie `duct.resize`.
#[command(name = "pipe.update", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["hlk", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeUpdate {
    pub element: String,
    pub height: Option<Value>,
    pub lateral: Option<Value>,
    pub insulation: Option<Value>,
    #[serde(rename = "type")]
    pub type_ref: Option<String>,
    pub size: Option<Value>,
    pub fittings: Option<Value>,
}

impl JsonSchema for PipeUpdate {
    fn schema_name() -> Cow<'static, str> {
        "PipeUpdate".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element"],
            "properties": {
                "element":    {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                "height":     {"$ref": "struktura://schema/place/v1#/$defs/HeightSpec"},
                "lateral":    {"$ref": "struktura://schema/place/v1#/$defs/LateralSpec"},
                "insulation": {"anyOf": [{"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"}, {"type": "null"}],
                               "description": "null = Dämmung entfernen"},
                "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":       {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec", "description": "Nennweite aus der Grössenreihe; allein angeben"},
                "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for PipeUpdate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "pipe.update läuft nur über die Sitzung",
        ))
    }
}

struct UpdatePrep {
    library: Option<std::path::PathBuf>,
}

/// Planer für `pipe.update`: übersetzt auf `duct.update` bzw. `duct.resize` mit Kategorie `pipe`.
#[derive(Debug, Default)]
pub struct PipeUpdatePlanner;

impl ExternalPlanner for PipeUpdatePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: PipeUpdate = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(UpdatePrep {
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
            .downcast::<UpdatePrep>()
            .map_err(|_| CommandError::internal("pipe.update: falsche Vorbereitung"))?;
        let raw = input.as_object().cloned().unwrap_or_default();
        let inp: PipeUpdate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let lib = prep.library.as_deref();
        if let Some(size) = inp.size {
            if inp.height.is_some()
                || inp.lateral.is_some()
                || raw.contains_key("insulation")
                || inp.type_ref.is_some()
            {
                return Err(CommandError::validation(
                    "/size",
                    "Nennweite allein ändern; Höhe, Seite, Dämmung oder Typ in einem zweiten Aufruf",
                ));
            }
            let r = crate::resize::DuctResize {
                element: inp.element,
                size,
                scope: None,
                fittings: inp.fittings,
            };
            let mut p = crate::resize::plan_resize(&r, lib, ctx, "pipe")?;
            p.next = vec!["network_open_ends".into(), "connector_connect".into()];
            return Ok(p);
        }
        let u = crate::update::DuctUpdate {
            element: inp.element,
            height: inp.height,
            lateral: inp.lateral,
            roll: None,
            insulation: inp.insulation,
            type_ref: inp.type_ref,
            fittings: inp.fittings,
        };
        let mut p = crate::update::plan_update(&u, &raw, lib, ctx, "pipe")?;
        p.next = vec!["pipe_set_slope".into(), "network_open_ends".into()];
        Ok(p)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}
