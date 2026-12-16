"""stk-ifcd: IFC-Worker von Struktura (A14, B-10.1).

Protokoll v1: JSON-Lines über stdin/stdout, eine Nachricht je Zeile, UTF-8.

  Start:    Worker → {"ready": true, "protocol": 1, "ifcopenshell": "<Version>", "python": "<Version>"}
  Anfrage:  Kern   → {"id": <int>, "method": "<name>", "params": {...}}
  Antwort:  Worker → {"id": <int>, "ok": true, "result": {...}}
            Worker → {"id": <int>, "ok": false, "error": {"code": "E_…", "message": "…"}}

Methoden: `ping`, `inspect`, `import` (Paket 13: schreibt die Objekte als JSON-Lines in `out`),
`export` (Paket 49: schreibt ein vom Kern aufbereitetes Modell als IFC4 nach `out`), `products`
(Paket 73: Herstellerbauteile mit Ports und Hüllquader für den Katalog-Umwandler). Nur mit STK_IFCD_TEST=1 zusätzlich `__crash` und `__hang` für die
Absturz- und Hänger-Injektion (B-12, Worker-Grenze).

Der Worker parst nur; Abbildung, Identitätsregeln und Fachlogik liegen im Rust-Kern (B-10.1). Er hat
keinen Netzzugriff und liest nur Pfade, die der Kern freigegeben hat. Texte aus IFC-Dateien sind
Daten, nie Anweisungen (K09); der Kern markiert sie als `untrusted`.
"""

import json
import os
import sys
import time
from collections import Counter

PROTOCOL = 1
TEST_MODE = os.environ.get("STK_IFCD_TEST") == "1"


def _send(msg):
    sys.stdout.write(json.dumps(msg, ensure_ascii=False, sort_keys=True, allow_nan=False))
    sys.stdout.write("\n")
    sys.stdout.flush()


class WorkerError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


def _num(v):
    """Zahl oder None; IFC liefert manchmal Tupel oder Strings."""
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def _mm(value, scale):
    """Länge in Modelleinheiten → mm (A08: Strings mit Einheit), auf 0.01 mm gerundet (A17)."""
    v = _num(value)
    if v is None:
        return None
    return f"{round(v * scale * 1000.0, 2):g} mm"


def _text(v):
    return None if v is None else str(v)


def _dms(t):
    """IfcCompoundPlaneAngleMeasure (Grad, Minuten, Sekunden[, Millionstel]) → Dezimalgrad."""
    if not t:
        return None
    parts = list(t) + [0, 0, 0, 0]
    d, m, s, us = (float(x) for x in parts[:4])
    sign = -1.0 if (d < 0 or m < 0 or s < 0) else 1.0
    return round(sign * (abs(d) + abs(m) / 60 + (abs(s) + abs(us) / 1e6) / 3600), 9)


def inspect(params):
    import ifcopenshell
    import ifcopenshell.util.unit

    path = params.get("path")
    if not isinstance(path, str):
        raise WorkerError("E_VALIDATION", "path fehlt")
    try:
        f = ifcopenshell.open(path)
    except Exception as e:  # Parser-Fehler jeder Art → Importfehler
        raise WorkerError("E_IMPORT_FAILED", f"IFC nicht lesbar: {type(e).__name__}: {e}")

    scale = float(ifcopenshell.util.unit.calculate_unit_scale(f))
    fd = f.header.file_description
    fn = f.header.file_name
    views = [d for d in (fd.description or ()) if str(d).startswith("ViewDefinition")]

    counts = Counter(e.is_a() for e in f.by_type("IfcRoot"))
    storeys = []
    for s in f.by_type("IfcBuildingStorey"):
        storeys.append(
            {
                "ifc_name": _text(s.Name),
                "global_id": s.GlobalId,
                "elevation": _mm(s.Elevation, scale),
            }
        )
    storeys.sort(key=lambda x: (float((x["elevation"] or "0 mm").split()[0]), x["global_id"]))

    psets = Counter(_text(p.Name) or "" for p in f.by_type("IfcPropertySet"))

    georef = None
    if f.schema != "IFC2X3":
        mc = f.by_type("IfcMapConversion")
        if mc:
            m = mc[0]
            crs = getattr(m, "TargetCRS", None)
            georef = {
                "kind": "map_conversion",
                "eastings": _num(m.Eastings),
                "northings": _num(m.Northings),
                "orthogonal_height": _num(m.OrthogonalHeight),
                "x_axis_abscissa": _num(m.XAxisAbscissa),
                "x_axis_ordinate": _num(m.XAxisOrdinate),
                "scale": _num(m.Scale),
                "crs": _text(getattr(crs, "Name", None)),
            }
    if georef is None:
        for site in f.by_type("IfcSite"):
            lat, lon = _dms(site.RefLatitude), _dms(site.RefLongitude)
            if lat is not None and lon is not None:
                georef = {
                    "kind": "site_reference",
                    "latitude": lat,
                    "longitude": lon,
                    "elevation": _mm(site.RefElevation, scale),
                }
                break

    return {
        "header": {
            "schema": f.schema,
            "view_definitions": [str(v) for v in views],
            "application": _text(fn.originating_system),
            "preprocessor": _text(fn.preprocessor_version),
            "author": [str(a) for a in (fn.author or ()) if a],
            "organization": [str(o) for o in (fn.organization or ()) if o],
            "timestamp": _text(fn.time_stamp),
            "file_name": _text(fn.name),
            "file_size": os.path.getsize(path),
        },
        "unit_scale": scale,
        "counts": dict(sorted(counts.items())),
        "levels": storeys,
        "psets": [{"name": n, "count": c} for n, c in sorted(psets.items(), key=lambda x: (-x[1], x[0]))],
        "georef": georef,
    }


# Räumliche Struktur und Bauteile; je IFC-Objekt eine Referenzentität (A20). Die Abbildung auf
# Kategorien macht der Kern.
IMPORT_ROOTS = ("IfcSpatialElement", "IfcElement", "IfcGrid")


def _mesh(shape):
    """Dreiecksnetz in Weltkoordinaten: Ecken in 0,01 mm (A17) als ganze Zahlen, Dreiecke als Indizes."""
    g = shape.geometry
    v = g.verts
    verts = [round(x * 100000.0) for x in v]  # m → 0,01 mm
    faces = list(g.faces)
    return {"v": verts, "f": faces}


def _tessellated(e, scale):
    """Schneller Weg für reine Dreiecksnetze (IfcTriangulatedFaceSet in der Body-Darstellung, ohne
    Mapped Items): Ecken direkt mit der Objektplatzierung transformieren, ohne Geometriekern.
    Liefert None, wenn die Darstellung etwas anderes enthält."""
    import ifcopenshell.util.placement

    rep = getattr(e, "Representation", None)
    if rep is None or getattr(e, "ObjectPlacement", None) is None:
        return None
    bodies = [r for r in rep.Representations if r.RepresentationIdentifier == "Body"]
    if len(bodies) != 1:
        return None
    items = bodies[0].Items
    if not items or not all(i.is_a("IfcTriangulatedFaceSet") and i.PnIndex is None for i in items):
        return None
    m = ifcopenshell.util.placement.get_local_placement(e.ObjectPlacement)
    k = scale * 100000.0  # Modelleinheit → 0,01 mm
    verts, faces = [], []
    for it in items:
        base = len(verts) // 3
        for x, y, z in it.Coordinates.CoordList:
            for r in range(3):
                verts.append(round((m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3]) * k))
        for a, b, c in it.CoordIndex:
            faces += [base + a - 1, base + b - 1, base + c - 1]
    return {"v": verts, "f": faces}


def _grid_axes(grid, scale, matrix):
    out = []
    for attr in ("UAxes", "VAxes", "WAxes"):
        for ax in getattr(grid, attr, None) or ():
            curve = ax.AxisCurve
            pts = getattr(curve, "Points", None)
            if pts is None or not hasattr(pts, "__len__") or len(pts) < 2:
                continue
            ends = []
            for p in (pts[0], pts[-1]):
                c = list(p.Coordinates) + [0.0] * (3 - len(p.Coordinates))
                x = [sum(matrix[r][k] * c[k] for k in range(3)) + matrix[r][3] for r in range(3)]
                ends.append([round(t * scale * 100000.0) for t in x])
            out.append({"tag": _text(ax.AxisTag), "start": ends[0], "end": ends[1]})
    return out


def import_(params):
    import ifcopenshell
    import ifcopenshell.geom
    import ifcopenshell.util.element
    import ifcopenshell.util.placement
    import ifcopenshell.util.unit

    path, out = params.get("path"), params.get("out")
    if not isinstance(path, str) or not isinstance(out, str):
        raise WorkerError("E_VALIDATION", "path und out sind Pflicht")
    include = set(params.get("include_classes") or ())
    exclude = set(params.get("exclude_classes") or ())
    summary = inspect({"path": path})
    try:
        f = ifcopenshell.open(path)
    except Exception as e:
        raise WorkerError("E_IMPORT_FAILED", f"IFC nicht lesbar: {type(e).__name__}: {e}")
    scale = summary["unit_scale"]

    objs = {}
    for root in IMPORT_ROOTS:
        for e in f.by_type(root):
            cls = e.is_a()
            if include and not any(e.is_a(c) for c in include):
                continue
            if any(e.is_a(c) for c in exclude):
                continue
            objs[e.GlobalId] = e

    meshes = {}
    skipped = Counter()
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    with_geom = [e for e in objs.values() if getattr(e, "Representation", None) is not None and not e.is_a("IfcGrid")]
    rest = []
    for e in with_geom:
        m = _tessellated(e, scale)
        if m is None:
            rest.append(e)
        else:
            meshes[e.GlobalId] = m
    if rest:
        it = ifcopenshell.geom.iterator(settings, f, max(1, min(8, os.cpu_count() or 1)), include=rest)
        if it.initialize():
            while True:
                sh = it.get()
                meshes[sh.guid] = _mesh(sh)
                if not it.next():
                    break
    for e in with_geom:
        if e.GlobalId not in meshes:
            skipped[e.is_a()] += 1

    with open(out, "w", encoding="utf-8") as w:
        for gid in sorted(objs):
            e = objs[gid]
            container = ifcopenshell.util.element.get_container(e)
            rec = {
                "global_id": gid,
                "ifc_class": e.is_a(),
                "name": _text(getattr(e, "Name", None)),
                "predefined_type": _text(ifcopenshell.util.element.get_predefined_type(e)),
                "storey": container.GlobalId if container is not None and container.is_a("IfcBuildingStorey") else None,
                "psets": ifcopenshell.util.element.get_psets(e, psets_only=False),
                "mesh": meshes.get(gid),
            }
            if e.is_a("IfcBuildingStorey"):
                rec["elevation"] = _mm(e.Elevation, scale)
            if e.is_a("IfcGrid") and getattr(e, "ObjectPlacement", None) is not None:
                m = ifcopenshell.util.placement.get_local_placement(e.ObjectPlacement)
                rec["grid_axes"] = _grid_axes(e, scale, [[float(m[r][k]) for k in range(4)] for r in range(4)])
            w.write(json.dumps(rec, ensure_ascii=False, sort_keys=True, allow_nan=False, default=str))
            w.write("\n")

    summary["objects"] = len(objs)
    summary["report"] = [
        {"code": "W_IFC_GEOMETRY_FALLBACK", "ifc_class": c, "count": n} for c, n in sorted(skipped.items())
    ]
    summary.pop("psets", None)
    return summary


EXPORT_TIMESTAMP = "1970-01-01T00:00:00"


def _gid(uuid_text, role=None):
    """IFC-GlobalId aus der eigenen UUID; abgeleitete Objekte über UUIDv5 aus Eltern-UUID und
    benannter Rolle (B-10.3.1), nie aus einem Index."""
    import uuid

    import ifcopenshell.guid

    u = uuid.UUID(uuid_text)
    if role is not None:
        u = uuid.uuid5(u, role)
    return ifcopenshell.guid.compress(u.hex)


def _project_uuid(project_id):
    import uuid

    return str(uuid.uuid5(uuid.NAMESPACE_URL, "struktura:project:" + project_id))


def export(params):
    """Modell (Format struktura-ifc-export v1) als IFC4 schreiben. Deterministisch: Objekte in
    fester Reihenfolge, fester Kopf-Zeitstempel, keine OwnerHistory."""
    import ifcopenshell

    src, out = params.get("model"), params.get("out")
    if not isinstance(src, str) or not isinstance(out, str):
        raise WorkerError("E_VALIDATION", "model und out sind Pflicht")
    with open(src, encoding="utf-8") as fh:
        m = json.load(fh)
    if m.get("format") != "struktura-ifc-export" or m.get("format_version") != 1:
        raise WorkerError("E_VALIDATION", "Exportmodell hat ein unbekanntes Format")
    f = ifcopenshell.file(schema="IFC4")
    h = f.header
    h.file_description.description = (
        "ViewDefinition [ReferenceView_V1.2]",
        "Struktura Stand {} Variante main Profil {} v{}".format(m["state"], m["profile"], m["profile_version"]),
    )
    h.file_name.name = os.path.basename(out)
    h.file_name.time_stamp = EXPORT_TIMESTAMP
    h.file_name.author = ("",)
    h.file_name.organization = ("",)
    h.file_name.preprocessor_version = "IfcOpenShell " + ifcopenshell.version
    h.file_name.originating_system = "Struktura"
    h.file_name.authorization = ""

    c = f.create_entity
    proj_uuid = _project_uuid(m["project"]["id"])
    origin = c("IfcCartesianPoint", (0.0, 0.0, 0.0))
    wcs = c("IfcAxis2Placement3D", origin, None, None)
    ctx = c("IfcGeometricRepresentationContext", None, "Model", 3, 1.0e-5, wcs, None)
    body = c("IfcGeometricRepresentationSubContext", "Body", "Model", None, None, None, None, ctx, None, "MODEL_VIEW", None)
    units = c(
        "IfcUnitAssignment",
        [
            c("IfcSIUnit", None, "LENGTHUNIT", "MILLI", "METRE"),
            c("IfcSIUnit", None, "PLANEANGLEUNIT", None, "RADIAN"),
            c("IfcSIUnit", None, "AREAUNIT", None, "SQUARE_METRE"),
            c("IfcSIUnit", None, "VOLUMEUNIT", None, "CUBIC_METRE"),
        ],
    )
    project = c("IfcProject", _gid(proj_uuid), None, m["project"]["name"], None, None, None, None, [ctx], units)
    site_pl = c("IfcLocalPlacement", None, wcs)
    site = c("IfcSite", _gid(proj_uuid, "site"), None, "Grundstück", None, None, site_pl, None, None, "ELEMENT", None, None, None, None, None)
    bld_pl = c("IfcLocalPlacement", site_pl, wcs)
    building = c("IfcBuilding", _gid(proj_uuid, "building"), None, "Gebäude", None, None, bld_pl, None, None, "ELEMENT", None, None, None)
    c("IfcRelAggregates", _gid(proj_uuid, "rel:project-site"), None, None, None, project, [site])
    c("IfcRelAggregates", _gid(proj_uuid, "rel:site-building"), None, None, None, site, [building])
    storeys = {}
    st_pl = {}
    for s in m["storeys"]:
        pl = c("IfcLocalPlacement", bld_pl, wcs)
        st = c("IfcBuildingStorey", _gid(s["uuid"]), None, s["name"], None, None, pl, None, None, "ELEMENT", float(s["elevation"]))
        storeys[s["uuid"]] = st
        st_pl[s["uuid"]] = pl
    if storeys:
        c("IfcRelAggregates", _gid(proj_uuid, "rel:building-storeys"), None, None, None, building, list(storeys.values()))

    def pset(owner_uuid, name, values, targets):
        props = []
        for k in sorted(values):
            v = values[k]
            if v is None:
                continue
            props.append(c("IfcPropertySingleValue", k, None, f.create_entity("IfcLabel", str(v)), None))
        if not props:
            return
        ps = c("IfcPropertySet", _gid(owner_uuid, "pset:" + name), None, name, None, props)
        c("IfcRelDefinesByProperties", _gid(owner_uuid, "rel:pset:" + name), None, None, None, targets, ps)

    import uuid as _uuid

    types = {}
    for t in m["types"]:
        type_uuid = str(_uuid.uuid5(_uuid.UUID(proj_uuid), "type:" + t["id"]))
        ty = c(t["class"], _gid(type_uuid), None, t["name"], None, None, None, None, None, None, t["predefined_type"])
        types[t["id"]] = (ty, [])
        pset(type_uuid, "Pset_ManufacturerTypeInformation", {"ModelLabel": t["key"]}, [ty])

    contained = {}
    port_ent = {}
    for e in m["elements"]:
        pl = c("IfcLocalPlacement", st_pl.get(e["storey"], bld_pl), wcs)
        items = []
        for k, sh in enumerate(e["shells"]):
            pts = c("IfcCartesianPointList3D", [tuple(float(x) for x in v) for v in sh["vertices"]])
            idx = [tuple(i + 1 for i in t) for t in sh["triangles"]]
            items.append(c("IfcTriangulatedFaceSet", pts, None, True, idx, None))
        rep = c("IfcShapeRepresentation", body, "Body", "Tessellation", items)
        shape = c("IfcProductDefinitionShape", None, None, [rep])
        el = c(e["class"], _gid(e["uuid"]), None, e["name"], None, e.get("object_type"), pl, shape, e["name"], e["predefined_type"])
        contained.setdefault(e["storey"], []).append(el)
        ty = types.get(e["type"])
        if ty:
            ty[1].append(el)
        props = dict(e["psets"]["STK_Herkunft"])
        props["Artikel"] = e.get("article")
        props["Groesse"] = json.dumps(e.get("size"), ensure_ascii=False, sort_keys=True) if e.get("size") is not None else None
        pset(e["uuid"], "STK_Herkunft", props, [el])
        ports = []
        for p in e["ports"]:
            n = p["normal"]
            ref = (1.0, 0.0, 0.0) if abs(n[0]) < 0.9 else (0.0, 1.0, 0.0)
            # RefDirection senkrecht zur Normale
            dot = sum(a * b for a, b in zip(ref, n))
            rd = tuple(a - dot * b for a, b in zip(ref, n))
            ax = c("IfcAxis2Placement3D", c("IfcCartesianPoint", tuple(float(x) for x in p["position"])),
                   c("IfcDirection", tuple(float(x) for x in n)), c("IfcDirection", rd))
            ppl = c("IfcLocalPlacement", pl, ax)
            port = c("IfcDistributionPort", _gid(e["uuid"], p["name"]), None, p["name"], None, None, ppl, None,
                     "NOTDEFINED", e.get("port_type", "DUCT"), e.get("system_type", "VENTILATION"))
            ports.append(port)
            port_ent[(e["uuid"], p["name"])] = port
        if ports:
            c("IfcRelNests", _gid(e["uuid"], "rel:ports"), None, None, None, el, ports)
    for t_id in sorted(types):
        ty, objs = types[t_id]
        if objs:
            c("IfcRelDefinesByType", _gid(proj_uuid, "rel:type:" + t_id), None, None, None, objs, ty)
    for s_uuid in sorted(contained):
        st = storeys.get(s_uuid)
        if st is None:
            raise WorkerError("E_EXPORT_FAILED", "Element ohne Geschoss")
        c("IfcRelContainedInSpatialStructure", _gid(s_uuid, "rel:contains"), None, None, None, contained[s_uuid], st)
    for a_uuid, a_port, b_uuid, b_port in m["connections"]:
        pa, pb = port_ent.get((a_uuid, a_port)), port_ent.get((b_uuid, b_port))
        if pa is None or pb is None:
            continue
        c("IfcRelConnectsPorts", _gid(a_uuid, "rel:connects:" + a_port + ">" + b_uuid + "." + b_port), None, None, None, pa, pb, None)
    by_uuid = {}
    for e in m["elements"]:
        by_uuid[e["uuid"]] = e
    els = {e.GlobalId: e for e in f.by_type("IfcDistributionElement")}
    for s in m["systems"]:
        sysent = c("IfcDistributionSystem", _gid(s["uuid"]), None, s["name"], None, None, s["kennung"], s.get("system_type", "VENTILATION"))
        members = [els[_gid(u)] for u in s["elements"] if _gid(u) in els]
        if members:
            c("IfcRelAssignsToGroup", _gid(s["uuid"], "rel:group"), None, None, None, members, None, sysent)
        c("IfcRelServicesBuildings", _gid(s["uuid"], "rel:services"), None, None, None, sysent, [building])

    tmp = out + ".tmp"
    f.write(tmp)
    os.replace(tmp, out)
    # Schemaprüfung (IfcOpenShell); Befunde blockieren nicht (B-10.5).
    import ifcopenshell.validate

    logger = ifcopenshell.validate.json_logger()
    try:
        ifcopenshell.validate.validate(ifcopenshell.open(out), logger, express_rules=False)
        issues = logger.statements
    except Exception as ex:  # Prüfer selbst gescheitert: melden, Export bleibt
        issues = [{"level": "error", "message": "Prüfung nicht gelaufen: " + type(ex).__name__}]
    import hashlib

    with open(out, "rb") as fh:
        digest = hashlib.blake2b(fh.read(), digest_size=16).hexdigest()
    return {
        "path": out,
        "bytes": os.path.getsize(out),
        "hash": digest,
        "entities": len(list(f)),
        "validation": {"errors": len(issues), "sample": [str(i.get("message", i))[:200] for i in issues[:5]]},
    }


def _pset_values(element):
    """Eigenschaftssätze als {Satz: {Name: Wert}}; nur Zahlen, Wahrheitswerte und Texte (≤ 500 Zeichen)."""
    import ifcopenshell.util.element

    out = {}
    for name, values in sorted(ifcopenshell.util.element.get_psets(element).items()):
        kept = {}
        for k, v in sorted(values.items()):
            if k == "id":
                continue
            if isinstance(v, bool) or isinstance(v, (int, float)):
                kept[k] = v
            elif isinstance(v, str):
                kept[k] = v[:500]
        if kept:
            out[name] = kept
    return out


def products(params):
    """Herstellerbauteil-IFC (z. B. MEPcontent) lesen: je Element mit Anschlüssen Klasse, Namen,
    Eigenschaftssätze, Hüllquader und Ports im Koordinatensystem des Elements (mm). Die Abbildung auf
    Katalogtypen macht der Kern (stk_ifc::catalog)."""
    import ifcopenshell
    import ifcopenshell.geom
    import ifcopenshell.util.element
    import ifcopenshell.util.placement
    import ifcopenshell.util.system
    import ifcopenshell.util.unit
    import numpy as np

    path = params.get("path")
    if not isinstance(path, str):
        raise WorkerError("E_VALIDATION", "path fehlt")
    try:
        f = ifcopenshell.open(path)
    except Exception as e:
        raise WorkerError("E_IMPORT_FAILED", f"IFC nicht lesbar: {type(e).__name__}: {e}")
    k = float(ifcopenshell.util.unit.calculate_unit_scale(f)) * 1000.0  # Modelleinheit → mm
    settings = ifcopenshell.geom.settings()

    def r(x):
        return round(float(x), 2) + 0.0

    out = []
    for e in sorted(f.by_type("IfcElement"), key=lambda x: x.GlobalId):
        if e.is_a("IfcDistributionPort") or e.is_a("IfcOpeningElement"):
            continue
        ports = ifcopenshell.util.system.get_ports(e)
        if getattr(e, "ObjectPlacement", None) is None:
            continue
        m = np.array(ifcopenshell.util.placement.get_local_placement(e.ObjectPlacement), dtype=float)
        inv = np.linalg.inv(m)
        bbox = None
        try:
            shape = ifcopenshell.geom.create_shape(settings, e)
            v = np.array(shape.geometry.verts, dtype=float).reshape(-1, 3) * 1000.0  # Geometrie in m
            if len(v):
                bbox = {"min": [r(x) for x in v.min(0)], "max": [r(x) for x in v.max(0)]}
        except Exception:
            bbox = None
        plist = []
        for p in ports:
            if getattr(p, "ObjectPlacement", None) is None:
                continue
            pm = inv @ np.array(ifcopenshell.util.placement.get_local_placement(p.ObjectPlacement), dtype=float)
            plist.append(
                {
                    "name": _text(p.Name),
                    "flow": _text(getattr(p, "FlowDirection", None)),
                    "predefined": _text(getattr(p, "PredefinedType", None)),
                    "system_type": _text(getattr(p, "SystemType", None)),
                    "position": [r(pm[i][3] * k) for i in range(3)],
                    "z": [round(float(pm[i][2]), 6) + 0.0 for i in range(3)],
                }
            )
        t = ifcopenshell.util.element.get_type(e)
        out.append(
            {
                "class": e.is_a(),
                "global_id": e.GlobalId,
                "name": _text(e.Name),
                "predefined": _text(getattr(e, "PredefinedType", None)),
                "type_name": _text(t.Name) if t is not None else None,
                "psets": _pset_values(e),
                "type_psets": _pset_values(t) if t is not None else {},
                "bbox": bbox,
                "ports": plist,
            }
        )
    return {"schema": f.schema, "length_unit_mm": k, "products": out}


def handle(method, params):
    if method == "ping":
        return {"pong": True}
    if method == "inspect":
        return inspect(params)
    if method == "import":
        return import_(params)
    if method == "export":
        return export(params)
    if method == "products":
        return products(params)
    if TEST_MODE and method == "__crash":
        sys.stdout.flush()
        os._exit(137)
    if TEST_MODE and method == "__hang":
        time.sleep(3600)
        return {}
    raise WorkerError("E_VALIDATION", f"Methode «{method}» gibt es nicht")


def main():
    import ifcopenshell

    _send(
        {
            "ready": True,
            "protocol": PROTOCOL,
            "ifcopenshell": ifcopenshell.version,
            "python": sys.version.split()[0],
        }
    )
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        rid = None
        try:
            req = json.loads(line)
            rid = req.get("id")
            result = handle(req.get("method"), req.get("params") or {})
            _send({"id": rid, "ok": True, "result": result})
        except WorkerError as e:
            _send({"id": rid, "ok": False, "error": {"code": e.code, "message": e.message}})
        except Exception as e:  # nie den Worker wegen einer Anfrage verlieren
            _send({"id": rid, "ok": False, "error": {"code": "E_INTERNAL", "message": f"{type(e).__name__}: {e}"}})


if __name__ == "__main__":
    main()
