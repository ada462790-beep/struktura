//! Lesebefehle der Bürobibliothek: `library.search`, `library.get`, `library.list_sizes` (A25).
//! Eingabefelder: Entwurf in `docs/tasks/15`, Freigabe durch den Auftraggeber offen.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};

use crate::sizes;
use crate::store::{Library, TypeRow};

fn open(ctx: &Context) -> Result<Library, CommandError> {
    let path = ctx.services.library.as_ref().ok_or_else(|| {
        CommandError::new(ErrorCode::E_NOT_FOUND, "Keine Bürobibliothek eingerichtet")
            .hint("Mit `struktura library import <katalog.json>` einen Katalog importieren (STK_LIBRARY setzt den Ort).")
    })?;
    if !path.is_file() {
        return Err(CommandError::new(
            ErrorCode::E_NOT_FOUND,
            "Die Bürobibliothek ist leer (noch kein Katalog importiert)",
        )
        .hint("Mit `struktura library import <katalog.json>` einen Katalog importieren."));
    }
    Library::open_read(path).map_err(|e| CommandError::internal(&e.to_string()))
}

fn lib_ref(key: &str) -> String {
    format!("lib:{key}")
}

fn strip_ref(r: &str, field: &str) -> Result<String, CommandError> {
    r.strip_prefix("lib:")
        .map(str::to_string)
        .ok_or_else(|| CommandError::validation(field, "TypeRef beginnt mit «lib:» (C §6.0)"))
}

fn find(ctx: &Context, lib: &Library, r: &str) -> Result<TypeRow, CommandError> {
    let key = strip_ref(r, "/type")?;
    lib.get(&key)
        .map_err(|e| CommandError::internal(&e.to_string()))?
        .ok_or_else(|| {
            let _ = ctx;
            CommandError::new(
                ErrorCode::E_TYPE_NOT_FOUND,
                format!("Katalogtyp «{r}» gibt es nicht"),
            )
            .field("/type")
            .suggest(
                "library.search",
                json!({"query": key.rsplit('.').next().unwrap_or(&key)}),
            )
        })
}

fn untrusted(t: &TypeRow) -> bool {
    t.trust != "confirmed_by_review"
}

/// Anzahl Grössen oder Rasterbeschreibung.
fn size_info(doc: &Value) -> Value {
    if doc["size_mode"]["mode"] == "grid" {
        json!({"mode": "grid", "step": doc["size_mode"]["step"], "min": doc["size_mode"]["min"], "max": doc["size_mode"]["max"], "aspect_max": doc["size_mode"]["aspect_max"]})
    } else {
        json!({"mode": "list", "count": doc["sizes"].as_array().map_or(0, Vec::len)})
    }
}

/// Passt der Typ zu einer Anschlussdimension (`"Ø250"`, `"250"`, `"400x200"`)?
fn has_dimension(doc: &Value, dim: &str) -> bool {
    let d = dim
        .trim()
        .trim_start_matches(['Ø', 'ø'])
        .trim()
        .trim_end_matches("mm")
        .trim();
    let key = d.replace(' ', "");
    if doc["size_mode"]["mode"] == "grid" {
        return sizes::grid_size(&doc["size_mode"], &key).is_ok();
    }
    doc["sizes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|s| s["key"] == key.as_str()))
}

/// Katalogtypen suchen (Kategorie, Hersteller, Produktlinie, Artikelnummer, Kennwerte, Medium, Dimension; A25).
#[command(name = "library.search", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["submission", "platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct LibrarySearch {
    /// Freitext über Name, Produktlinie und Schlüssel (alle Wörter müssen vorkommen).
    #[schemars(length(max = 200))]
    pub query: Option<String>,
    /// Kategorie der Exemplare, z. B. `duct`, `fitting`, `connector`.
    pub category: Option<String>,
    /// `round`, `rect` oder `dn`.
    pub shape: Option<String>,
    /// Hersteller oder `Norm`.
    pub manufacturer: Option<String>,
    /// Medium, z. B. `Luft`.
    pub medium: Option<String>,
    /// Anschlussdimension, z. B. `Ø250` oder `400x200`.
    pub dimension: Option<String>,
    /// Artikelnummer einer Grösse.
    pub article_number: Option<String>,
}

impl Execute for LibrarySearch {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let lib = open(ctx)?;
        let types = lib
            .types()
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        let words: Vec<String> = self
            .query
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let mut hits = Vec::new();
        for t in &types {
            let d = &t.doc;
            let manufacturer = t.catalog_doc["manufacturer"].as_str().unwrap_or("");
            let text = format!(
                "{} {} {} {} {} {}",
                t.key,
                d["name"].as_str().unwrap_or(""),
                d["product_line"].as_str().unwrap_or(""),
                d["material"].as_str().unwrap_or(""),
                manufacturer,
                t.catalog_doc["norm"].as_str().unwrap_or("")
            )
            .to_lowercase();
            let ok = words.iter().all(|w| text.contains(w.as_str()))
                && self
                    .category
                    .as_ref()
                    .is_none_or(|c| d["category"] == c.as_str())
                && self.shape.as_ref().is_none_or(|s| d["shape"] == s.as_str())
                && self
                    .manufacturer
                    .as_ref()
                    .is_none_or(|m| manufacturer.eq_ignore_ascii_case(m))
                && self.medium.as_ref().is_none_or(|m| {
                    d["medium"].as_array().is_some_and(|a| {
                        a.iter()
                            .any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(m)))
                    })
                })
                && self.dimension.as_ref().is_none_or(|x| has_dimension(d, x))
                && self.article_number.as_ref().is_none_or(|n| {
                    d["sizes"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|s| s["article_number"] == n.as_str()))
                });
            if !ok {
                continue;
            }
            let fittings: Vec<String> = d["system"]
                .as_object()
                .map(|m| m.values().filter_map(Value::as_str).map(lib_ref).collect())
                .unwrap_or_default();
            hits.push((
                untrusted(t),
                json!({
                    "type": lib_ref(&t.key),
                    "name": d["name"],
                    "category": d["category"],
                    "fitting_kind": d["fitting_kind"],
                    "shape": d["shape"],
                    "manufacturer": manufacturer,
                    "product_line": d["product_line"],
                    "catalog": {"key": t.catalog, "version": t.version, "trust": t.trust},
                    "sizes": size_info(d),
                    "fittings": fittings
                }),
            ));
        }
        let total = hits.len();
        let limit = ctx
            .common
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(20)
            .clamp(1, 200) as usize;
        let page: Vec<Value> = hits
            .into_iter()
            .take(limit)
            .enumerate()
            .map(|(i, (u, h))| {
                if u {
                    ctx.mark_untrusted(format!("/hits/{i}/name"));
                    if h["product_line"].is_string() {
                        ctx.mark_untrusted(format!("/hits/{i}/product_line"));
                    }
                }
                h
            })
            .collect();
        Ok(json!({"total": total, "returned": page.len(), "hits": page,
                  "hint": (total > page.len()).then_some("Gekürzt: mit category, shape oder dimension eingrenzen.")}))
    }
}

/// Katalogtyp lesen (A25): Reihe bzw. Raster, Winkel, Port-Schablonen, Einbaudaten, Herkunft.
#[command(name = "library.get", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct LibraryGet {
    /// `TypeRef` `"lib:<schlüssel>"` aus `library.search` (C §6.0).
    #[serde(rename = "type")]
    #[schemars(regex(pattern = "^lib:"))]
    pub type_ref: String,
}

impl Execute for LibraryGet {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let lib = open(ctx)?;
        let t = find(ctx, &lib, &self.type_ref)?;
        let mut doc = t.doc.clone();
        if let Some(o) = doc.as_object_mut() {
            o.remove("key");
            o.insert("type".into(), json!(lib_ref(&t.key)));
            o.insert("catalog".into(), json!({
                "key": t.catalog, "version": t.version, "trust": t.trust, "hash": format!("b3:{}", t.hash),
                "manufacturer": t.catalog_doc["manufacturer"], "norm": t.catalog_doc["norm"],
                "validity": t.catalog_doc["validity"]
            }));
            if let Some(sys) = o.get_mut("system").and_then(Value::as_object_mut) {
                for v in sys.values_mut() {
                    if let Some(s) = v.as_str() {
                        *v = json!(lib_ref(s));
                    }
                }
            }
        }
        if untrusted(&t) {
            for p in [
                "/name",
                "/product_line",
                "/material",
                "/catalog/validity/source",
            ] {
                if doc.pointer(p).is_some_and(Value::is_string) {
                    ctx.mark_untrusted(p);
                }
            }
        }
        Ok(doc)
    }
}

/// Bereich der Nennmasse für `library.list_sizes`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SizeRange {
    /// Untergrenze, z. B. `"160"` oder `"160 mm"`.
    pub from: Option<String>,
    /// Obergrenze.
    pub to: Option<String>,
}

fn range_mm(s: &Option<String>, field: &str) -> Result<Option<f64>, CommandError> {
    s.as_ref()
        .map(|v| {
            let t = v.trim().trim_end_matches("mm").trim();
            t.parse::<f64>().map_err(|_| {
                CommandError::validation(field, "Nennmass in mm erwartet, z. B. \"160\"")
            })
        })
        .transpose()
}

/// Grössenreihe eines Katalogtyps lesen, gefiltert nach Bereich oder Anschlussdimension.
#[command(name = "library.list_sizes", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct LibraryListSizes {
    /// `TypeRef` `"lib:<schlüssel>"`.
    #[serde(rename = "type")]
    #[schemars(regex(pattern = "^lib:"))]
    pub type_ref: String,
    pub range: Option<SizeRange>,
    /// Nur Grössen, die an diese Dimension passen, z. B. `"Ø160"` oder `"400x200"`.
    pub connects_to: Option<String>,
}

impl Execute for LibraryListSizes {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let lib = open(ctx)?;
        let t = find(ctx, &lib, &self.type_ref)?;
        let d = &t.doc;
        let (from, to) = match &self.range {
            Some(r) => (
                range_mm(&r.from, "/range/from")?,
                range_mm(&r.to, "/range/to")?,
            ),
            None => (None, None),
        };
        let mut rows: Vec<Value> = if d["size_mode"]["mode"] == "grid" {
            let mm = |k: &str| {
                d["size_mode"][k]
                    .as_str()
                    .and_then(crate::format::quantity)
                    .map(|q| q.si * 1000.0)
            };
            sizes::grid_sizes(
                &d["size_mode"],
                from.or_else(|| mm("min")).unwrap_or(0.0),
                to.or_else(|| mm("max")).unwrap_or(0.0),
            )
        } else {
            sizes::in_range(
                d["sizes"].as_array().map_or(&[][..], Vec::as_slice),
                from,
                to,
            )
        };
        if let Some(c) = &self.connects_to {
            let want = c
                .trim()
                .trim_start_matches(['Ø', 'ø'])
                .trim()
                .trim_end_matches("mm")
                .trim()
                .replace(' ', "");
            let want = sizes::nominal(&want).ok_or_else(|| {
                CommandError::validation(
                    "/connects_to",
                    "Dimension wie \"Ø160\" oder \"400x200\" erwartet",
                )
            })?;
            let port_dims = d["ports"][0]["dimension"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            rows.retain(|r| {
                let Some(vals) = r["values"].as_object() else {
                    return false;
                };
                let got: Vec<f64> = port_dims
                    .iter()
                    .filter_map(|v| sizes::value_ref_mm(v, vals))
                    .collect();
                got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-6)
            });
        }
        let total = rows.len();
        let limit = ctx
            .common
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .clamp(1, 500) as usize;
        rows.truncate(limit);
        Ok(json!({
            "type": lib_ref(&t.key),
            "size_mode": d["size_mode"],
            "angle_mode": d["angle_mode"],
            "columns": d["columns"],
            "preferred": d["preferred"],
            "total": total,
            "returned": rows.len(),
            "sizes": rows,
            "hint": (total > limit).then_some("Gekürzt: range enger fassen.")
        }))
    }
}
