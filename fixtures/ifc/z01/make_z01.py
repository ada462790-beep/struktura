"""Erzeugt ein synthetisches Referenzmodell nach Z01 «Mittel» für Messungen (Paket 13, G4b).

Bürobau mit 8 Geschossen und 400 Räumen (50 je Geschoss), Wände, Decken, Stützen, Türen, Fenster und
Möblierung als Dreiecksnetze, je Objekt Psets. Mit `--target-mb` wird die Möblierung so lange
ergänzt, bis die Datei etwa die Zielgrösse hat (Z01: 150 MB). Frei erfunden, nur für Messungen; die
Datei wird nicht eingecheckt.

Aufruf: .venv-ifcd/bin/python -I fixtures/ifc/z01/make_z01.py <ziel.ifc> [--target-mb 150]
"""

import math
import sys

import ifcopenshell
import ifcopenshell.guid

STOREYS = 8
H = 3600.0
NX, NY = 10, 5  # 50 Räume je Geschoss
RX, RY = 6000.0, 5000.0


def main(path, target_mb):
    f = ifcopenshell.file(schema="IFC4")
    n = [0]

    def gid():
        n[0] += 1
        return ifcopenshell.guid.compress(f"{n[0]:032x}")

    pt = lambda *c: f.createIfcCartesianPoint([float(x) for x in c])
    d = lambda *c: f.createIfcDirection([float(x) for x in c])
    origin = f.createIfcAxis2Placement3D(pt(0, 0, 0), d(0, 0, 1), d(1, 0, 0))
    owner = None
    unit = f.createIfcSIUnit(None, "LENGTHUNIT", "MILLI", "METRE")
    units = f.createIfcUnitAssignment([unit])
    ctx = f.createIfcGeometricRepresentationContext(None, "Model", 3, 1e-5, origin, None)
    body = f.createIfcGeometricRepresentationSubContext("Body", "Model", None, None, None, None, ctx, None, "MODEL_VIEW", None)
    project = f.createIfcProject(gid(), owner, "Z01 Mittel", None, None, None, None, [ctx], units)

    def placement(rel, x, y, z, rot=0.0):
        c, s = math.cos(rot), math.sin(rot)
        return f.createIfcLocalPlacement(rel, f.createIfcAxis2Placement3D(pt(x, y, z), d(0, 0, 1), d(c, s, 0)))

    def extrusion(w, l, h):
        prof = f.createIfcRectangleProfileDef("AREA", None, f.createIfcAxis2Placement2D(pt(w / 2, l / 2), None), w, l)
        solid = f.createIfcExtrudedAreaSolid(prof, None, d(0, 0, 1), h)
        rep = f.createIfcShapeRepresentation(body, "Body", "SweptSolid", [solid])
        return f.createIfcProductDefinitionShape(None, None, [rep])

    def mesh(seg, r, h):
        # Zylinderartiges Netz mit `seg` Segmenten (Möbel, Geräte): viele Koordinaten wie in Revit-Exporten.
        coords = []
        for k in range(seg):
            a = 2 * math.pi * k / seg
            coords.append((r * math.cos(a), r * math.sin(a), 0.0))
            coords.append((r * math.cos(a), r * math.sin(a), h))
        tris = []
        for k in range(seg):
            a, b, c2, d2 = 2 * k + 1, 2 * k + 2, (2 * k + 2) % (2 * seg) + 1, (2 * k + 3) % (2 * seg) + 1
            tris += [(a, c2, b), (b, c2, d2)]
        pl = f.createIfcCartesianPointList3D(coords)
        fs = f.createIfcTriangulatedFaceSet(pl, None, None, tris, None)
        rep = f.createIfcShapeRepresentation(body, "Body", "Tessellation", [fs])
        return f.createIfcProductDefinitionShape(None, None, [rep])

    def pset(objs, name, props):
        ps = f.createIfcPropertySet(gid(), owner, name, None,
                                    [f.createIfcPropertySingleValue(k, None, v, None) for k, v in props])
        f.createIfcRelDefinesByProperties(gid(), owner, None, None, objs, ps)

    site = f.createIfcSite(gid(), owner, "Parzelle", None, None, placement(None, 0, 0, 0), None, None, "ELEMENT", None, None, None, None, None)
    bld = f.createIfcBuilding(gid(), owner, "Bürobau", None, None, placement(site.ObjectPlacement, 0, 0, 0), None, None, "ELEMENT", None, None, None)
    f.createIfcRelAggregates(gid(), owner, None, None, project, [site])
    f.createIfcRelAggregates(gid(), owner, None, None, site, [bld])
    storeys, contained = [], []
    for i in range(STOREYS):
        st = f.createIfcBuildingStorey(gid(), owner, f"{i}.OG" if i else "EG", None, None,
                                       placement(bld.ObjectPlacement, 0, 0, i * H), None, None, "ELEMENT", i * H)
        storeys.append(st)
        contained.append([])
    f.createIfcRelAggregates(gid(), owner, None, None, bld, storeys)

    label = lambda v: f.createIfcLabel(v)
    boolean = lambda v: f.createIfcBoolean(v)
    length = lambda v: f.createIfcLengthMeasure(v)
    for i, st in enumerate(storeys):
        sp = st.ObjectPlacement
        spaces = []
        for x in range(NX):
            for y in range(NY):
                s = f.createIfcSpace(gid(), owner, f"{i}.{x:02d}{y}", None, None, placement(sp, x * RX, y * RY, 0),
                                     extrusion(RX, RY, H - 300), "Büro", "ELEMENT", "INTERNAL", None)
                spaces.append(s)
                pset([s], "Pset_SpaceCommon", [("Reference", label(f"R{i}{x}{y}")), ("IsExternal", boolean(False))])
        f.createIfcRelAggregates(gid(), owner, None, None, st, spaces)
        els = contained[i]
        for x in range(NX + 1):
            w = f.createIfcWall(gid(), owner, f"IW {i}-{x}", None, None, placement(sp, x * RX, 0, 0, math.pi / 2),
                                extrusion(NY * RY, 150, H - 300), None, "PARTITIONING")
            els.append(w)
        for y in range(NY + 1):
            w = f.createIfcWall(gid(), owner, f"IW {i}-y{y}", None, None, placement(sp, 0, y * RY, 0),
                                extrusion(NX * RX, 150, H - 300), None, "PARTITIONING")
            els.append(w)
        slab = f.createIfcSlab(gid(), owner, f"Decke über {i}", None, None, placement(sp, 0, 0, H - 300),
                               extrusion(NX * RX, NY * RY, 300), None, "FLOOR")
        els.append(slab)
        for x in range(NX):
            for y in range(NY):
                els.append(f.createIfcColumn(gid(), owner, f"ST {i}{x}{y}", None, None, placement(sp, x * RX, y * RY, 0),
                                             extrusion(300, 300, H - 300), None, "COLUMN"))
                els.append(f.createIfcDoor(gid(), owner, f"TU {i}{x}{y}", None, None, placement(sp, x * RX + 1000, y * RY, 0),
                                           extrusion(1000, 150, 2100), None, 2100.0, 1000.0, "DOOR", None, None))
                els.append(f.createIfcWindow(gid(), owner, f"FE {i}{x}{y}", None, None, placement(sp, x * RX + 3000, y * RY, 900),
                                             extrusion(1500, 150, 1500), None, 1500.0, 1500.0, "WINDOW", None, None))
        pset(els, "Pset_WallCommon", [("FireRating", label("EI30")), ("LoadBearing", boolean(False)),
                                     ("Width", length(150.0))])

    # Möblierung, bis die Zielgrösse erreicht ist (Grösse grob über Entitätszahl geschätzt).
    k = 0
    while True:
        i = k % STOREYS
        sp = storeys[i].ObjectPlacement
        x, y = (k * 7919) % int(NX * RX), (k * 104729) % int(NY * RY)
        p = f.createIfcFurniture(gid(), owner, f"Möbel {k}", None, None, placement(sp, x, y, 0), mesh(24, 400, 750), None, "TABLE")
        contained[i].append(p)
        if k % 50 == 0:
            pset([p], "Pset_FurnitureTypeCommon", [("Style", label(f"Typ {k % 17}")), ("NominalHeight", length(750.0))])
        k += 1
        if k % 10000 == 0 and len(f.to_string()) > target_mb * 1_000_000:
            break
    for i, st in enumerate(storeys):
        f.createIfcRelContainedInSpatialStructure(gid(), owner, None, None, contained[i], st)
    f.write(path)
    print(f"{path}: {k} Möbel, {len(f.by_type('IfcProduct'))} Produkte")


if __name__ == "__main__":
    args = sys.argv[1:]
    target = 150.0
    if "--target-mb" in args:
        j = args.index("--target-mb")
        target = float(args[j + 1])
        del args[j:j + 2]
    main(args[0], target)
