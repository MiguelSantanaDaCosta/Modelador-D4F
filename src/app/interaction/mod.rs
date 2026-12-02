//! Interações do usuário com as vistas e o 3D, e o histórico do projeto.

mod assembly;
mod input3d;
mod placing;
mod project;
mod shapes;
#[cfg(test)]
mod tests;

use super::*;
use picking::Ray;

pub(crate) enum Drag3D {
    Mold {
        index: usize,
        original: Vec3,
        start: Vec3,
    },
    Group {
        shapes: Vec<(ViewKind, usize, Shape)>,
        start: Vec3,
        view: ViewKind,
    },
    /// Arrasta a caixa inteira (e seus componentes) pelo mundo.
    Box { original: Vec3, start: Vec3 },
}
