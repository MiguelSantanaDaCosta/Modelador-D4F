//! Especificação dos recortes feitos clicando numa face (ferramenta "Corte 3D").

use crate::ports::{self, PortKind};
use crate::sketch::{Corner, Geometry};
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CutKind {
    Round,
    Rect,
    Slot,
    Port(PortKind),
}

impl CutKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            CutKind::Round => "Furo redondo",
            CutKind::Rect => "Janela retangular",
            CutKind::Slot => "Slot / oblongo",
            CutKind::Port(k) => k.label(),
        }
    }
}

/// Forma e medidas (mm) do próximo recorte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CutSpec {
    pub(crate) kind: CutKind,
    /// Diâmetro do furo redondo.
    pub(crate) diameter: f32,
    /// Largura e altura (retângulo, slot e saídas).
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl Default for CutSpec {
    fn default() -> Self {
        Self {
            kind: CutKind::Round,
            diameter: 5.0,
            width: 12.0,
            height: 6.0,
        }
    }
}

impl CutSpec {
    /// Troca o tipo; saídas da paleta carregam as medidas nominais do perfil.
    pub(crate) fn set_kind(&mut self, kind: CutKind) {
        self.kind = kind;
        if let CutKind::Port(p) = kind {
            let (w, h) = p.nominal_size();
            self.width = w;
            self.height = h;
        }
    }

    /// Geometria 2D centrada em `at`, no plano da face.
    pub(crate) fn geometry(&self, at: Vec2) -> Geometry {
        let (w, h) = (self.width.abs().max(0.1), self.height.abs().max(0.1));
        match self.kind {
            CutKind::Round => Geometry::Circle {
                center: at,
                radius: self.diameter.abs().max(0.1) / 2.0,
            },
            CutKind::Rect => Geometry::Rect {
                min: at - Vec2::new(w / 2.0, h / 2.0),
                max: at + Vec2::new(w / 2.0, h / 2.0),
                corner: Corner::default(),
            },
            // Comprimento total `w`, largura `h`; o maior lado é o eixo.
            CutKind::Slot => Geometry::Slot {
                center: at,
                length: w.max(h),
                width: w.min(h),
                angle: if h > w {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.0
                },
            },
            CutKind::Port(k) => ports::profile(k, at, w, h),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Op, Shape};

    fn bbox(g: Geometry) -> (Vec2, Vec2) {
        let pts = Shape::new(g, Op::Cut).outline();
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        (lo, hi)
    }

    #[test]
    fn formas_ficam_centradas_no_ponto() {
        let at = Vec2::new(10.0, -4.0);
        let mut s = CutSpec::default();
        for kind in [CutKind::Round, CutKind::Rect, CutKind::Slot] {
            s.set_kind(kind);
            let (lo, hi) = bbox(s.geometry(at));
            assert!(((lo + hi) / 2.0 - at).length() < 1e-3, "{kind:?}");
        }
    }

    #[test]
    fn medidas_viram_tamanho_da_forma() {
        let mut s = CutSpec {
            diameter: 8.0,
            width: 20.0,
            height: 6.0,
            ..CutSpec::default()
        };
        let (lo, hi) = bbox(s.geometry(Vec2::ZERO));
        assert!(((hi.x - lo.x) - 8.0).abs() < 0.05, "{lo:?} {hi:?}");
        s.set_kind(CutKind::Slot);
        let (lo, hi) = bbox(s.geometry(Vec2::ZERO));
        assert!(((hi.x - lo.x) - 20.0).abs() < 1e-3 && ((hi.y - lo.y) - 6.0).abs() < 1e-3);
    }

    #[test]
    fn saida_usa_medida_nominal_do_perfil() {
        let mut s = CutSpec::default();
        s.set_kind(CutKind::Port(PortKind::UsbC));
        assert_eq!((s.width, s.height), PortKind::UsbC.nominal_size());
        assert!(Shape::new(s.geometry(Vec2::ZERO), Op::Cut).is_valid());
    }
}
