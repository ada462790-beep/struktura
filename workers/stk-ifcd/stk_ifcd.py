"""stk-ifcd: IFC-Worker von Struktura (A14, B-10.1).

Protokoll v1: JSON-Lines über stdin/stdout, eine Nachricht je Zeile, UTF-8.

  Start:    Worker → {"ready": true, "protocol": 1, "ifcopenshell": "<Version>", "python": "<Version>"}
  Anfrage:  Kern   → {"id": <int>, "method": "<name>", "params": {...}}
  Antwort:  Worker → {"id": <int>, "ok": true, "result": {...}}
            Worker → {"id": <int>, "ok": false, "error": {"code": "E_…", "message": "…"}}

Methoden: `ping`, `inspect`. Nur mit STK_IFCD_TEST=1 zusätzlich `__crash` und `__hang` für die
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


def handle(method, params):
    if method == "ping":
        return {"pong": True}
    if method == "inspect":
        return inspect(params)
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
