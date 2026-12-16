//! Platzier-Kern (A26/A27): Fang, Hoehenbezug, Formstueck-Automatik, Kollision.
//!
//! Paket 18: Fangmerkmale der Referenzschicht ([`features`]) und `model.snap_points` ([`snap`]).

pub mod ahu;
pub mod align;
pub mod annotation;
pub mod auto;
pub mod check;
pub mod connect;
pub mod describe;
pub(crate) mod dxf;
pub mod entmove;
pub mod features;
pub mod fitting;
pub mod fitupdate;
pub mod ifcexport;
pub mod libload;
pub mod measure;
pub mod netz;
pub mod offset;
pub mod partupdate;
pub mod pdf;
pub mod pipe;
pub mod place;
pub mod plan;
pub(crate) mod planstil;
pub mod polyline;
pub mod ports;
pub mod propcheck;
pub mod resize;
pub mod scene;
pub mod section;
pub mod select;
pub mod setslope;
pub mod snap;
pub mod space;
pub mod svg;
pub mod system;
pub mod topology;
pub mod underlay;
pub mod update;
pub mod validate;
pub mod wall;

/// Leser für `model.snap_points`, zum Einhängen in `Session::readers`.
pub fn snap_reader() -> std::sync::Arc<dyn stk_core::jobs::ExternalReader> {
    std::sync::Arc::new(snap::SnapReader::default())
}

/// Alle Leser des Platzier-Kerns (`model.snap_points`, `network.open_ends`, `connector.list`),
/// zum Einhängen in `Session::readers`.
pub fn readers() -> Vec<(
    &'static str,
    std::sync::Arc<dyn stk_core::jobs::ExternalReader>,
)> {
    vec![
        ("model.snap_points", snap_reader()),
        ("view.render_svg", std::sync::Arc::new(svg::RenderSvgReader)),
        (
            "proposal.check",
            std::sync::Arc::new(propcheck::ProposalCheckReader),
        ),
        (
            "model.validate",
            std::sync::Arc::new(validate::ValidateReader),
        ),
        (
            "network.open_ends",
            std::sync::Arc::new(netz::OpenEndsReader),
        ),
        (
            "connector.list",
            std::sync::Arc::new(netz::ConnectorListReader),
        ),
        (
            "connector.check",
            std::sync::Arc::new(ports::ConnectorCheckReader),
        ),
        ("model.measure", std::sync::Arc::new(measure::MeasureReader)),
        (
            "network.describe",
            std::sync::Arc::new(describe::DescribeReader),
        ),
        (
            "view.section_text",
            std::sync::Arc::new(section::SectionTextReader),
        ),
        (
            "fitting.select",
            std::sync::Arc::new(select::FittingSelectReader),
        ),
    ]
}

/// Planer der Platzier- und Systembefehle (Paket 21), zum Einhängen in `Session::planners`.
pub fn planners() -> Vec<(
    &'static str,
    std::sync::Arc<dyn stk_core::jobs::ExternalPlanner>,
)> {
    vec![
        (
            "duct.create_polyline",
            std::sync::Arc::new(polyline::DuctPolylinePlanner),
        ),
        (
            "network.rebuild_topology",
            std::sync::Arc::new(topology::RebuildTopologyPlanner),
        ),
        (
            "duct.create",
            std::sync::Arc::new(polyline::DuctCreatePlanner),
        ),
        (
            "connector.connect",
            std::sync::Arc::new(connect::ConnectorConnectPlanner),
        ),
        (
            "duct.offset",
            std::sync::Arc::new(offset::DuctOffsetPlanner),
        ),
        ("part.place", std::sync::Arc::new(place::PartPlacePlanner)),
        ("ahu.place", std::sync::Arc::new(ahu::AhuPlacePlanner)),
        (
            "entity.align",
            std::sync::Arc::new(align::EntityAlignPlanner),
        ),
        (
            "entity.move",
            std::sync::Arc::new(entmove::EntityMovePlanner),
        ),
        ("check.run", std::sync::Arc::new(check::CheckRunPlanner)),
        (
            "pipe.create_polyline",
            std::sync::Arc::new(pipe::PipePlanner { two: false }),
        ),
        (
            "pipe.create",
            std::sync::Arc::new(pipe::PipePlanner { two: true }),
        ),
        ("pipe.update", std::sync::Arc::new(pipe::PipeUpdatePlanner)),
        ("wall.create", std::sync::Arc::new(wall::WallCreatePlanner)),
        (
            "view.create_plan",
            std::sync::Arc::new(plan::ViewCreatePlanPlanner),
        ),
        ("pdf.export", std::sync::Arc::new(pdf::PdfExportPlanner)),
        (
            "dxf.import",
            std::sync::Arc::new(underlay::DxfImportPlanner),
        ),
        (
            "annotation.place",
            std::sync::Arc::new(annotation::AnnotationPlacePlanner),
        ),
        (
            "space.create",
            std::sync::Arc::new(space::SpaceCreatePlanner),
        ),
        (
            "pipe.set_slope",
            std::sync::Arc::new(setslope::PipeSetSlopePlanner),
        ),
        (
            "ifc.export",
            std::sync::Arc::new(ifcexport::IfcExportPlanner),
        ),
        (
            "library.load",
            std::sync::Arc::new(libload::LibraryLoadPlanner),
        ),
        (
            "part.update",
            std::sync::Arc::new(partupdate::PartUpdatePlanner),
        ),
        (
            "fitting.auto_insert",
            std::sync::Arc::new(auto::AutoInsertPlanner),
        ),
        (
            "fitting.update",
            std::sync::Arc::new(fitupdate::FittingUpdatePlanner),
        ),
        (
            "duct.update",
            std::sync::Arc::new(update::DuctUpdatePlanner),
        ),
        (
            "duct.resize",
            std::sync::Arc::new(resize::DuctResizePlanner),
        ),
        (
            "connector.disconnect",
            std::sync::Arc::new(ports::ConnectorDisconnectPlanner),
        ),
        (
            "fitting.insert",
            std::sync::Arc::new(fitting::FittingInsertPlanner),
        ),
        (
            "system.create",
            std::sync::Arc::new(system::SystemCreatePlanner),
        ),
        (
            "system.create_subsystem",
            std::sync::Arc::new(system::SubsystemCreatePlanner),
        ),
    ]
}
