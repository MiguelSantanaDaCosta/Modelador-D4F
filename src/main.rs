mod app;
mod render;
#[cfg(test)]
mod seguranca_tests;

// Camadas de baixo (crates do workspace), com os mesmos nomes de antes para que
// `crate::solid`, `crate::mold`, `crate::enclosure`... continuem valendo no app.
pub(crate) use m3d_features as features;

#[allow(unused_imports)]
pub(crate) use app::{App, DragPayload, Project, Tab, Tool, View2D, to_screen, to_world};
#[allow(unused_imports)]
pub(crate) use m3d_core::{handles, jobs, safeio, sketch, solid, thickness};
pub(crate) use m3d_features::enclosure;
pub(crate) use m3d_features::fritzing;
pub(crate) use m3d_features::printing::{check, export, printcheck, profile};
pub(crate) use m3d_scene::{
    circuit, combine, cuts, fcstd, finish, guides, mold, objects, objedit, picking, ports,
    primitives,
};

pub(crate) use eframe::egui;

fn main() -> eframe::Result {
    app::run()
}
