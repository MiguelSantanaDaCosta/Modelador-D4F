// Funções de geometria recebem muitos escalares (eixos, limites) e tipos
// compostos de arrasto; agrupá-los em structs só para satisfazer o lint pioraria
// a leitura. Os laços indexados de grade/matriz espelham as fórmulas do texto.
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::needless_range_loop
)]

mod app;
mod core;
mod features;
mod render;
mod scene;
#[cfg(test)]
mod seguranca_tests;

#[allow(unused_imports)]
pub(crate) use app::{App, DragPayload, Project, Tab, Tool, View2D, to_screen, to_world};
#[allow(unused_imports)]
pub(crate) use core::{handles, jobs, safeio, sketch, solid, thickness};
pub(crate) use features::enclosure;
pub(crate) use features::fritzing;
pub(crate) use features::printing::{check, export, printcheck, profile};
pub(crate) use scene::{
    circuit, combine, cuts, fcstd, finish, guides, mold, objects, objedit, picking, ports,
    primitives,
};

pub(crate) use eframe::egui;

fn main() -> eframe::Result {
    app::run()
}
