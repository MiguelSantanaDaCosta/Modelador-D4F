//! Alças de redimensionar das formas simples (retângulo, círculo, ranhura):
//! onde ficam e como a forma muda quando uma alça é arrastada.

use crate::sketch::{Geometry, Shape};
use glam::Vec2;

/// Tamanho mínimo (mm) que uma alça deixa a forma ter.
const MIN_SIZE: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    /// Cantos do retângulo: 0 = (min,min), 1 = (max,min), 2 = (max,max), 3 = (min,max).
    RectCorner(u8),
    /// Lados do retângulo: 0 = embaixo, 1 = direita, 2 = em cima, 3 = esquerda.
    RectEdge(u8),
    /// Pontos do círculo (0..4 em volta): todos ajustam o raio.
    Radius(u8),
    /// Pontas da ranhura (sinal na direção do eixo): ajusta o comprimento.
    SlotLength(i8),
    /// Lados da ranhura (sinal na perpendicular): ajusta a largura.
    SlotWidth(i8),
}

impl Handle {
    /// Alças que mexem num só eixo de tela (para o cursor de redimensionar).
    pub fn is_horizontal_edge(self) -> bool {
        matches!(self, Handle::RectEdge(1) | Handle::RectEdge(3))
    }

    pub fn is_vertical_edge(self) -> bool {
        matches!(self, Handle::RectEdge(0) | Handle::RectEdge(2))
    }
}

/// Alças da forma com a posição de cada uma (vazio para polígonos livres).
pub fn handles(s: &Shape) -> Vec<(Handle, Vec2)> {
    match &s.geom {
        Geometry::Rect { min, max, .. } => {
            let (a, b) = (min.min(*max), min.max(*max));
            let c = (a + b) / 2.0;
            vec![
                (Handle::RectCorner(0), Vec2::new(a.x, a.y)),
                (Handle::RectCorner(1), Vec2::new(b.x, a.y)),
                (Handle::RectCorner(2), Vec2::new(b.x, b.y)),
                (Handle::RectCorner(3), Vec2::new(a.x, b.y)),
                (Handle::RectEdge(0), Vec2::new(c.x, a.y)),
                (Handle::RectEdge(1), Vec2::new(b.x, c.y)),
                (Handle::RectEdge(2), Vec2::new(c.x, b.y)),
                (Handle::RectEdge(3), Vec2::new(a.x, c.y)),
            ]
        }
        Geometry::Circle { center, radius } => (0..4u8)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2 * f32::from(i);
                (
                    Handle::Radius(i),
                    *center + Vec2::new(a.cos(), a.sin()) * *radius,
                )
            })
            .collect(),
        Geometry::Slot {
            center,
            length,
            width,
            angle,
        } => {
            let u = Vec2::new(angle.cos(), angle.sin());
            let v = Vec2::new(-u.y, u.x);
            vec![
                (Handle::SlotLength(1), *center + u * (length / 2.0)),
                (Handle::SlotLength(-1), *center - u * (length / 2.0)),
                (Handle::SlotWidth(1), *center + v * (width / 2.0)),
                (Handle::SlotWidth(-1), *center - v * (width / 2.0)),
            ]
        }
        Geometry::Poly { .. } => vec![],
    }
}

/// Alça mais próxima de `p` dentro de `tol` (mesma unidade do desenho).
pub fn hit(s: &Shape, p: Vec2, tol: f32) -> Option<Handle> {
    handles(s)
        .into_iter()
        .map(|(h, pos)| (h, pos.distance(p)))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| h)
}

/// Arrasta a alça `h` até `to`, mudando a forma. O lado oposto (ou o centro)
/// fica parado e a forma nunca fica menor que `MIN_SIZE`.
pub fn resize(s: &mut Shape, h: Handle, to: Vec2) {
    match (&mut s.geom, h) {
        (Geometry::Rect { min, max, .. }, Handle::RectCorner(i)) => {
            let (mut a, mut b) = (min.min(*max), min.max(*max));
            match i {
                0 => a = to,
                1 => {
                    b.x = to.x;
                    a.y = to.y;
                }
                2 => b = to,
                _ => {
                    a.x = to.x;
                    b.y = to.y;
                }
            }
            set_rect(min, max, a, b);
        }
        (Geometry::Rect { min, max, .. }, Handle::RectEdge(i)) => {
            let (mut a, mut b) = (min.min(*max), min.max(*max));
            match i {
                0 => a.y = to.y,
                1 => b.x = to.x,
                2 => b.y = to.y,
                _ => a.x = to.x,
            }
            set_rect(min, max, a, b);
        }
        (Geometry::Circle { center, radius }, Handle::Radius(_)) => {
            *radius = center.distance(to).max(MIN_SIZE / 2.0);
        }
        (
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            },
            Handle::SlotLength(_),
        ) => {
            let u = Vec2::new(angle.cos(), angle.sin());
            *length = (2.0 * (to - *center).dot(u).abs()).max(*width);
        }
        (
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            },
            Handle::SlotWidth(_),
        ) => {
            let v = Vec2::new(-angle.sin(), angle.cos());
            *width = (2.0 * (to - *center).dot(v).abs()).clamp(MIN_SIZE, *length);
        }
        _ => {}
    }
}

/// Grava o retângulo [a, b] garantindo ordem e tamanho mínimo.
fn set_rect(min: &mut Vec2, max: &mut Vec2, a: Vec2, b: Vec2) {
    let (lo, mut hi) = (a.min(b), a.max(b));
    if hi.x - lo.x < MIN_SIZE {
        hi.x = lo.x + MIN_SIZE;
    }
    if hi.y - lo.y < MIN_SIZE {
        hi.y = lo.y + MIN_SIZE;
    }
    *min = lo;
    *max = hi;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Corner, Op};

    fn rect() -> Shape {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(0.0, 0.0),
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        )
    }

    #[test]
    fn retangulo_tem_oito_alcas_nos_cantos_e_lados() {
        let h = handles(&rect());
        assert_eq!(h.len(), 8);
        let pos = |k: Handle| h.iter().find(|(x, _)| *x == k).unwrap().1;
        assert_eq!(pos(Handle::RectCorner(2)), Vec2::new(20.0, 10.0));
        assert_eq!(pos(Handle::RectEdge(1)), Vec2::new(20.0, 5.0));
        assert_eq!(pos(Handle::RectEdge(2)), Vec2::new(10.0, 10.0));
    }

    #[test]
    fn arrastar_canto_move_so_ele_e_aresta_so_um_eixo() {
        let mut s = rect();
        resize(&mut s, Handle::RectCorner(2), Vec2::new(30.0, 16.0));
        assert_eq!(s.size(), Some((30.0, 16.0)));
        // o canto oposto (min) não se mexeu
        assert!((s.center() - Vec2::new(15.0, 8.0)).length() < 1e-4);
        resize(&mut s, Handle::RectEdge(3), Vec2::new(10.0, 99.0));
        assert_eq!(s.size(), Some((20.0, 16.0)), "aresta esquerda só muda x");
        resize(&mut s, Handle::RectCorner(0), Vec2::new(5.0, 4.0));
        assert_eq!(s.size(), Some((25.0, 12.0)));
    }

    #[test]
    fn passar_do_lado_oposto_inverte_sem_quebrar_e_ha_tamanho_minimo() {
        let mut s = rect();
        resize(&mut s, Handle::RectEdge(1), Vec2::new(-10.0, 5.0));
        let (w, h) = s.size().unwrap();
        assert!(
            (w - 10.0).abs() < 1e-4 && (h - 10.0).abs() < 1e-4,
            "{w}×{h}"
        );
        resize(&mut s, Handle::RectCorner(2), Vec2::new(-10.0, 0.0));
        let (w, h) = s.size().unwrap();
        assert!(w >= MIN_SIZE && h >= MIN_SIZE);
    }

    #[test]
    fn circulo_ajusta_o_raio_por_qualquer_alca() {
        let mut c = Shape::new(
            Geometry::Circle {
                center: Vec2::new(5.0, 5.0),
                radius: 2.0,
            },
            Op::Cut,
        );
        assert_eq!(handles(&c).len(), 4);
        resize(&mut c, Handle::Radius(3), Vec2::new(5.0, 13.0));
        assert_eq!(c.size(), Some((16.0, 16.0)));
        assert!((c.center() - Vec2::new(5.0, 5.0)).length() < 1e-4);
        resize(&mut c, Handle::Radius(0), Vec2::new(5.0, 5.0));
        assert!(c.size().unwrap().0 >= MIN_SIZE);
    }

    #[test]
    fn ranhura_comprimento_e_largura_respeitam_o_eixo_girado() {
        let mut s = Shape::new(
            Geometry::Slot {
                center: Vec2::ZERO,
                length: 20.0,
                width: 6.0,
                angle: std::f32::consts::FRAC_PI_2, // vertical
            },
            Op::Cut,
        );
        let h = handles(&s);
        let ponta = h
            .iter()
            .find(|(k, _)| *k == Handle::SlotLength(1))
            .unwrap()
            .1;
        assert!((ponta - Vec2::new(0.0, 10.0)).length() < 1e-4, "{ponta:?}");
        resize(&mut s, Handle::SlotLength(1), Vec2::new(0.0, 15.0));
        assert_eq!(s.size(), Some((30.0, 6.0)));
        resize(&mut s, Handle::SlotWidth(1), Vec2::new(-5.0, 0.0));
        assert_eq!(s.size(), Some((30.0, 10.0)));
        // largura nunca passa do comprimento, e o comprimento nunca fica < largura
        resize(&mut s, Handle::SlotWidth(1), Vec2::new(500.0, 0.0));
        assert_eq!(s.size(), Some((30.0, 30.0)));
        resize(&mut s, Handle::SlotLength(1), Vec2::new(0.0, 1.0));
        assert_eq!(s.size(), Some((30.0, 30.0)));
    }

    #[test]
    fn poligono_livre_nao_tem_alcas_e_o_acerto_pega_a_mais_proxima() {
        let p = Shape::new(
            crate::sketch::regular_polygon(Vec2::ZERO, 5.0, 5, 0.0),
            Op::Add,
        );
        assert!(handles(&p).is_empty());
        assert_eq!(hit(&p, Vec2::ZERO, 100.0), None);
        let r = rect();
        assert_eq!(
            hit(&r, Vec2::new(19.5, 9.6), 1.0),
            Some(Handle::RectCorner(2))
        );
        assert_eq!(
            hit(&r, Vec2::new(10.0, 5.0), 1.0),
            None,
            "centro não é alça"
        );
    }
}
