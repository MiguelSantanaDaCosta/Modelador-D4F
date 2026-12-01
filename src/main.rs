mod app;
mod core;
mod features;
mod scene;
mod interaction;
mod render;

#[allow(unused_imports)]
pub(crate) use core::{circuit, sketch, solid};
pub(crate) use features::enclosure;
pub(crate) use scene::{mold, picking};
pub(crate) use features::fritzing;
pub(crate) use features::printing::{export, profile};
#[allow(unused_imports)]
pub(crate) use app::{App, DragPayload, Project, Tab, Tool, View2D, to_screen, to_world};

use eframe::egui::{self, PointerButton, Pos2, Rect};
use glam::{Vec2, Vec3};
use mold::{PlacedMold, view_point};
use sketch::{Shape, ViewKind};
use solid::BuildOpts;
use std::hash::{Hash, Hasher};

fn main() -> eframe::Result {
    app::run()
}
