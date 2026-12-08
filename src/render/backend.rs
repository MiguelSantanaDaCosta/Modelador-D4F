//! Fronteira entre a interface e quem desenha a cena 3D.
//!
//! O `App` descreve o quadro ([`Frame`]) e pede uma imagem a um [`Renderer`].
//! Hoje há um só backend, o rasterizador por software (`CpuRaster`). Um backend
//! de GPU (wgpu) entra implementando o mesmo trait, sem tocar no resto do app.
//! Critério para escrevê-lo e números medidos: `docs/05-renderizacao.md`.

use super::{Ghost, Material};
use crate::solid::Solid;
use eframe::egui::ColorImage;
use glam::{Mat4, Vec3};

/// Tudo que um backend precisa para desenhar um quadro.
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    /// Projeção × vista.
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub solid: Option<&'a Solid>,
    /// Peças "fantasma" (componentes, montagem, objetos importados).
    pub ghosts: &'a [Ghost],
    pub wireframe: bool,
    pub material: &'a Material,
    /// Suavização máxima: 1 = rápido (câmera em movimento), 2 = final.
    pub max_ss: usize,
}

pub trait Renderer {
    /// Nome para diagnóstico e para a interface.
    fn name(&self) -> &'static str;

    /// Desenha o quadro. Fundo transparente; a imagem tem `width × height`
    /// (ou o múltiplo de suavização que o backend reduzir de volta).
    fn render(&self, frame: &Frame) -> ColorImage;
}

/// Rasterizador por software com z-buffer e suavização.
pub struct CpuRaster;

impl Renderer for CpuRaster {
    fn name(&self) -> &'static str {
        "CPU (z-buffer)"
    }

    fn render(&self, f: &Frame) -> ColorImage {
        super::render_ss(
            f.width,
            f.height,
            f.view_proj,
            f.eye,
            f.solid,
            f.ghosts,
            f.wireframe,
            f.material,
            f.max_ss,
        )
    }
}
