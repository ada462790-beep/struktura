"""Erzeugt `geraet-synthetisch.ifc`: ein frei erfundenes Lüftungsgerät (kein Herstellerprodukt) im
Aufbau eines Hersteller-Bauteil-IFCs (Revit-Export wie bei MEPcontent), für `library from-ifc`
(Paket 73). Masse und Namen sind erfunden.

    STK_IFCD_PYTHON fixtures/ifc/hersteller/make_geraet.py fixtures/ifc/hersteller/geraet-synthetisch.ifc

- IfcHeatExchanger 700 × 600 × 800 mm (x × y × z), Ursprung hinten Mitte unten (y 0 … −600)
- vier Luftanschlüsse oben (Ø160, Eigenschaft «Duct Diameter»), z-Achse in Strömungsrichtung
- zwei Kondensatabläufe unten (Ø32, «Drain Diameter»), ein Stromanschluss SOURCEANDSINK
"""

import sys

import ifcopenshell
import ifcopenshell.api
import ifcopenshell.api.context
import ifcopenshell.api.geometry
import ifcopenshell.api.project
import ifcopenshell.guid
import ifcopenshell.api.pset
import ifcopenshell.api.root
import ifcopenshell.api.system
import ifcopenshell.api.unit
import numpy as np


def main(out):
    f = ifcopenshell.api.project.create_file(version="IFC4")
    # feste Kennungen und Kopf, damit die Datei reproduzierbar ist
    project = ifcopenshell.api.root.create_entity(f, ifc_class="IfcProject", name="Geräte-Testbibliothek")
    ifcopenshell.api.unit.assign_unit(f)  # mm
    model = ifcopenshell.api.context.add_context(f, context_type="Model")
    body = ifcopenshell.api.context.add_context(
        f, context_type="Model", context_identifier="Body", target_view="MODEL_VIEW", parent=model
    )
    dev = ifcopenshell.api.root.create_entity(f, ifc_class="IfcHeatExchanger", name="Testgerät TG-350 R")
    ifcopenshell.api.geometry.edit_object_placement(f, product=dev, matrix=np.eye(4))
    # Hüllquader x −350…350, y −600…0, z 0…800 als Extrusion
    profile = f.createIfcRectangleProfileDef("AREA", None, f.createIfcAxis2Placement2D(f.createIfcCartesianPoint((0.0, -300.0))), 700.0, 600.0)
    solid = f.createIfcExtrudedAreaSolid(
        profile, f.createIfcAxis2Placement3D(f.createIfcCartesianPoint((0.0, 0.0, 0.0))), f.createIfcDirection((0.0, 0.0, 1.0)), 800.0
    )
    rep = f.createIfcShapeRepresentation(body, "Body", "SweptSolid", [solid])
    ifcopenshell.api.geometry.assign_representation(f, product=dev, representation=rep)
    ps = ifcopenshell.api.pset.add_pset(f, product=dev, name="Dimensions")
    ifcopenshell.api.pset.edit_pset(f, pset=ps, properties={"Width": 700.0, "Depth": 600.0, "Height": 800.0})
    ps = ifcopenshell.api.pset.add_pset(f, product=dev, name="Other")
    ifcopenshell.api.pset.edit_pset(f, pset=ps, properties={"Duct Diameter": 160.0, "Drain Diameter": 32.0})
    ps = ifcopenshell.api.pset.add_pset(f, product=dev, name="Identity Data")
    ifcopenshell.api.pset.edit_pset(
        f, pset=ps, properties={"Article Type": "TG-350 R", "Manufacturer": "Musterlüftung", "Manufacturer Art. No.": "TG350R"}
    )
    ports = [
        ("SOURCE", (-200.0, -150.0, 800.0), (0.0, 0.0, 1.0)),
        ("SINK", (200.0, -150.0, 800.0), (0.0, 0.0, -1.0)),
        ("SINK", (-200.0, -450.0, 800.0), (0.0, 0.0, -1.0)),
        ("SOURCE", (200.0, -450.0, 800.0), (0.0, 0.0, 1.0)),
        ("SINK", (-250.0, -300.0, 5.0), (0.0, 0.0, 1.0)),
        ("SINK", (250.0, -300.0, 5.0), (0.0, 0.0, 1.0)),
        ("SOURCEANDSINK", (0.0, -300.0, 820.0), (0.0, 0.0, 1.0)),
    ]
    for flow, pos, z in ports:
        port = ifcopenshell.api.root.create_entity(f, ifc_class="IfcDistributionPort", name="Port")
        port.FlowDirection = flow
        x = (1.0, 0.0, 0.0) if abs(z[0]) < 0.9 else (0.0, 1.0, 0.0)
        m = np.eye(4)
        m[:3, 2] = z
        m[:3, 0] = x
        m[:3, 1] = np.cross(z, x)
        m[:3, 3] = pos
        ifcopenshell.api.geometry.edit_object_placement(f, product=port, matrix=m, is_si=False)
        ifcopenshell.api.system.assign_port(f, element=dev, port=port)
    # deterministische GlobalIds
    for i, e in enumerate(f.by_type("IfcRoot")):
        e.GlobalId = ifcopenshell.guid.compress(f"{i + 1:032x}")
    f.header.file_name.time_stamp = "2026-12-16T00:00:00"
    f.write(out)


if __name__ == "__main__":
    main(sys.argv[1])
