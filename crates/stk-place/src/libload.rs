//! `library.load` (Paket 43): Katalogtypen versioniert aus der Bürobibliothek ins Projekt laden
//! (A25). Das Projekt speichert den geladenen Stand; ein neuerer Stand in der Bibliothek ändert
//! nichts still, sondern wird als `outdated` gemeldet und nur mit `update: true` übernommen.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{types, update?}`.
//! Katalogtypen haben kein Kurz-ID-Präfix (R11); Ansprache `type:"test.rund.rohr"`.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_library::store::TypeRow;
use stk_model::Component;

use crate::polyline::{lib_type, open_library};

/// Katalogtypen ins Projekt laden (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "library.load", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryLoad {
    pub types: Vec<String>,
    pub update: Option<bool>,
}

impl JsonSchema for LibraryLoad {
    fn schema_name() -> Cow<'static, str> {
        "LibraryLoad".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["types"],
            "properties": {
                "types":  {"type": "array", "minItems": 1, "maxItems": 200,
                           "items": {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"}},
                "update": {"type": "boolean", "default": false,
                           "description": "Geladene Typen auf den Stand der Bibliothek bringen (sonst nur melden)"}
            }
        })
    }
}

impl Execute for LibraryLoad {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "library.load läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Typen im Vorbereiten aus der Bibliothek lesen.
#[derive(Debug, Default)]
pub struct LibraryLoadPlanner;

impl ExternalPlanner for LibraryLoadPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: LibraryLoad = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let lib = open_library(services.library.as_deref())?;
        let mut rows = Vec::new();
        for (k, t) in inp.types.iter().enumerate() {
            rows.push(lib_type(&lib, t, &format!("/types/{k}"))?);
        }
        Ok(Box::new(rows))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let rows = *prepared
            .downcast::<Vec<TypeRow>>()
            .map_err(|_| CommandError::internal("library.load: falsche Vorbereitung"))?;
        let inp: LibraryLoad = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_load(&inp, &rows, ctx)
    }
}

fn snapshot(r: &TypeRow) -> Value {
    json!({
        "ref": format!("lib:{}", r.key),
        "key": r.key,
        "catalog": r.catalog,
        "version": r.version,
        "trust": r.trust,
        "hash": r.hash,
        "doc": r.doc,
        "catalog_doc": r.catalog_doc,
    })
}

fn plan_load(
    inp: &LibraryLoad,
    rows: &[TypeRow],
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let st = ctx.state;
    let loaded_now: BTreeMap<String, (stk_model::EntityId, Value)> = st
        .entities
        .values()
        .filter(|e| e.category == "type")
        .filter_map(|e| {
            let c = e.components.get("catalog_type")?;
            Some((c.data["key"].as_str()?.to_string(), (e.id, c.data.clone())))
        })
        .collect();
    let used_by = |r: &str| {
        st.entities
            .values()
            .filter(|e| {
                e.components
                    .get("catalog_item")
                    .is_some_and(|c| c.data["type"] == r)
            })
            .count()
    };
    let mut ops = Vec::new();
    let (mut loaded, mut unchanged, mut outdated, mut updated) = (vec![], vec![], vec![], vec![]);
    let mut seen = std::collections::BTreeSet::new();
    let mut untrusted = Vec::new();
    for (k, r) in rows.iter().enumerate() {
        if !seen.insert(r.key.clone()) {
            continue;
        }
        let tref = format!("lib:{}", r.key);
        if r.trust != "confirmed_by_review" {
            untrusted.push(format!("/types/{k}"));
        }
        match loaded_now.get(&r.key) {
            None => {
                let mut comps = BTreeMap::new();
                comps.insert("catalog_type".to_string(), Component::new(1, snapshot(r)));
                ops.push(Op::Create {
                    id: (ctx.new_id)(),
                    short_id: None,
                    category: "type".into(),
                    name: Some(r.key.clone()),
                    components: comps,
                    ref_model: None,
                });
                loaded.push(json!({"type": tref, "version": r.version, "hash": r.hash}));
            }
            Some((_, old)) if old["hash"] == r.hash.as_str() => {
                unchanged.push(json!({"type": tref, "version": r.version}));
            }
            Some((id, old)) => {
                let row = json!({"type": tref, "project_version": old["version"], "library_version": r.version,
                                 "used_by": used_by(&tref)});
                if inp.update == Some(true) {
                    let e = st
                        .entity(id)
                        .ok_or_else(|| CommandError::internal("Typ-Entität fehlt"))?;
                    let c = &e.components["catalog_type"];
                    let patch = snapshot(r);
                    ops.push(Op::Set {
                        id: *id,
                        key: "catalog_type".into(),
                        post: Component::new(c.v, stk_core::ops::merge_patch(&c.data, &patch))
                            .hash("catalog_type"),
                        pre: c.hash("catalog_type"),
                        patch,
                    });
                    updated.push(row);
                } else {
                    outdated.push(row);
                }
            }
        }
    }
    let mut notes = vec![format!(
        "{} geladen, {} unverändert, {} aktualisiert, {} veraltet",
        loaded.len(),
        unchanged.len(),
        updated.len(),
        outdated.len()
    )];
    if !outdated.is_empty() {
        notes.push(
            "Neuerer Stand in der Bibliothek: mit update: true übernehmen (als Vorschlag, A25)"
                .into(),
        );
    }
    if !untrusted.is_empty() {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    Ok(Planned {
        ops,
        result: json!({"loaded": loaded, "unchanged": unchanged, "updated": updated, "outdated": outdated}),
        untrusted,
        notes,
        next: vec!["library_list_sizes".into()],
        ..Default::default()
    })
}
