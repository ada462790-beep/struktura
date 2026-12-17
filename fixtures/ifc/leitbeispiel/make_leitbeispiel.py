"""Erzeugt fixtures/ifc/leitbeispiel/leitbeispiel.ifc (Paket 13/19, Leitbeispiel C §6.0, A V74).

Architektur-Referenzmodell, frei erfunden für Tests: Geschosse EG–3.OG (Geschosshöhe 3'500, Annahme),
im 3.OG Achsen A–D / 1–4 (Raster 6'000), Rohdecke über 3.OG mit UK +2'900 ab FBOK 3.OG (250 mm dick),
Unterzug mit UK +2'700 (200 mm unter UK Decke, 300 mm breit) entlang Achse 2, Korridorwand entlang
Achse B. GlobalIds und Kopfzeile sind fest, damit die Datei reproduzierbar ist.

Aufruf: .venv-ifcd/bin/python fixtures/ifc/leitbeispiel/make_leitbeispiel.py <ziel.ifc>
"""

import sys

import ifcopenshell
import ifcopenshell.api
import ifcopenshell.guid

STOREY = 3500.0
GRID = 6000.0
M = 0.001  # ifcopenshell.api nimmt Längen in Metern (SI); rohe Entitäten in Dateieinheit mm
_n = [0]


def gid():
    _n[0] += 1
    # feste, gültige GlobalIds: aus einer laufenden Nummer
    return ifcopenshell.guid.compress(f"{_n[0]:032x}")


def make(path):
    f = ifcopenshell.api.run("project.create_file", version="IFC4")
    run = ifcopenshell.api.run
    project = run("root.create_entity", f, ifc_class="IfcProject", name="Leitbeispiel")
    project.GlobalId = gid()
    run("unit.assign_unit", f, length={"is_metric": True, "raw": "MILLIMETERS"})
    ctx = run("context.add_context", f, context_type="Model")
    body = run("context.add_context", f, context_type="Model", context_identifier="Body",
               target_view="MODEL_VIEW", parent=ctx)
    site = run("root.create_entity", f, ifc_class="IfcSite", name="Parzelle")
    building = run("root.create_entity", f, ifc_class="IfcBuilding", name="Haus A")
    for e in (site, building):
        e.GlobalId = gid()
    run("aggregate.assign_object", f, relating_object=project, products=[site])
    run("aggregate.assign_object", f, relating_object=site, products=[building])
    storeys = []
    for i, name in enumerate(["EG", "1.OG", "2.OG", "3.OG"]):
        s = run("root.create_entity", f, ifc_class="IfcBuildingStorey", name=name)
        s.GlobalId = gid()
        s.Elevation = i * STOREY
        run("geometry.edit_object_placement", f, product=s,
            matrix=[[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, i * STOREY * M], [0, 0, 0, 1]])
        storeys.append(s)
    run("aggregate.assign_object", f, relating_object=building, products=storeys)
    og3 = storeys[3]
    z0 = 3 * STOREY

    def place(product, x, y, z, rot=0.0):
        import math
        c, s_ = math.cos(math.radians(rot)), math.sin(math.radians(rot))
        run("geometry.edit_object_placement", f, product=product,
            matrix=[[c, -s_, 0, x * M], [s_, c, 0, y * M], [0, 0, 1, z * M], [0, 0, 0, 1]])

    # Achsen A–D (x) und 1–4 (y)
    grid = run("root.create_entity", f, ifc_class="IfcGrid", name="Raster 3.OG")
    grid.GlobalId = gid()
    place(grid, 0, 0, z0)
    run("spatial.assign_container", f, relating_structure=og3, products=[grid])
    ext = 3 * GRID + 2000
    u = [f.createIfcGridAxis(t, f.createIfcPolyline([f.createIfcCartesianPoint((i * GRID, -1000.0)),
                                                     f.createIfcCartesianPoint((i * GRID, ext))]), True)
         for i, t in enumerate("ABCD")]
    v = [f.createIfcGridAxis(t, f.createIfcPolyline([f.createIfcCartesianPoint((-1000.0, i * GRID)),
                                                     f.createIfcCartesianPoint((ext, i * GRID))]), True)
         for i, t in enumerate("1234")]
    grid.UAxes, grid.VAxes = u, v

    # Rohdecke über 3.OG: UK +2'900, 250 mm, über das ganze Raster
    slab = run("root.create_entity", f, ifc_class="IfcSlab", name="Rohdecke über 3.OG", predefined_type="FLOOR")
    slab.GlobalId = gid()
    rep = run("geometry.add_slab_representation", f, context=body, depth=250.0 * M,
              polyline=[(0.0, 0.0), (3 * GRID * M, 0.0), (3 * GRID * M, 3 * GRID * M), (0.0, 3 * GRID * M)])
    run("geometry.assign_representation", f, product=slab, representation=rep)
    place(slab, 0, 0, z0 + 2900.0)
    run("spatial.assign_container", f, relating_structure=og3, products=[slab])
    run("pset.edit_pset", f, pset=run("pset.add_pset", f, product=slab, name="Pset_SlabCommon"),
        properties={"IsExternal": False, "LoadBearing": True})

    # Unterzug entlang Achse 2: UK +2'700, 300 × 200 (bis UK Decke)
    beam = run("root.create_entity", f, ifc_class="IfcBeam", name="Unterzug Achse 2", predefined_type="BEAM")
    beam.GlobalId = gid()
    prof = f.createIfcRectangleProfileDef("AREA", "UZ 300x200", None, 300.0, 200.0)
    rep = run("geometry.add_profile_representation", f, context=body, profile=prof, depth=3 * GRID * M)
    run("geometry.assign_representation", f, product=beam, representation=rep)
    # Profil in der lokalen XY-Ebene, extrudiert in lokal +Z → lokal Z auf Welt X drehen
    run("geometry.edit_object_placement", f, product=beam,
        matrix=[[0, 0, 1, 0.0], [1, 0, 0, GRID * M], [0, 1, 0, (z0 + 2700.0 + 100.0) * M], [0, 0, 0, 1]])
    run("spatial.assign_container", f, relating_structure=og3, products=[beam])

    # Korridorwand entlang Achse B, 150 mm, bis UK Decke
    wall = run("root.create_entity", f, ifc_class="IfcWall", name="Korridorwand", predefined_type="PARTITIONING")
    wall.GlobalId = gid()
    rep = run("geometry.add_wall_representation", f, context=body, length=3 * GRID * M, height=2900.0 * M, thickness=150.0 * M)
    run("geometry.assign_representation", f, product=wall, representation=rep)
    # Wand liegt lokal ab y=0 in +y (Dicke); nach 90° Drehung in −x → um halbe Dicke verschieben
    place(wall, GRID + 75.0, 0.0, z0, rot=90.0)
    run("spatial.assign_container", f, relating_structure=og3, products=[wall])

    # alle GlobalIds fest nach Entitätsnummer (auch die von ifcopenshell.api erzeugten Beziehungen)
    _n[0] = 0
    for e in sorted(f.by_type("IfcRoot"), key=lambda x: x.id()):
        e.GlobalId = gid()
    f.header.file_name.name = "leitbeispiel.ifc"
    f.header.file_name.time_stamp = "2026-12-14T00:00:00"
    f.header.file_name.originating_system = "Struktura Fixture-Skript"
    f.header.file_name.preprocessor_version = "IfcOpenShell"
    for e in f.by_type("IfcOwnerHistory"):
        e.CreationDate = 1797206400
    f.write(path)


if __name__ == "__main__":
    make(sys.argv[1])
