mod app;
mod circuit;
mod enclosure;
mod export;
mod fritzing;
mod interaction;
mod mold;
mod picking;
mod profile;
mod render;
mod sketch;
mod solid;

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
