//! Formas prontas da biblioteca (estilo Tinkercad): cada uma vira uma forma
//! 2D comum, centrada no ponto escolhido.

use crate::sketch::{Corner, Geometry, regular_polygon};
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PrimKind {
    Box,
    Cylinder,
    Slot,
    Hexagon,
    Triangle,
    Polygon,
}

impl PrimKind {
    pub(crate) const ALL: [PrimKind; 6] = [
        PrimKind::Box,
        PrimKind::Cylinder,
        PrimKind::Slot,
        PrimKind::Hexagon,
        PrimKind::Triangle,
        PrimKind::Polygon,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            PrimKind::Box => "Caixa",
            PrimKind::Cylinder => "Cilindro",
            PrimKind::Slot => "Ranhura",
            PrimKind::Hexagon => "Hexágono",
            PrimKind::Triangle => "Triângulo",
            PrimKind::Polygon => "Polígono",
        }
    }

    /// Usa diâmetro (círculo circunscrito) em vez de largura e altura.
    pub(crate) fn uses_diameter(self) -> bool {
        matches!(
            self,
            PrimKind::Cylinder | PrimKind::Hexagon | PrimKind::Polygon
        )
    }
}

/// Tipo e medidas (mm) da próxima forma colocada.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PrimSpec {
    pub(crate) kind: PrimKind,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) diameter: f32,
    /// Lados do polígono regular.
    pub(crate) sides: u32,
    /// Altura do relevo ou profundidade do furo quando colocada numa face 3D.
    pub(crate) depth: f32,
}

impl Default for PrimSpec {
    fn default() -> Self {
        Self {
            kind: PrimKind::Box,
            width: 20.0,
            height: 10.0,
            diameter: 10.0,
            sides: 5,
            depth: 4.0,
        }
    }
}

impl PrimSpec {
    pub(crate) fn geometry(&self, at: Vec2) -> Geometry {
        let (w, h) = (self.width.abs().max(0.1), self.height.abs().max(0.1));
        let d = self.diameter.abs().max(0.1);
        match self.kind {
            PrimKind::Box => Geometry::Rect {
                min: at - Vec2::new(w / 2.0, h / 2.0),
                max: at + Vec2::new(w / 2.0, h / 2.0),
                corner: Corner::default(),
            },
            PrimKind::Cylinder => Geometry::Circle {
                center: at,
                radius: d / 2.0,
            },
            PrimKind::Slot => Geometry::Slot {
                center: at,
                length: w.max(h),
                width: w.min(h),
                angle: if h > w {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.0
                },
            },
            PrimKind::Hexagon => regular_polygon(at, d / 2.0, 6, std::f32::consts::FRAC_PI_2),
            PrimKind::Polygon => regular_polygon(
                at,
                d / 2.0,
                self.sides.clamp(3, 64) as usize,
                std::f32::consts::FRAC_PI_2,
            ),
            PrimKind::Triangle => Geometry::Poly {
                pts: vec![
                    at + Vec2::new(-w / 2.0, -h / 2.0),
                    at + Vec2::new(w / 2.0, -h / 2.0),
                    at + Vec2::new(0.0, h / 2.0),
                ],
                corners: vec![Corner::default(); 3],
            },
        }
    }

    /// Trecho de profundidade ao colocar na face `anchor` (normal `sign`):
    /// furo entra no material; relevo sai da face.
    pub(crate) fn span(&self, cut: bool, anchor: f32, sign: f32) -> (f32, f32) {
        let d = self.depth.abs().max(0.1);
        match (cut, sign >= 0.0) {
            (true, true) => (anchor - d, anchor + 1.0),
            (true, false) => (anchor - 1.0, anchor + d),
            (false, true) => (anchor - 0.05, anchor + d),
            (false, false) => (anchor - d, anchor + 0.05),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Op, Shape};

    fn bbox(g: Geometry) -> (Vec2, Vec2) {
        let pts = Shape::new(g, Op::Add).outline();
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        (lo, hi)
    }

    #[test]
    fn toda_forma_e_valida_e_fica_centrada_no_ponto() {
        let at = Vec2::new(12.0, -7.0);
        let mut s = PrimSpec::default();
        for kind in PrimKind::ALL {
            s.kind = kind;
            let g = s.geometry(at);
            assert!(Shape::new(g.clone(), Op::Add).is_valid(), "{kind:?}");
            let (lo, hi) = bbox(g);
            let c = (lo + hi) / 2.0;
            // triângulo e polígonos ímpares não são simétricos no eixo y
            let tol = if matches!(kind, PrimKind::Triangle | PrimKind::Polygon) {
                s.height.max(s.diameter) * 0.2
            } else {
                1e-3
            };
            assert!((c - at).length() < tol, "{kind:?}: {c:?}");
        }
    }

    #[test]
    fn medidas_viram_tamanho() {
        let mut s = PrimSpec {
            width: 30.0,
            height: 8.0,
            diameter: 14.0,
            ..PrimSpec::default()
        };
        let (lo, hi) = bbox(s.geometry(Vec2::ZERO));
        assert!((hi.x - lo.x - 30.0).abs() < 1e-3 && (hi.y - lo.y - 8.0).abs() < 1e-3);
        s.kind = PrimKind::Cylinder;
        let (lo, hi) = bbox(s.geometry(Vec2::ZERO));
        assert!((hi.x - lo.x - 14.0).abs() < 0.1);
        s.kind = PrimKind::Hexagon;
        match s.geometry(Vec2::ZERO) {
            Geometry::Poly { pts, .. } => assert_eq!(pts.len(), 6),
            _ => panic!("hexágono deveria ser polígono"),
        }
        s.kind = PrimKind::Polygon;
        s.sides = 9;
        match s.geometry(Vec2::ZERO) {
            Geometry::Poly { pts, .. } => assert_eq!(pts.len(), 9),
            _ => panic!(),
        }
    }

    #[test]
    fn furo_entra_e_relevo_sai_da_face() {
        let s = PrimSpec {
            depth: 3.0,
            ..PrimSpec::default()
        };
        let (a, b) = s.span(true, 20.0, 1.0);
        assert!((20.0 - a - 3.0).abs() < 1e-4 && b > 20.0);
        let (a, b) = s.span(false, 20.0, 1.0);
        assert!(a < 20.0 && (b - 23.0).abs() < 1e-4);
        let (a, b) = s.span(false, 0.0, -1.0);
        assert!((a + 3.0).abs() < 1e-4 && b > 0.0);
    }
}
