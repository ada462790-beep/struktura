//! `stk-cel v1`: die eine Ausdruckssprache (A09, B-4.5) auf Basis von `cel` (cel-rust, MIT).
//!
//! Spike Paket 14 (G4b). Ein Ausdruck sieht genau eine Entität `e` (bei Typformeln zusätzlich
//! `type`, `host`, `level`, `size`) und die Funktionsbibliothek unten. Grössen sind ein eigener
//! CEL-Typ `stk.Quantity` (SI + Dimension, A08): Vergleich, Addition und Subtraktion nur bei gleicher
//! Dimension, Multiplikation und Division mit Zahlen; `q("6 m/s")` ist das Literal.
//!
//! Prüfungen beim Kompilieren (cel-rust hat keinen Typprüfer, daher eigene): Syntax (mit Spalte),
//! nur bekannte Funktionen und Variablen, `q(…)`/`ref(…)` nur mit gültigem String-Literal,
//! Vergleiche zwischen Literalen verschiedener Dimension, Kostenmodell (B-4.5: 10'000 Einheiten).
//! Laufzeitgrenze: Iterationsbudget je Auswertung.
//!
//! Determinismus: Auswertung ohne Uhr und Zufall; Listen aus Bibliotheksfunktionen sind nach
//! Entitäts-ID sortiert. `cel` iteriert Map-Literale intern ungeordnet; Ergebnisse, die davon
//! abhängen (`map`/`filter` über eine Map), sind in v1 nicht vorgesehen (siehe ADR-0004).

use std::any::Any;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use cel::common::ast::{EntryExpr, Expr, IdedExpr, LiteralValue};
use cel::common::traits::{Adder, Comparer, Divider, Indexer, Multiplier, Negator, Subtractor};
use cel::common::types::{
    CelBool, CelDouble, CelInt, CelList, CelNull, CelString, CelUInt, DYN_TYPE, STRING_TYPE, Type,
};
use cel::common::value::{CowVal, StaticVal, Val};
use cel::{Context, Env, ExecutionError, Program, RuntimeOptions};
use serde_json::{Value as Json, json};
use stk_catalog::{CommandError, ErrorCode};
use stk_foundation::units::{self, Dimension, Quantity};
use stk_model::{Entity, EntityId, State};

/// Name und Version der Funktionsbibliothek (B-4.5).
pub const LIBRARY: &str = "stk-cel v1";
/// Kostengrenze je Entität (B-4.5).
pub const COST_LIMIT: u64 = 10_000;
/// Iterationsbudget je Auswertung (alle Comprehensions zusammen).
pub const MAX_ITERATIONS: u64 = 1_000;
/// Angenommene Länge einer Liste im Kostenmodell (Comprehension-Rumpf zählt so oft).
pub const ASSUMED_LIST_LEN: u64 = 100;

/// Variablen je Ausdrucksart (B-4.5).
pub const QUERY_VARS: &[&str] = &["e"];
pub const FORMULA_VARS: &[&str] = &["e", "type", "host", "level", "size"];

/// Bibliotheksfunktionen mit Kosten (Kostenmodell, Einheiten je Aufruf).
const LIB: &[(&str, u64)] = &[
    ("q", 1),
    ("ref", 5),
    ("level_of", 5),
    ("system_of", 5),
    ("related", 10),
    ("is_reference", 1),
    ("calc", 20),
    ("round_up", 2),
    ("min", 2),
    ("max", 2),
    ("abs", 1),
];

/// Erst mit Geometrie (Schicht 1, A12) verfügbar.
const LATER: &[(&str, &str)] = &[
    (
        "within",
        "räumliche Prädikate folgen mit den Hüllkörpern (Paket 17)",
    ),
    (
        "intersects",
        "räumliche Prädikate folgen mit den Hüllkörpern (Paket 17)",
    ),
];

// ---------------------------------------------------------------------------------------------
// Grössen

static QTY_TYPE: Type = Type::new_unspecified_type("stk.Quantity");
static ENTITY_TYPE: Type = Type::new_unspecified_type("stk.Entity");

/// `stk.Quantity`: Grösse in SI mit Dimension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Qty(pub Quantity);

fn dim_de(d: Dimension) -> &'static str {
    match d {
        Dimension::Length => "Länge",
        Dimension::Area => "Fläche",
        Dimension::Volume => "Volumen",
        Dimension::VolumeFlow => "Volumenstrom",
        Dimension::Pressure => "Druck",
        Dimension::Velocity => "Geschwindigkeit",
        Dimension::Temperature => "Temperatur",
        Dimension::Power => "Leistung",
        Dimension::Ratio => "Verhältnis",
    }
}

fn mismatch(a: Dimension, b: Dimension) -> ExecutionError {
    ExecutionError::function_error(
        "stk.Quantity",
        format!("Einheiten passen nicht: {} und {}", dim_de(a), dim_de(b)),
    )
}

fn number(v: &dyn Val) -> Option<f64> {
    if let Some(d) = v.downcast_ref::<CelDouble>() {
        return Some(*d.inner());
    }
    if let Some(i) = v.downcast_ref::<CelInt>() {
        return Some(*i.inner() as f64);
    }
    v.downcast_ref::<CelUInt>().map(|u| *u.inner() as f64)
}

impl Qty {
    fn same_dim(&self, rhs: &dyn Val) -> Result<Quantity, ExecutionError> {
        match rhs.downcast_ref::<Qty>() {
            Some(o) if o.0.dim == self.0.dim => Ok(o.0),
            Some(o) => Err(mismatch(self.0.dim, o.0.dim)),
            None => Err(ExecutionError::function_error(
                "stk.Quantity",
                format!(
                    "{} mit einer Zahl verknüpft; Grössen immer mit q(\"…\") schreiben",
                    dim_de(self.0.dim)
                ),
            )),
        }
    }

    fn with_si(&self, si: f64) -> Qty {
        Qty(Quantity {
            si,
            dim: self.0.dim,
        })
    }

    /// Ausgabe nach A08 in der Basiseinheit der Fachschreibweise (Länge in mm).
    pub fn to_json(&self) -> Json {
        let sym = match self.0.dim {
            Dimension::Length => "mm",
            Dimension::Area => "m2",
            Dimension::Volume => "m3",
            Dimension::VolumeFlow => "m3/h",
            Dimension::Pressure => "Pa",
            Dimension::Velocity => "m/s",
            Dimension::Temperature => "°C",
            Dimension::Power => "W",
            Dimension::Ratio => "%",
        };
        let u = units::unit(sym).unwrap_or(&units::UNITS[0]);
        let q = if self.0.dim == Dimension::Length {
            Quantity {
                si: units::quantize_length(self.0.si),
                dim: self.0.dim,
            }
        } else {
            self.0
        };
        q.format(u).map_or(Json::Null, Json::String)
    }
}

impl Val for Qty {
    fn get_type(&self) -> &Type {
        &QTY_TYPE
    }
    fn cel_type() -> &'static Type {
        &QTY_TYPE
    }
    fn equals(&self, other: &dyn Val) -> bool {
        other
            .downcast_ref::<Qty>()
            .is_some_and(|o| o.0.dim == self.0.dim && o.0.si == self.0.si)
    }
    fn clone_as_boxed<'v>(&self) -> Box<dyn Val + 'v> {
        Box::new(*self)
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn as_comparer(&self) -> Option<&dyn Comparer> {
        Some(self)
    }
    fn as_adder<'b, 'v>(&'b self) -> Option<&'b (dyn Adder + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
    fn as_subtractor<'b, 'v>(&'b self) -> Option<&'b (dyn Subtractor + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
    fn as_multiplier<'b, 'v>(&'b self) -> Option<&'b (dyn Multiplier + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
    fn as_divider<'b, 'v>(&'b self) -> Option<&'b (dyn Divider + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
    fn as_negator<'b, 'v>(&'b self) -> Option<&'b (dyn Negator + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
}
impl StaticVal for Qty {}

impl Comparer for Qty {
    fn compare(&self, rhs: &dyn Val) -> Result<Ordering, ExecutionError> {
        let o = self.same_dim(rhs)?;
        self.0
            .si
            .partial_cmp(&o.si)
            .ok_or_else(|| ExecutionError::function_error("stk.Quantity", "nicht vergleichbar"))
    }
}

impl Adder for Qty {
    fn add<'b, 'v>(&'b self, rhs: &(dyn Val + 'v)) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        let o = self.same_dim(rhs)?;
        Ok(CowVal::owned(self.with_si(self.0.si + o.si)))
    }
}

impl Subtractor for Qty {
    fn sub<'b, 'v>(&'b self, rhs: &(dyn Val + 'v)) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        let o = self.same_dim(rhs)?;
        Ok(CowVal::owned(self.with_si(self.0.si - o.si)))
    }
}

impl Multiplier for Qty {
    fn mul<'b, 'v>(&'b self, rhs: &(dyn Val + 'v)) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        match number(rhs) {
            Some(k) => Ok(CowVal::owned(self.with_si(self.0.si * k))),
            None => Err(ExecutionError::function_error(
                "stk.Quantity",
                "Grösse × Grösse ist in stk-cel v1 nicht vorgesehen; nur Grösse × Zahl",
            )),
        }
    }
}

impl Divider for Qty {
    fn div<'b, 'v>(&'b self, rhs: &(dyn Val + 'v)) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        if let Some(k) = number(rhs) {
            if k == 0.0 {
                return Err(ExecutionError::DivisionByZero(cel::Value::Float(self.0.si)));
            }
            return Ok(CowVal::owned(self.with_si(self.0.si / k)));
        }
        let o = self.same_dim(rhs)?;
        if o.si == 0.0 {
            return Err(ExecutionError::DivisionByZero(cel::Value::Float(self.0.si)));
        }
        Ok(CowVal::owned(CelDouble::from(self.0.si / o.si)))
    }
}

impl Negator for Qty {
    fn negate<'v>(&self) -> Result<Box<dyn Val + 'v>, ExecutionError>
    where
        Self: 'v,
    {
        Ok(Box::new(self.with_si(-self.0.si)))
    }
}

/// Grössen-Literal: Zahl mit Einheit (`"350 m3/h"`, `"-50 mm"`, `"Ø250 mm"`). Ohne Einheit: Fehler.
pub fn parse_quantity(s: &str) -> Result<Quantity, String> {
    let t = s.trim();
    let (t, diameter) = match t.strip_prefix('Ø').or_else(|| t.strip_prefix('ø')) {
        Some(r) => (r.trim(), true),
        None => (t, false),
    };
    let split = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | '\'' | ' ')))
        .map(|(i, _)| i)
        .ok_or_else(|| format!("«{s}» hat keine Einheit, z. B. q(\"125 mm\")"))?;
    let num: String = t[..split]
        .chars()
        .filter(|c| !matches!(c, ' ' | '\''))
        .collect();
    let sym = t[split..].trim();
    let v: f64 = num.parse().map_err(|_| format!("«{s}» ist keine Grösse"))?;
    let u = units::unit(sym).ok_or_else(|| format!("Einheit «{sym}» unbekannt"))?;
    if diameter && u.dim != Dimension::Length {
        return Err(format!("«{s}»: Ø braucht eine Länge"));
    }
    if !v.is_finite() {
        return Err(format!("«{s}» ist keine endliche Zahl"));
    }
    Ok(Quantity::new(v, u))
}

// ---------------------------------------------------------------------------------------------
// Entitäten und Komponentendaten

/// Beziehungen nach Quelle, einmal je Stand gebaut (Lesen in O(log n) statt Volllauf).
#[derive(Debug, Default)]
pub struct RelIndex {
    out: BTreeMap<EntityId, Vec<(String, EntityId)>>,
}

impl RelIndex {
    pub fn build(st: &State) -> Self {
        let mut out: BTreeMap<EntityId, Vec<(String, EntityId)>> = BTreeMap::new();
        for r in st.relations.values() {
            out.entry(r.from).or_default().push((r.rtype.clone(), r.to));
        }
        for v in out.values_mut() {
            v.sort();
        }
        RelIndex { out }
    }

    pub fn targets<'a>(
        &'a self,
        from: &EntityId,
        rtype: &'a str,
    ) -> impl Iterator<Item = EntityId> + 'a {
        self.out
            .get(from)
            .into_iter()
            .flatten()
            .filter(move |(t, _)| t == rtype)
            .map(|(_, to)| *to)
    }
}

/// `stk.Entity`: Sicht auf eine Entität. Felder `id`, `short_id`, `category`, `name`, dann
/// Komponenten (`e.space.usage`); fehlende mit `has(e.space)` prüfen.
#[derive(Debug, Clone)]
pub struct EntityVal(pub Arc<Entity>);

impl Val for EntityVal {
    fn get_type(&self) -> &Type {
        &ENTITY_TYPE
    }
    fn cel_type() -> &'static Type {
        &ENTITY_TYPE
    }
    fn equals(&self, other: &dyn Val) -> bool {
        other
            .downcast_ref::<EntityVal>()
            .is_some_and(|o| o.0.id == self.0.id)
    }
    fn clone_as_boxed<'v>(&self) -> Box<dyn Val + 'v> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn as_indexer<'b, 'v>(&'b self) -> Option<&'b (dyn Indexer + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
}
impl StaticVal for EntityVal {}

fn key_of(idx: &dyn Val) -> Result<&str, ExecutionError> {
    idx.downcast_ref::<CelString>()
        .map(CelString::inner)
        .ok_or_else(|| ExecutionError::no_such_key("Feld"))
}

impl Indexer for EntityVal {
    fn get<'b, 'v>(&'b self, idx: &dyn Val) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        let e = &self.0;
        let k = key_of(idx)?;
        Ok(match k {
            "id" => CowVal::owned(CelString::from(e.id.0.to_string())),
            "short_id" => match e.short_id {
                Some(s) => CowVal::owned(CelString::from(s.to_string())),
                None => CowVal::owned(CelNull),
            },
            "category" => CowVal::owned(CelString::from(e.category.clone())),
            "name" => match &e.name {
                Some(n) => CowVal::owned(CelString::from(n.clone())),
                None => CowVal::owned(CelNull),
            },
            comp => {
                if !e.components.contains_key(comp) {
                    return Err(ExecutionError::no_such_key(comp));
                }
                CowVal::owned(JsonVal {
                    root: JsonRoot::Component(e.clone(), comp.to_string()),
                    path: Vec::new(),
                })
            }
        })
    }

    fn steal<'v>(self: Box<Self>, idx: &dyn Val) -> Result<Box<dyn Val + 'v>, ExecutionError>
    where
        Self: 'v,
    {
        self.get(idx).map(CowVal::into_owned)
    }
}

#[derive(Debug, Clone)]
enum JsonRoot {
    Component(Arc<Entity>, String),
    Value(Arc<Json>),
}

/// Komponentendaten (JSON) ohne Kopie: Wurzel + Pfad. Blätter werden beim Zugriff umgewandelt.
#[derive(Debug, Clone)]
pub struct JsonVal {
    root: JsonRoot,
    path: Vec<String>,
}

static MAP_TYPE: Type = Type::new_unspecified_type("map");

impl JsonVal {
    pub fn of(v: Json) -> Box<dyn Val + 'static> {
        convert(&v, || JsonVal {
            root: JsonRoot::Value(Arc::new(v.clone())),
            path: Vec::new(),
        })
    }

    fn node(&self) -> Option<&Json> {
        let mut cur = match &self.root {
            JsonRoot::Component(e, k) => &e.components.get(k)?.data,
            JsonRoot::Value(v) => v.as_ref(),
        };
        for p in &self.path {
            cur = cur.get(p)?;
        }
        Some(cur)
    }
}

/// JSON-Wert → CEL. Objekte bleiben Sichten (`make_obj`), Grössen werden `stk.Quantity`.
fn convert(v: &Json, make_obj: impl FnOnce() -> JsonVal) -> Box<dyn Val + 'static> {
    match v {
        Json::Null => Box::new(CelNull),
        Json::Bool(b) => Box::new(CelBool::from(*b)),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Box::new(CelInt::from(i)),
            None => Box::new(CelDouble::from(n.as_f64().unwrap_or(f64::NAN))),
        },
        Json::String(s) => match parse_quantity(s) {
            Ok(q) => Box::new(Qty(q)),
            Err(_) => Box::new(CelString::from(s.clone())),
        },
        Json::Array(a) => {
            let items: Vec<Box<dyn Val + 'static>> =
                a.iter().map(|x| JsonVal::of(x.clone())).collect();
            Box::new(CelList::from(items))
        }
        Json::Object(o) => {
            if o.len() == 2
                && let (Some(Json::Number(n)), Some(Json::String(u))) =
                    (o.get("value"), o.get("unit"))
                && let (Some(x), Some(unit)) = (n.as_f64(), units::unit(u))
            {
                return Box::new(Qty(Quantity::new(x, unit)));
            }
            Box::new(make_obj())
        }
    }
}

impl Val for JsonVal {
    fn get_type(&self) -> &Type {
        &MAP_TYPE
    }
    fn cel_type() -> &'static Type {
        &MAP_TYPE
    }
    fn equals(&self, other: &dyn Val) -> bool {
        other
            .downcast_ref::<JsonVal>()
            .is_some_and(|o| o.node() == self.node())
    }
    fn clone_as_boxed<'v>(&self) -> Box<dyn Val + 'v> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn as_indexer<'b, 'v>(&'b self) -> Option<&'b (dyn Indexer + 'v)>
    where
        Self: 'v,
    {
        Some(self)
    }
}
impl StaticVal for JsonVal {}

impl Indexer for JsonVal {
    fn get<'b, 'v>(&'b self, idx: &dyn Val) -> Result<CowVal<'b, 'v>, ExecutionError>
    where
        Self: 'v,
    {
        let k = key_of(idx)?;
        let child = self
            .node()
            .and_then(|n| n.get(k))
            .ok_or_else(|| ExecutionError::no_such_key(k))?;
        let boxed = convert(child, || {
            let mut path = self.path.clone();
            path.push(k.to_string());
            JsonVal {
                root: self.root.clone(),
                path,
            }
        });
        Ok(CowVal::from(boxed))
    }

    fn steal<'v>(self: Box<Self>, idx: &dyn Val) -> Result<Box<dyn Val + 'v>, ExecutionError>
    where
        Self: 'v,
    {
        self.get(idx).map(CowVal::into_owned)
    }
}

// ---------------------------------------------------------------------------------------------
// Umgebung

fn ent<'a>(v: &'a CowVal<'_, '_>, f: &str) -> Result<&'a EntityVal, ExecutionError> {
    v.downcast_ref::<EntityVal>().ok_or_else(|| {
        ExecutionError::function_error(f, "erwartet eine Entität (z. B. e oder ref(…))")
    })
}

fn text<'a>(v: &'a CowVal<'_, '_>, f: &str) -> Result<&'a str, ExecutionError> {
    v.downcast_ref::<CelString>()
        .map(CelString::inner)
        .ok_or_else(|| ExecutionError::function_error(f, "erwartet einen Text"))
}

/// Standard-Auflösung nach C §1.3 (dieselbe Regel wie die Befehle).
pub fn resolve_ref(st: &State, r: &str) -> Option<EntityId> {
    crate::cmds::resolve(st, r, "").ok()
}

/// Löst Referenzen nach C §1.3 gegen einen Stand auf (dieselbe Regel wie `model.resolve`).
pub type Resolver = fn(&State, &str) -> Option<EntityId>;

/// Eine Umgebung je Stand: Funktionen kennen den Stand und den Beziehungsindex.
pub struct CelEnv {
    env: Arc<Env>,
    state: Arc<State>,
    resolver: Resolver,
}

impl std::fmt::Debug for CelEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CelEnv").field("library", &LIBRARY).finish()
    }
}

/// Ein geprüfter Ausdruck.
#[derive(Debug)]
pub struct Compiled {
    /// `stk_out(<Ausdruck>)`: gleiche Auswertung, Ergebnis als darstellbarer CEL-Wert. Nur über
    /// `Program::execute` greift das Iterationsbudget.
    exec: Program,
    /// Kosten nach Kostenmodell (Obergrenze je Entität).
    pub cost: u64,
    /// Bibliotheksfunktionen, die über `e` hinaus lesen (Lesemenge, A05).
    pub reads: BTreeSet<String>,
    pub source: String,
}

fn cmp_vals(a: &dyn Val, b: &dyn Val) -> Result<Ordering, ExecutionError> {
    if let Some(q) = a.downcast_ref::<Qty>() {
        return q.compare(b);
    }
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x
            .partial_cmp(&y)
            .ok_or_else(|| ExecutionError::function_error("min/max", "nicht vergleichbar")),
        _ => Err(ExecutionError::function_error(
            "min/max",
            "erwartet Grössen gleicher Dimension oder Zahlen",
        )),
    }
}

impl CelEnv {
    pub fn new(state: Arc<State>, resolver: Resolver) -> Self {
        let idx = Arc::new(RelIndex::build(&state));
        let mut env = Env::stdlib();
        env.set_options(RuntimeOptions::default().with_max_iterations(MAX_ITERATIONS));
        let _ = env.add_type(QTY_TYPE.to_owned());
        let _ = env.add_type(ENTITY_TYPE.to_owned());
        let ok = |r: Result<(), cel::DeclarationError>| {
            debug_assert!(r.is_ok(), "{r:?}");
        };
        ok(env.add_overload_with("q", "stk_q", vec![STRING_TYPE], |a| {
            let s = text(&a[0], "q")?;
            parse_quantity(s)
                .map(|q| CowVal::owned(Qty(q)))
                .map_err(|m| ExecutionError::function_error("q", m))
        }));
        {
            let st = state.clone();
            let res = resolver;
            // Auflösung je Stand einmal je Referenz (sonst Volllauf je Entität).
            let cache: Arc<std::sync::Mutex<BTreeMap<String, Option<EntityId>>>> =
                Default::default();
            ok(
                env.add_overload_with("ref", "stk_ref", vec![STRING_TYPE], move |a| {
                    let r = text(&a[0], "ref")?;
                    let hit = {
                        let mut c = cache
                            .lock()
                            .map_err(|_| ExecutionError::function_error("ref", "Sperre"))?;
                        *c.entry(r.to_string()).or_insert_with(|| res(&st, r))
                    };
                    let id = hit.ok_or_else(|| {
                        ExecutionError::function_error("ref", format!("«{r}» unbekannt"))
                    })?;
                    let e = st.entities.get(&id).ok_or_else(|| {
                        ExecutionError::function_error("ref", format!("«{r}» unbekannt"))
                    })?;
                    Ok(CowVal::owned(EntityVal(e.clone())))
                }),
            );
        }
        for (name, rtype, cat) in [
            ("level_of", "contained_in", Some("level")),
            ("system_of", "part_of", None),
        ] {
            let st = state.clone();
            let idx = idx.clone();
            ok(
                env.add_overload_with(name, &format!("stk_{name}"), vec![DYN_TYPE], move |a| {
                    let e = ent(&a[0], name)?;
                    let hit = idx
                        .targets(&e.0.id, rtype)
                        .filter_map(|t| st.entities.get(&t))
                        .find(|t| cat.is_none_or(|c| t.category == c));
                    Ok(match hit {
                        Some(t) => CowVal::owned(EntityVal(t.clone())),
                        None => CowVal::owned(CelNull),
                    })
                }),
            );
        }
        {
            let st = state.clone();
            let idx = idx.clone();
            ok(env.add_overload_with(
                "related",
                "stk_related",
                vec![DYN_TYPE, STRING_TYPE],
                move |a| {
                    let e = ent(&a[0], "related")?;
                    let rt = text(&a[1], "related")?;
                    let items: Vec<Box<dyn Val + 'static>> = idx
                        .targets(&e.0.id, rt)
                        .filter_map(|t| st.entities.get(&t))
                        .map(|t| Box::new(EntityVal(t.clone())) as Box<dyn Val>)
                        .collect();
                    Ok(CowVal::owned(CelList::from(items)))
                },
            ));
        }
        ok(
            env.add_overload_with("is_reference", "stk_is_reference", vec![DYN_TYPE], |a| {
                let e = ent(&a[0], "is_reference")?;
                Ok(CowVal::owned(CelBool::from(e.0.ref_model.is_some())))
            }),
        );
        // A10: ohne gültigen CalcRun `null`. CalcRuns gibt es ab den Rechnern (I1, später).
        ok(
            env.add_overload_with("calc", "stk_calc", vec![DYN_TYPE, STRING_TYPE], |a| {
                ent(&a[0], "calc")?;
                Ok(CowVal::owned(CelNull))
            }),
        );
        ok(env.add_overload_with("round_up", "stk_round_up", vec![DYN_TYPE, DYN_TYPE], |a| {
            if let Some(x) = a[0].downcast_ref::<Qty>() {
                let step = x.same_dim(&*a[1])?;
                if step.si <= 0.0 {
                    return Err(ExecutionError::function_error("round_up", "Schritt muss > 0 sein"));
                }
                return Ok(CowVal::owned(x.with_si((x.0.si / step.si - 1e-9).ceil() * step.si)));
            }
            match (number(&*a[0]), number(&*a[1])) {
                (Some(x), Some(s)) if s > 0.0 => {
                    Ok(CowVal::owned(CelDouble::from((x / s - 1e-9).ceil() * s)))
                }
                _ => Err(ExecutionError::function_error(
                    "round_up",
                    "erwartet (Grösse, Schritt gleicher Dimension) oder zwei Zahlen, Schritt > 0",
                )),
            }
        }));
        for (name, want) in [("min", Ordering::Less), ("max", Ordering::Greater)] {
            ok(env.add_overload_with(
                name,
                &format!("stk_{name}"),
                vec![DYN_TYPE, DYN_TYPE],
                move |a| {
                    let o = cmp_vals(&*a[0], &*a[1])?;
                    let pick = if o == want || o == Ordering::Equal {
                        0
                    } else {
                        1
                    };
                    Ok(CowVal::from(a[pick].clone_as_boxed()))
                },
            ));
        }
        ok(
            env.add_overload_with("abs", "stk_abs", vec![DYN_TYPE], |a| {
                if let Some(q) = a[0].downcast_ref::<Qty>() {
                    return Ok(CowVal::owned(q.with_si(q.0.si.abs())));
                }
                number(&*a[0])
                    .map(|x| CowVal::owned(CelDouble::from(x.abs())))
                    .ok_or_else(|| {
                        ExecutionError::function_error("abs", "erwartet Grösse oder Zahl")
                    })
            }),
        );
        ok(
            env.add_overload_with("stk_out", "stk_out", vec![DYN_TYPE], |a| {
                Ok(CowVal::from(out_val(&*a[0])))
            }),
        );
        CelEnv {
            env: Arc::new(env),
            state,
            resolver,
        }
    }

    /// Kompiliert und prüft einen Ausdruck. Fehler: `E_VALIDATION` auf `field` mit Spalte.
    pub fn compile(&self, src: &str, vars: &[&str], field: &str) -> Result<Compiled, CommandError> {
        let program = self.env.compile(src).map_err(|errs| {
            let (col, msg) = errs
                .errors
                .first()
                .map(|e| (e.pos.1 + 1, e.msg.clone()))
                .unwrap_or((1, "Syntaxfehler".into()));
            invalid(field, col as u32, &format!("Syntax: {msg}"))
        })?;
        let mut chk = Checker {
            env: self,
            program: &program,
            vars: vars.iter().map(|v| (*v).to_string()).collect(),
            field,
            reads: BTreeSet::new(),
        };
        let cost = chk.walk(program.expression(), 1)?;
        if cost > COST_LIMIT {
            return Err(CommandError::new(
                ErrorCode::E_VALIDATION,
                format!(
                    "Ausdruck zu teuer: {cost} Kosteneinheiten, erlaubt {COST_LIMIT} je Entität"
                ),
            )
            .field(field)
            .hint("Verschachtelte all/exists/map vermeiden; mit `filter` vorher eingrenzen."));
        }
        let reads = chk.reads;
        let exec = self
            .env
            .compile(&format!("stk_out({src}\n)"))
            .map_err(|_| invalid(field, 1, "Ausdruck lässt sich nicht einbetten"))?;
        Ok(Compiled {
            exec,
            cost,
            reads,
            source: src.to_string(),
        })
    }

    /// Wertet für eine Entität `e` aus (Abfrage, Prüfregel).
    pub fn eval_entity(&self, c: &Compiled, e: &Arc<Entity>) -> Result<bool, String> {
        let mut ctx = Context::with_env(self.env.clone());
        ctx.add_variable_as_val("e", Box::new(EntityVal(e.clone())));
        match c.exec.execute(&ctx).map_err(|e| describe(&e))? {
            cel::Value::Bool(b) => Ok(b),
            other => Err(format!("Ergebnis ist kein Wahrheitswert ({other:?})")),
        }
    }

    /// Wertet mit beliebigen Variablen aus (Typformeln, Port-Schablonen) und gibt JSON zurück;
    /// Grössen nach A08 als String (`"170 mm"`), Entitäten als Kurz-ID.
    pub fn eval_json(
        &self,
        c: &Compiled,
        entities: &[(&str, Arc<Entity>)],
        values: &[(&str, Json)],
    ) -> Result<Json, String> {
        let mut ctx = Context::with_env(self.env.clone());
        for (k, e) in entities {
            ctx.add_variable_as_val(*k, Box::new(EntityVal(e.clone())));
        }
        for (k, v) in values {
            ctx.add_variable_as_val(*k, JsonVal::of(v.clone()));
        }
        let v = c.exec.execute(&ctx).map_err(|e| describe(&e))?;
        value_json(&v)
    }

    pub fn state(&self) -> &Arc<State> {
        &self.state
    }
}

/// Meldungsschablone mit `{{cel}}`-Platzhaltern (B-4.5); einfache Klammern sind Text.
pub fn render_message(
    env: &CelEnv,
    template: &str,
    e: &Arc<Entity>,
) -> Result<String, CommandError> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let j = after
            .find("}}")
            .ok_or_else(|| CommandError::validation("/message", "«{{» ohne «}}»"))?;
        let c = env.compile(&after[..j], QUERY_VARS, "/message")?;
        let v = env
            .eval_json(&c, &[("e", e.clone())], &[])
            .map_err(|m| CommandError::validation("/message", &m))?;
        match v {
            Json::String(s) => out.push_str(&s),
            Json::Null => out.push('–'),
            other => out.push_str(&other.to_string()),
        }
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `stk_out`: macht ein Ergebnis darstellbar (Grösse → String nach A08, Entität → Kurz-ID,
/// Komponentendaten → JSON-Text, Listen elementweise).
fn out_val<'v>(v: &(dyn Val + 'v)) -> Box<dyn Val + 'v> {
    if let Some(q) = v.downcast_ref::<Qty>() {
        return match q.to_json() {
            Json::String(s) => Box::new(CelString::from(s)),
            _ => Box::new(CelNull),
        };
    }
    if let Some(e) = v.downcast_ref::<EntityVal>() {
        let id =
            e.0.short_id
                .map_or_else(|| e.0.id.0.to_string(), |s| s.to_string());
        return Box::new(CelString::from(id));
    }
    if let Some(j) = v.downcast_ref::<JsonVal>() {
        return Box::new(CelString::from(
            j.node().map(Json::to_string).unwrap_or_default(),
        ));
    }
    if let Ok(items) = <&[Box<dyn Val + 'v>]>::try_from(v) {
        let items: Vec<Box<dyn Val + 'v>> = items.iter().map(|x| out_val(x.as_ref())).collect();
        return Box::new(CelList::from(items));
    }
    v.clone_as_boxed()
}

fn value_json(v: &cel::Value) -> Result<Json, String> {
    Ok(match v {
        cel::Value::Null => Json::Null,
        cel::Value::Bool(b) => json!(b),
        cel::Value::Int(i) => json!(i),
        cel::Value::UInt(u) => json!(u),
        cel::Value::Float(f) => json!(f),
        cel::Value::String(s) => json!(s.as_str()),
        cel::Value::List(l) => Json::Array(l.iter().map(value_json).collect::<Result<_, _>>()?),
        other => return Err(format!("Ergebnis nicht darstellbar ({other:?})")),
    })
}

fn describe(e: &ExecutionError) -> String {
    match e {
        ExecutionError::NoSuchKey(k) => {
            format!("Feld «{k}» fehlt; mit has(…) prüfen, z. B. has(e.{k})")
        }
        ExecutionError::IterationBudgetExceeded { .. } => {
            format!("Iterationsbudget {MAX_ITERATIONS} überschritten")
        }
        ExecutionError::FunctionError { function, message } => format!("{function}: {message}"),
        other => other.to_string(),
    }
}

fn invalid(field: &str, col: u32, msg: &str) -> CommandError {
    CommandError::new(ErrorCode::E_VALIDATION, format!("Spalte {col}: {msg}"))
        .field(field)
        .hint(format!(
            "Ausdruck nach {LIBRARY} (B-4.5): Felder mit Komponente (e.space.usage), Grössen mit q(\"…\"), Entitäten mit ref(\"…\")."
        ))
}

struct Checker<'a> {
    env: &'a CelEnv,
    program: &'a Program,
    vars: BTreeSet<String>,
    field: &'a str,
    reads: BTreeSet<String>,
}

fn string_lit(e: &IdedExpr) -> Option<&str> {
    match &e.expr {
        Expr::Literal(LiteralValue::String(s)) => Some(s.inner()),
        _ => None,
    }
}

fn q_lit(e: &IdedExpr) -> Option<Dimension> {
    match &e.expr {
        Expr::Call(c) if c.func_name == "q" && c.args.len() == 1 => string_lit(&c.args[0])
            .and_then(|s| parse_quantity(s).ok())
            .map(|q| q.dim),
        _ => None,
    }
}

fn num_lit(e: &IdedExpr) -> bool {
    matches!(
        &e.expr,
        Expr::Literal(LiteralValue::Int(_) | LiteralValue::UInt(_) | LiteralValue::Double(_))
    )
}

const CMP: &[&str] = &["_<_", "_<=_", "_>_", "_>=_", "_==_", "_!=_", "_+_", "_-_"];

impl Checker<'_> {
    fn col(&self, e: &IdedExpr) -> u32 {
        self.program
            .source_info()
            .offset_for(e.id)
            .map_or(1, |(s, _)| s + 1)
    }

    fn err(&self, e: &IdedExpr, msg: &str) -> CommandError {
        invalid(self.field, self.col(e), msg)
    }

    /// Prüft rekursiv und liefert die Kosten nach Kostenmodell.
    fn walk(&mut self, e: &IdedExpr, mult: u64) -> Result<u64, CommandError> {
        let own = mult;
        Ok(match &e.expr {
            Expr::Unspecified | Expr::Literal(_) => own,
            Expr::Ident(name) => {
                if !self.vars.contains(name) {
                    return Err(self.err(
                        e,
                        &format!(
                            "«{name}» ist unbekannt; erlaubt: {}",
                            self.vars.iter().cloned().collect::<Vec<_>>().join(", ")
                        ),
                    ));
                }
                own
            }
            Expr::Select(s) => own + self.walk(&s.operand, mult)?,
            Expr::List(l) => {
                let mut c = own;
                for x in &l.elements {
                    c += self.walk(x, mult)?;
                }
                c
            }
            Expr::Map(m) => {
                let mut c = own;
                for en in &m.entries {
                    if let EntryExpr::MapEntry(me) = &en.expr {
                        c += self.walk(&me.key, mult)? + self.walk(&me.value, mult)?;
                    }
                }
                c
            }
            Expr::Struct(_) => {
                return Err(self.err(e, "Struktur-Literale gibt es in stk-cel v1 nicht"));
            }
            Expr::Comprehension(c) => {
                let range = self.walk(&c.iter_range, mult)?;
                let init = self.walk(&c.accu_init, mult)?;
                let mut inner = self.vars.clone();
                inner.insert(c.iter_var.clone());
                if let Some(v2) = &c.iter_var2 {
                    inner.insert(v2.clone());
                }
                inner.insert(c.accu_var.clone());
                let outer = std::mem::replace(&mut self.vars, inner);
                let body_mult = mult.saturating_mul(ASSUMED_LIST_LEN);
                let body =
                    self.walk(&c.loop_cond, body_mult)? + self.walk(&c.loop_step, body_mult)?;
                self.vars.remove(&c.iter_var);
                let res = self.walk(&c.result, mult)?;
                self.vars = outer;
                own + range + init + body + res
            }
            Expr::Call(call) => {
                let name = call.func_name.as_str();
                if let Some((_, why)) = LATER.iter().find(|(n, _)| *n == name) {
                    return Err(self.err(e, &format!("«{name}» ist noch nicht verfügbar: {why}")));
                }
                let lib_cost = LIB.iter().find(|(n, _)| *n == name).map(|(_, c)| *c);
                let known = lib_cost.is_some()
                    || self.env.env.function(name).is_some()
                    || !name.starts_with(|c: char| c.is_alphabetic())
                    || name == "has";
                if !known && call.target.is_none() {
                    return Err(
                        self.err(e, &format!("Funktion «{name}» gibt es in {LIBRARY} nicht"))
                    );
                }
                match name {
                    "q" => {
                        let Some(s) = call.args.first().and_then(string_lit) else {
                            return Err(
                                self.err(e, "q(…) braucht ein Text-Literal, z. B. q(\"125 mm\")")
                            );
                        };
                        parse_quantity(s).map_err(|m| self.err(e, &m))?;
                    }
                    "ref" => {
                        let Some(s) = call.args.first().and_then(string_lit) else {
                            return Err(self.err(
                                e,
                                "ref(…) braucht ein Text-Literal, z. B. ref(\"level:EG\")",
                            ));
                        };
                        if (self.env.resolver)(&self.env.state, s).is_none() {
                            return Err(self.err(e, &format!("Referenz «{s}» ist unbekannt")));
                        }
                    }
                    "level_of" | "system_of" | "related" | "calc" => {
                        self.reads.insert(name.to_string());
                    }
                    _ => {}
                }
                if name == "_*_"
                    && call.args.len() == 2
                    && num_lit(&call.args[0])
                    && !num_lit(&call.args[1])
                {
                    return Err(self.err(
                        &call.args[0],
                        "Zahl × Ausdruck: in stk-cel v1 steht die Grösse vorn, z. B. size.d * 2",
                    ));
                }
                if CMP.contains(&name) && call.args.len() == 2 {
                    let (a, b) = (&call.args[0], &call.args[1]);
                    match (q_lit(a), q_lit(b)) {
                        (Some(x), Some(y)) if x != y => {
                            return Err(self.err(
                                e,
                                &format!("Einheiten passen nicht: {} und {}", dim_de(x), dim_de(y)),
                            ));
                        }
                        (Some(_), None) if num_lit(b) => {
                            return Err(
                                self.err(b, "Grösse mit reiner Zahl verknüpft; q(\"…\") verwenden")
                            );
                        }
                        (None, Some(_)) if num_lit(a) => {
                            return Err(
                                self.err(a, "Grösse mit reiner Zahl verknüpft; q(\"…\") verwenden")
                            );
                        }
                        _ => {}
                    }
                }
                let mut c = own * lib_cost.unwrap_or(1);
                if let Some(t) = &call.target {
                    c += self.walk(t, mult)?;
                }
                for a in &call.args {
                    c += self.walk(a, mult)?;
                }
                c
            }
        })
    }
}
