//! Formas 2D desenhadas nas vistas. Unidade: mm.
//! Em cada vista, (u, v) = (direita, cima) na tela.

use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ViewKind {
    /// Olhando de +Z: u = x, v = y. Eixo de profundidade: z
    Front,
    /// Olhando de cima: u = x, v = -z. Eixo de profundidade: y
    Top,
    /// Olhando da direita (+X): u = -z, v = y. Eixo de profundidade: x
    Right,
}

impl ViewKind {
    pub const ALL: [ViewKind; 3] = [ViewKind::Front, ViewKind::Top, ViewKind::Right];

    pub fn index(self) -> usize {
        match self {
            ViewKind::Front => 0,
            ViewKind::Top => 1,
            ViewKind::Right => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ViewKind::Front => "Frontal",
            ViewKind::Top => "Superior",
            ViewKind::Right => "Lateral",
        }
    }

    /// Nome do eixo do modelo perpendicular à vista.
    pub fn depth_axis_name(self) -> &'static str {
        match self {
            ViewKind::Front => "Z",
            ViewKind::Top => "Y",
            ViewKind::Right => "X",
        }
    }

    /// Índice (0=x,1=y,2=z) do eixo de profundidade.
    pub fn depth_axis(self) -> usize {
        match self {
            ViewKind::Front => 2,
            ViewKind::Top => 1,
            ViewKind::Right => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Op {
    /// Volume base: o sólido é a interseção das formas "Base" das 3 vistas.
    Add,
    /// Remove material (atravessa tudo, ou só um trecho se tiver profundidade).
    Cut,
    /// Une material (pino, reforço, nervura) num trecho de profundidade.
    Join,
}

impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Op::Add => "Base",
            Op::Cut => "Corta",
            Op::Join => "Une",
        }
    }
}

/// Canto arredondado (raio) ou chanfrado. size = 0 desativa.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Corner {
    pub size: f32,
    pub chamfer: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Geometry {
    Rect {
        min: Vec2,
        max: Vec2,
        corner: Corner,
    },
    Circle {
        center: Vec2,
        radius: f32,
    },
    Poly {
        pts: Vec<Vec2>,
        corners: Vec<Corner>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shape {
    pub geom: Geometry,
    pub op: Op,
    /// Trecho (de, até) no eixo de profundidade da vista, em coordenadas do modelo.
    /// Cut: None = atravessa tudo. Join: None = usa (0, 10). Add: ignorado.
    pub span: Option<(f32, f32)>,
    /// Aplica a folga do perfil de impressão (só para "Corta").
    pub fit: bool,
    /// Formas com o mesmo grupo (≠ 0) na mesma vista se movem e se apagam juntas.
    #[serde(default)]
    pub group: u32,
    /// Criada pelo gerador de caixa (substituída quando se gera de novo).
    #[serde(default)]
    pub auto: bool,
    /// Corte aplicado ANTES das uniões (ex.: cavidade da caixa, para que postes e
    /// suportes colocados dentro dela não sejam apagados).
    #[serde(default)]
    pub pre: bool,
}

pub const CIRCLE_SEGMENTS: usize = 64;

impl Shape {
    pub fn new(geom: Geometry, op: Op) -> Self {
        Shape {
            geom,
            op,
            span: if op == Op::Join {
                Some((0.0, 10.0))
            } else {
                None
            },
            fit: true,
            group: 0,
            auto: false,
            pre: false,
        }
    }

    /// Contorno em ordem anti-horária (exigido pelo cálculo 3D), com cantos aplicados.
    pub fn outline(&self) -> Vec<Vec2> {
        let mut pts = match &self.geom {
            Geometry::Rect { min, max, corner } => {
                let (a, b) = (min.min(*max), min.max(*max));
                let base = vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
                apply_corners(&base, &[*corner; 4])
            }
            Geometry::Circle { center, radius } => (0..CIRCLE_SEGMENTS)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / CIRCLE_SEGMENTS as f32;
                    *center + Vec2::new(t.cos(), t.sin()) * radius.abs()
                })
                .collect(),
            Geometry::Poly { pts, corners } => apply_corners(pts, corners),
        };
        if signed_area(&pts) < 0.0 {
            pts.reverse();
        }
        pts
    }

    pub fn is_valid(&self) -> bool {
        match &self.geom {
            Geometry::Rect { min, max, .. } => {
                (max.x - min.x).abs() > 1e-4 && (max.y - min.y).abs() > 1e-4
            }
            Geometry::Circle { radius, .. } => radius.abs() > 1e-4,
            Geometry::Poly { pts, .. } => pts.len() >= 3 && signed_area(pts).abs() > 1e-6,
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        match &self.geom {
            Geometry::Circle { center, radius } => center.distance(p) <= radius.abs(),
            _ => point_in_polygon(&self.outline(), p),
        }
    }

    pub fn translate(&mut self, d: Vec2) {
        match &mut self.geom {
            Geometry::Rect { min, max, .. } => {
                *min += d;
                *max += d;
            }
            Geometry::Circle { center, .. } => *center += d,
            Geometry::Poly { pts, .. } => pts.iter_mut().for_each(|p| *p += d),
        }
    }

    /// Espelha em torno de uma reta vertical (x = c) ou horizontal (y = c).
    pub fn mirrored(&self, vertical_axis: bool, c: f32) -> Shape {
        let f = |p: Vec2| {
            if vertical_axis {
                Vec2::new(2.0 * c - p.x, p.y)
            } else {
                Vec2::new(p.x, 2.0 * c - p.y)
            }
        };
        let mut s = self.clone();
        match &mut s.geom {
            Geometry::Rect { min, max, .. } => {
                let (a, b) = (f(*min), f(*max));
                *min = a.min(b);
                *max = a.max(b);
            }
            Geometry::Circle { center, .. } => *center = f(*center),
            Geometry::Poly { pts, .. } => pts.iter_mut().for_each(|p| *p = f(*p)),
        }
        s
    }

    /// Centro aproximado (para posicionar cópias).
    pub fn center(&self) -> Vec2 {
        let o = self.outline();
        o.iter().copied().sum::<Vec2>() / o.len().max(1) as f32
    }
}

/// Aplica raio/chanfro em cada vértice. `corners` é paralelo a `pts`.
pub fn apply_corners(pts: &[Vec2], corners: &[Corner]) -> Vec<Vec2> {
    let n = pts.len();
    if n < 3 || corners.iter().all(|c| c.size <= 0.0) {
        return pts.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..n {
        let c = corners.get(i).copied().unwrap_or_default();
        let (prev, p, next) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (la, lb) = (prev.distance(p), next.distance(p));
        if c.size <= 0.0 || la < 1e-6 || lb < 1e-6 {
            out.push(p);
            continue;
        }
        let (da, db) = ((prev - p) / la, (next - p) / lb);
        let cos = da.dot(db).clamp(-1.0, 1.0);
        let theta = cos.acos(); // ângulo interno
        if theta < 1e-3 || (std::f32::consts::PI - theta) < 1e-3 {
            out.push(p); // vértices colineares
            continue;
        }
        let half = theta / 2.0;
        let max_t = 0.5 * la.min(lb);
        if c.chamfer {
            let t = c.size.min(max_t);
            out.push(p + da * t);
            out.push(p + db * t);
        } else {
            let t = (c.size / half.tan()).min(max_t);
            let r = t * half.tan();
            let bis = (da + db).normalize_or_zero();
            let center = p + bis * (r / half.sin());
            let (t1, t2) = (p + da * t, p + db * t);
            let a1 = (t1 - center).to_angle();
            let a2 = (t2 - center).to_angle();
            let mut d = a2 - a1;
            while d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            while d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            let steps = ((d.abs() / (std::f32::consts::PI / 16.0)).ceil() as usize).max(2);
            for s in 0..=steps {
                let a = a1 + d * s as f32 / steps as f32;
                out.push(center + Vec2::new(a.cos(), a.sin()) * r);
            }
        }
    }
    out
}

pub fn signed_area(pts: &[Vec2]) -> f32 {
    let n = pts.len();
    (0..n)
        .map(|i| pts[i].perp_dot(pts[(i + 1) % n]))
        .sum::<f32>()
        * 0.5
}

pub fn is_convex(pts: &[Vec2]) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    let mut sign = 0.0f32;
    for i in 0..n {
        let c = (pts[(i + 1) % n] - pts[i]).perp_dot(pts[(i + 2) % n] - pts[(i + 1) % n]);
        if c.abs() > 1e-9 {
            if sign != 0.0 && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

fn point_in_polygon(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Os três conjuntos de formas, um por vista.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sketches {
    pub views: [Vec<Shape>; 3],
}

impl Sketches {
    pub fn view(&self, k: ViewKind) -> &Vec<Shape> {
        &self.views[k.index()]
    }
    pub fn view_mut(&mut self, k: ViewKind) -> &mut Vec<Shape> {
        &mut self.views[k.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retangulo_com_raio_tem_area_menor() {
        let r = Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner {
                    size: 3.0,
                    chamfer: false,
                },
            },
            Op::Add,
        );
        let a = signed_area(&r.outline());
        let esperado = 200.0 - (4.0 - std::f32::consts::PI) * 9.0; // 4 cantos de raio 3
        assert!((a - esperado).abs() < 0.2, "{a} vs {esperado}");
    }

    #[test]
    fn chanfro_remove_triangulos() {
        let r = Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner {
                    size: 2.0,
                    chamfer: true,
                },
            },
            Op::Add,
        );
        let a = signed_area(&r.outline());
        assert!((a - (200.0 - 4.0 * 2.0)).abs() < 1e-3, "{a}");
    }
}
