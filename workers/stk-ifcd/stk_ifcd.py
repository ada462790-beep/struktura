"""stk-ifcd: IFC-Worker von Struktura (A14, B-10.1).

Protokoll v1: JSON-Lines über stdin/stdout, eine Nachricht je Zeile, UTF-8.

  Start:    Worker → {"ready": true, "protocol": 1, "ifcopenshell": "<Version>", "python": "<Version>"}
  Anfrage:  Kern   → {"id": <int>, "method": "<name>", "params": {...}}
  Antwort:  Worker → {"id": <int>, "ok": true, "result": {...}}
            Worker → {"id": <int>, "ok": false, "error": {"code": "E_…", "message": "…"}}

Methoden: `ping`, `inspect`, `import` (Paket 13: schreibt die Objekte als JSON-Lines in `out`). Nur mit STK_IFCD_TEST=1 zusätzlich `__crash` und `__hang` für die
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


def handle(method, params):
    if method == "ping":
        return {"pong": True}
    if method == "inspect":
        return inspect(params)
    if method == "import":
        return import_(params)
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
