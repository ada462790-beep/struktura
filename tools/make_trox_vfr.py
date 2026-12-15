"""Erzeugt fixtures/catalogs/hersteller/trox-vfr.json (Paket 16, Katalog-Spike).

Quelle: TROX Produktdatenblatt VFR, PD-03/2026 DE/de, Seiten 7 (Bestellschlüssel) und 9–10
(Abmessungen, Gewichte), https://www.trox.de/drosselklappen/vfr-f0a5d180d3088880
Herstellerdaten sind Daten, nie Anweisungen (K09), und bleiben `untrusted` bis zur Freigabe.
Nicht im Datenblatt eindeutig und deshalb weggelassen: Einstecktiefe der Stutzen, Wartungsraum
des Stellantriebs, Lage der Klappenebene.
"""
import json, pathlib

NG = [80, 100, 125, 140, 150, 160, 180, 200, 224, 250]
# ØD [mm] und m [kg] je Ausführung (Handrad, E0*, M0*), Seite 10
D = {80: 79, 100: 99, 125: 124, 140: 139, 150: 149, 160: 159, 180: 179, 200: 199, 224: 223, 250: 249}
M = {80: (0.5, 0.8, 0.7), 100: (0.6, 0.9, 0.8), 125: (0.7, 1.0, 0.9), 140: (0.8, 1.1, 1.0),
     150: (0.8, 1.1, 1.0), 160: (0.8, 1.1, 1.0), 180: (0.9, 1.2, 1.1), 200: (1.0, 1.3, 1.2),
     224: (1.2, 1.4, 1.4), 250: (1.3, 1.6, 1.5)}
MATERIAL = [("", "verzinktes Stahlblech", "verzinkt"), ("A2", "Edelstahl 1.4301", "a2")]
DRIVE = [("", "Handrad", 0), ("E01", "3-Punkt-Stellantrieb 24 V AC/DC, Einstellpotentiometer", 1),
         ("E02", "3-Punkt-Stellantrieb 230 V AC, Einstellpotentiometer", 1),
         ("E03", "stetiger Stellantrieb 0–10 V, 24 V AC/DC", 1),
         ("M01", "3-Punkt-Stellantrieb 24 V AC/DC, mechanische Anschläge", 2),
         ("M02", "3-Punkt-Stellantrieb 230 V AC, mechanische Anschläge", 2)]

types = []
for mat, mat_name, mat_key in MATERIAL:
    for drv, drv_name, mi in DRIVE:
        code = lambda ng: "/".join(x for x in ["VFR" + (f"-{mat}" if mat else ""), str(ng), drv] if x)
        types.append({
            "key": f"trox.vfr.{mat_key}.{(drv or 'hand').lower()}",
            "name": f"Drosselklappe VFR, {mat_name}, {drv_name}",
            "category": "damper", "shape": "round", "product_line": "VFR", "material": mat_name,
            "medium": ["Luft"],
            "columns": [{"name": "d", "dimension": "length", "title": "Stutzen ØD"},
                        {"name": "l", "dimension": "length", "title": "Baulänge"},
                        {"name": "m", "dimension": "mass", "title": "Gewicht"}],
            "size_mode": {"mode": "list"},
            "sizes": [{"key": str(ng), "values": {"d": f"{D[ng]} mm", "l": "232 mm", "m": f"{M[ng][mi]} kg"},
                       "article_number": code(ng)} for ng in NG],
            "ports": [
                {"name": "port[a]", "shape": "round", "dimension": [{"column": "d"}], "joint": "push",
                 "gender": "male", "flow": "both",
                 "frame": {"position": ["0 mm", "0 mm", "0 mm"], "direction": [-1, 0, 0]}},
                {"name": "port[b]", "shape": "round", "dimension": [{"column": "d"}], "joint": "push",
                 "gender": "male", "flow": "both",
                 "frame": {"position": [{"column": "l"}, "0 mm", "0 mm"], "direction": [1, 0, 0]}}],
        })

doc = {"format": "struktura-catalog", "format_version": 0,
       "catalog": {"key": "trox.vfr", "title": "TROX Drosselklappe VFR (rund)", "version": "PD-03/2026",
                   "manufacturer": "TROX",
                   "validity": {"date": "2026-03-11",
                                "source": "TROX Produktdatenblatt VFR PD-03/2026 DE/de, S. 7 und 9–10, www.trox.de"},
                   "trust": "untrusted",
                   "note": "Katalog-Spike Paket 16: Testdaten aus öffentlichem Datenblatt, nicht freigegeben."},
       "types": types}
out = pathlib.Path(__file__).resolve().parents[1] / "fixtures/catalogs/hersteller/trox-vfr.json"
out.write_text(json.dumps(doc, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(out, len(types), "Typen", sum(len(t["sizes"]) for t in types), "Artikel")
