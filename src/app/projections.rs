//! Projeções das formas manuais entre as vistas.
//!
//! Uma forma de uma vista é um perfil 2D extrudado no eixo de profundidade
//! daquela vista (ou atravessando tudo, quando não tem `span`). Visto de outra
//! vista ortográfica, o prisma vira um retângulo: os extremos do perfil em um
//! eixo e o trecho de profundidade no outro.

use crate::mold::{view_point, world_point};
use crate::sketch::{Shape, ViewKind};
use glam::Vec2;

/// Retângulo `(min, max)` da forma de `source` projetado em `target`.
///
/// `fallback_depth` é usado quando a forma não tem `span` (Base ou corte
/// passante): normalmente os limites do sólido no eixo de profundidade.
pub(crate) fn rect(
    source: ViewKind,
    shape: &Shape,
    target: ViewKind,
    fallback_depth: (f32, f32),
) -> Option<(Vec2, Vec2)> {
    if source == target {
        return None;
    }
    let pts = shape.outline();
    let (mut mn, mut mx) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in &pts {
        mn = mn.min(*p);
        mx = mx.max(*p);
    }
    if !mn.is_finite() || !mx.is_finite() {
        return None;
    }
    let (d0, d1) = shape.span.unwrap_or(fallback_depth);
    let (d0, d1) = (d0.min(d1), d0.max(d1));
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for u in [mn.x, mx.x] {
        for v in [mn.y, mx.y] {
            for d in [d0, d1] {
                let p = view_point(target, world_point(source, Vec2::new(u, v), d));
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    Some((lo, hi))
}

/// Ponto do segmento `a`–`b` mais próximo de `p` (para o snap nas linhas).
pub(crate) fn nearest_on_segment(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    closest_on_segment(a, b, p)
}

/// Ponto do contorno do retângulo mais próximo de `p` (para o snap nas linhas).
pub(crate) fn nearest_edge_point(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let (lo, hi) = (a.min(b), a.max(b));
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    let mut best = corners[0];
    let mut best_d = f32::MAX;
    for i in 0..4 {
        let q = closest_on_segment(corners[i], corners[(i + 1) % 4], p);
        let d = q.distance_squared(p);
        if d < best_d {
            best_d = d;
            best = q;
        }
    }
    best
}

fn closest_on_segment(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 1e-12 {
        return a;
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    a + ab * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Corner, Geometry, Op};

    fn cut(geom: Geometry, span: Option<(f32, f32)>) -> Shape {
        let mut s = Shape::new(geom, Op::Cut);
        s.span = span;
        s
    }

    #[test]
    fn circulo_da_frontal_vira_retangulo_na_superior() {
        let s = cut(
            Geometry::Circle {
                center: Vec2::new(10.0, 5.0),
                radius: 2.0,
            },
            Some((0.0, 20.0)),
        );
        let (a, b) = rect(ViewKind::Front, &s, ViewKind::Top, (0.0, 0.0)).unwrap();
        assert!((a.x - 8.0).abs() < 1e-4 && (b.x - 12.0).abs() < 1e-4);
        // na Superior, v = -z: o trecho z 0..20 vira v -20..0
        assert!((a.y + 20.0).abs() < 1e-4 && b.y.abs() < 1e-4);
    }

    #[test]
    fn base_sem_span_usa_o_trecho_de_apoio() {
        let s = cut(
            Geometry::Rect {
                min: Vec2::new(0.0, 0.0),
                max: Vec2::new(30.0, 10.0),
                corner: Corner::default(),
            },
            None,
        );
        let (a, b) = rect(ViewKind::Front, &s, ViewKind::Right, (5.0, 25.0)).unwrap();
        // Lateral: u = -z (5..25 vira -25..-5), v = y (0..10)
        assert!((a.x + 25.0).abs() < 1e-4 && (b.x + 5.0).abs() < 1e-4);
        assert!(a.y.abs() < 1e-4 && (b.y - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_propria_vista_nao_projeta_e_o_snap_fica_na_borda() {
        let s = cut(
            Geometry::Rect {
                min: Vec2::new(10.0, 0.0),
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Some((0.0, 10.0)),
        );
        assert!(rect(ViewKind::Front, &s, ViewKind::Front, (0.0, 0.0)).is_none());

        let q = nearest_edge_point(Vec2::ZERO, Vec2::new(10.0, 10.0), Vec2::new(10.4, 4.0));
        assert!((q.x - 10.0).abs() < 1e-4 && (q.y - 4.0).abs() < 1e-4);
        let corner = nearest_edge_point(Vec2::ZERO, Vec2::new(10.0, 10.0), Vec2::new(-2.0, -3.0));
        assert!(corner.length() < 1e-4);
    }
}
