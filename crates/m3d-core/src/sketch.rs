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
            Op::Add => "Base extrudada",
            Op::Cut => "Corte extrudado",
            Op::Join => "Saliência extrudada",
        }
    }

    /// Nome curto para botões e listas.
    pub fn short(self) -> &'static str {
        match self {
            Op::Add => "Base",
            Op::Cut => "Corte",
            Op::Join => "Saliência",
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
    /// Oblongo (stadium): comprimento total e largura, girado em torno do centro.
    Slot {
        center: Vec2,
        length: f32,
        width: f32,
        angle: f32,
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
    /// Nome do recurso criado pelo usuário (ex.: "Texto ECHOES"), mostrado na
    /// árvore. Vazio em formas desenhadas à mão.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Espessura da parede (mm). 0 = sólido; maior que 0 = oco: só uma parede
    /// com essa espessura, medida para dentro do contorno (como a polilinha).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wall: f32,
    /// Camada a que a forma pertence (vale para qualquer vista). 0 = "Padrão".
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub layer: u32,
}

fn is_zero_id(v: &u32) -> bool {
    *v == 0
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Espessura de parede padrão das polilinhas novas (mm).
pub const DEFAULT_WALL: f32 = 2.0;

/// Maior coordenada aceita em uma forma (mm): 100 m.
pub const COORD_MAX: f32 = 1.0e5;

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
            name: String::new(),
            wall: 0.0,
            layer: 0,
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
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            } => slot_outline(*center, *length, *width, *angle),
            Geometry::Poly { pts, corners } => apply_corners(pts, corners),
        };
        if signed_area(&pts) < 0.0 {
            pts.reverse();
        }
        pts
    }

    /// Todos os números da forma são finitos e dentro de ±`COORD_MAX`? Valores
    /// absurdos (vindos de um projeto adulterado ou corrompido) fariam o código
    /// nativo do Manifold lançar uma exceção C++ e derrubar o programa.
    pub fn is_sane(&self) -> bool {
        let ok = |v: f32| v.is_finite() && v.abs() <= COORD_MAX;
        let v2 = |p: &Vec2| ok(p.x) && ok(p.y);
        let geom = match &self.geom {
            Geometry::Rect { min, max, corner } => v2(min) && v2(max) && ok(corner.size),
            Geometry::Circle { center, radius } => v2(center) && ok(*radius),
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            } => v2(center) && ok(*length) && ok(*width) && angle.is_finite(),
            Geometry::Poly { pts, corners } => {
                pts.len() <= 100_000 && pts.iter().all(v2) && corners.iter().all(|c| ok(c.size))
            }
        };
        geom && self.span.is_none_or(|(a, b)| ok(a) && ok(b)) && ok(self.wall) && self.wall >= 0.0
    }

    pub fn is_valid(&self) -> bool {
        self.is_sane() && self.has_area()
    }

    fn has_area(&self) -> bool {
        match &self.geom {
            Geometry::Rect { min, max, .. } => {
                (max.x - min.x).abs() > 1e-4 && (max.y - min.y).abs() > 1e-4
            }
            Geometry::Circle { radius, .. } => radius.abs() > 1e-4,
            Geometry::Slot { length, width, .. } => length.abs() > 1e-4 && width.abs() > 1e-4,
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
            Geometry::Slot { center, .. } => *center += d,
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
            Geometry::Slot { center, angle, .. } => {
                *center = f(*center);
                *angle = if vertical_axis {
                    std::f32::consts::PI - *angle
                } else {
                    -*angle
                };
            }
            Geometry::Poly { pts, .. } => pts.iter_mut().for_each(|p| *p = f(*p)),
        }
        s
    }

    /// Espelha em torno da reta que passa por `a` e `b`. Retas verticais e
    /// horizontais mantêm o tipo da forma; as inclinadas viram polígono (menos
    /// círculos e ranhuras, que só mudam de lugar e de ângulo).
    pub fn reflected(&self, a: Vec2, b: Vec2) -> Option<Shape> {
        let d = (b - a).try_normalize()?;
        if d.x.abs() < 1e-5 {
            return Some(self.mirrored(true, a.x));
        }
        if d.y.abs() < 1e-5 {
            return Some(self.mirrored(false, a.y));
        }
        let f = |p: Vec2| {
            let v = p - a;
            a + d * (2.0 * d.dot(v)) - v
        };
        let mut s = self.clone();
        match &mut s.geom {
            Geometry::Circle { center, .. } => *center = f(*center),
            Geometry::Slot { center, angle, .. } => {
                *center = f(*center);
                *angle = 2.0 * d.to_angle() - *angle;
            }
            _ => {
                let mut pts: Vec<Vec2> = self.outline().iter().map(|p| f(*p)).collect();
                pts.reverse(); // o espelho inverte o sentido; o contorno deve ser anti-horário
                let n = pts.len();
                s.geom = Geometry::Poly {
                    pts,
                    corners: vec![Corner::default(); n],
                };
            }
        }
        Some(s)
    }

    /// Posição dos vértices clicáveis (cantos do retângulo ou pontos do polígono).
    pub fn vertices(&self) -> Vec<Vec2> {
        match &self.geom {
            Geometry::Rect { min, max, .. } => {
                vec![*min, Vec2::new(max.x, min.y), *max, Vec2::new(min.x, max.y)]
            }
            Geometry::Poly { pts, .. } => pts.clone(),
            _ => vec![],
        }
    }

    /// Arredonda (ou chanfra) o vértice `i`. No retângulo o canto vale para os quatro.
    pub fn set_corner(&mut self, i: usize, size: f32, chamfer: bool) -> bool {
        let c = Corner { size, chamfer };
        match &mut self.geom {
            Geometry::Rect { corner, .. } => {
                *corner = c;
                true
            }
            Geometry::Poly { corners, pts } => {
                corners.resize(pts.len(), Corner::default());
                if let Some(x) = corners.get_mut(i) {
                    *x = c;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Gira 90° no plano da vista, em torno do próprio centro.
    pub fn rotate90(&mut self) {
        let around = self.center();
        let rot = |p: Vec2| around + Vec2::new(-(p.y - around.y), p.x - around.x);
        match &mut self.geom {
            Geometry::Rect { min, max, .. } => {
                let (a, b) = (rot(*min), rot(*max));
                *min = a.min(b);
                *max = a.max(b);
            }
            Geometry::Circle { center, .. } => *center = rot(*center),
            Geometry::Slot { center, angle, .. } => {
                *center = rot(*center);
                *angle = (*angle + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::PI);
            }
            Geometry::Poly { pts, .. } => pts.iter_mut().for_each(|p| *p = rot(*p)),
        }
    }

    /// Largura e altura editáveis na caixa de dimensões (None se a forma não
    /// tem medidas simples, como polígonos livres).
    pub fn size(&self) -> Option<(f32, f32)> {
        match &self.geom {
            Geometry::Rect { min, max, .. } => {
                let d = (*max - *min).abs();
                Some((d.x, d.y))
            }
            Geometry::Circle { radius, .. } => Some((radius * 2.0, radius * 2.0)),
            Geometry::Slot { length, width, .. } => Some((*length, *width)),
            Geometry::Poly { .. } => None,
        }
    }

    /// Redimensiona mantendo o centro. Círculo usa só `w` (diâmetro); ranhura
    /// mantém o comprimento maior ou igual à largura.
    pub fn set_size(&mut self, w: f32, h: f32) {
        let (w, h) = (w.abs().max(0.1), h.abs().max(0.1));
        match &mut self.geom {
            Geometry::Rect { min, max, .. } => {
                let c = (*min + *max) / 2.0;
                *min = c - Vec2::new(w, h) / 2.0;
                *max = c + Vec2::new(w, h) / 2.0;
            }
            Geometry::Circle { radius, .. } => *radius = w / 2.0,
            Geometry::Slot { length, width, .. } => {
                *width = h;
                *length = w.max(h);
            }
            Geometry::Poly { .. } => {}
        }
    }

    /// Centro aproximado (para posicionar cópias).
    pub fn center(&self) -> Vec2 {
        if let Geometry::Slot { center, .. } = &self.geom {
            return *center;
        }
        let o = self.outline();
        o.iter().copied().sum::<Vec2>() / o.len().max(1) as f32
    }
}

/// Contorno de um oblongo com `length` total e `width` de largura, girado por
/// `angle` (radianos, 0 = eixo X).
fn slot_outline(center: Vec2, length: f32, width: f32, angle: f32) -> Vec<Vec2> {
    const CAP_SEGMENTS: usize = 24;
    let width = width.abs().max(1e-4);
    let length = length.abs().max(width);
    let r = width / 2.0;
    if length - width <= 1e-4 {
        return (0..CIRCLE_SEGMENTS)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / CIRCLE_SEGMENTS as f32;
                center + Vec2::new(t.cos(), t.sin()) * r
            })
            .collect();
    }
    let half = (length - width) / 2.0;
    let dir = Vec2::new(angle.cos(), angle.sin());
    let normal = Vec2::new(-dir.y, dir.x);
    let (c0, c1) = (center - dir * half, center + dir * half);
    let mut pts = Vec::with_capacity(2 * CAP_SEGMENTS + 2);
    pts.push(c0 - normal * r);
    for i in 0..=CAP_SEGMENTS {
        let a =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / CAP_SEGMENTS as f32;
        pts.push(c1 + dir * (a.cos() * r) + normal * (a.sin() * r));
    }
    pts.push(c0 + normal * r);
    for i in 1..=CAP_SEGMENTS {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / CAP_SEGMENTS as f32;
        pts.push(c0 + dir * (a.cos() * r) + normal * (a.sin() * r));
    }
    pts.pop();
    pts
}

/// Polígono regular em ordem anti-horária, com o primeiro vértice em `rotation`.
pub fn regular_polygon(center: Vec2, radius: f32, sides: usize, rotation: f32) -> Geometry {
    let n = sides.max(3);
    let r = radius.abs();
    let pts = (0..n)
        .map(|i| {
            let a = rotation + std::f32::consts::TAU * i as f32 / n as f32;
            center + Vec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    Geometry::Poly {
        pts,
        corners: vec![Corner::default(); n],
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

/// Camada: agrupa formas de qualquer vista. Oculta = fora do desenho e do 3D;
/// travada = aparece e entra no 3D, mas não dá para selecionar nem mexer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
}

/// Os três conjuntos de formas, um por vista.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sketches {
    pub views: [Vec<Shape>; 3],
    /// Camadas (a 0, "Padrão", existe de forma implícita até ser editada).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    /// Camada que recebe as formas novas.
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub active_layer: u32,
}

impl Sketches {
    pub fn layer(&self, id: u32) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// Camada para editar; a 0 é criada na lista se ainda for implícita.
    pub fn layer_mut(&mut self, id: u32) -> Option<&mut Layer> {
        if id == 0 {
            self.ensure_default_layer();
        }
        self.layers.iter_mut().find(|l| l.id == id)
    }

    /// Camadas para mostrar: a "Padrão" aparece mesmo sem estar na lista.
    pub fn layers_for_display(&self) -> Vec<Layer> {
        let mut v = self.layers.clone();
        if self.layer(0).is_none() {
            v.insert(
                0,
                Layer {
                    id: 0,
                    name: "Padrão".into(),
                    visible: true,
                    locked: false,
                },
            );
        }
        v
    }

    /// Camadas desconhecidas contam como visíveis e destravadas.
    pub fn is_visible(&self, s: &Shape) -> bool {
        self.layer(s.layer).is_none_or(|l| l.visible)
    }

    pub fn is_locked(&self, s: &Shape) -> bool {
        self.layer(s.layer).is_some_and(|l| l.locked)
    }

    /// Dá para clicar, arrastar e editar a forma?
    pub fn is_pickable(&self, s: &Shape) -> bool {
        self.is_visible(s) && !self.is_locked(s)
    }

    /// Garante a camada 0 na lista (para poder ocultá-la e travá-la).
    pub fn ensure_default_layer(&mut self) {
        if self.layer(0).is_none() {
            self.layers.insert(
                0,
                Layer {
                    id: 0,
                    name: "Padrão".into(),
                    visible: true,
                    locked: false,
                },
            );
        }
    }

    pub fn add_layer(&mut self, name: impl Into<String>) -> u32 {
        self.ensure_default_layer();
        let id = self.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            visible: true,
            locked: false,
        });
        id
    }

    /// Apaga a camada; as formas dela voltam para a "Padrão". A 0 não se apaga.
    pub fn remove_layer(&mut self, id: u32) -> bool {
        if id == 0 || self.layer(id).is_none() {
            return false;
        }
        self.layers.retain(|l| l.id != id);
        for s in self.views.iter_mut().flatten() {
            if s.layer == id {
                s.layer = 0;
            }
        }
        if self.active_layer == id {
            self.active_layer = 0;
        }
        true
    }

    pub fn shapes_in_layer(&self, id: u32) -> usize {
        self.views
            .iter()
            .flatten()
            .filter(|s| s.layer == id)
            .count()
    }

    /// Remove a lista de camadas (usado para não filtrar duas vezes).
    pub fn without_layers(mut self) -> Sketches {
        self.layers.clear();
        self
    }

    pub fn has_hidden(&self) -> bool {
        self.layers.iter().any(|l| !l.visible)
    }

    /// Cópia sem as formas de camadas ocultas (o que vai para o 3D).
    pub fn visible_only(&self) -> Sketches {
        let mut out = self.clone();
        for v in out.views.iter_mut() {
            v.retain(|s| self.is_visible(s));
        }
        out
    }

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

    #[test]
    fn slot_tem_pontas_redondas_e_gira_em_torno_do_centro() {
        let mut s = Shape::new(
            Geometry::Slot {
                center: Vec2::new(10.0, 0.0),
                length: 20.0,
                width: 6.0,
                angle: 0.0,
            },
            Op::Cut,
        );
        let pts = s.outline();
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        assert!(
            (lo.x - 0.0).abs() < 1e-4 && (hi.x - 20.0).abs() < 1e-4,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo.y + 3.0).abs() < 1e-4 && (hi.y - 3.0).abs() < 1e-4,
            "{lo:?} {hi:?}"
        );
        let area = signed_area(&pts);
        let esperado = (20.0 - 6.0) * 6.0 + std::f32::consts::PI * 9.0;
        assert!((area - esperado).abs() < 0.5, "{area} vs {esperado}");
        assert!(s.contains(Vec2::new(10.0, 2.9)));
        assert!(!s.contains(Vec2::new(10.0, 3.1)));

        s.rotate90();
        match &s.geom {
            Geometry::Slot {
                center,
                angle,
                length,
                width,
            } => {
                assert!(
                    (*center - Vec2::new(10.0, 0.0)).length() < 1e-4,
                    "{center:?}"
                );
                assert!((*angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
                assert!((*length - 20.0).abs() < 1e-4 && (*width - 6.0).abs() < 1e-4);
            }
            _ => panic!("slot virou outra geometria"),
        }
        let pts = s.outline();
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        assert!(
            (lo.x - 7.0).abs() < 1e-4 && (hi.x - 13.0).abs() < 1e-4,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo.y + 10.0).abs() < 1e-4 && (hi.y - 10.0).abs() < 1e-4,
            "{lo:?} {hi:?}"
        );
    }

    #[test]
    fn poligono_regular_tem_lados_e_area_corretos() {
        let g = regular_polygon(Vec2::new(5.0, -2.0), 10.0, 6, std::f32::consts::FRAC_PI_2);
        let pts = Shape::new(g, Op::Add).outline();
        assert_eq!(pts.len(), 6);
        assert!(
            (pts[0] - Vec2::new(5.0, 8.0)).length() < 1e-4,
            "primeiro vértice deve seguir a rotação: {:?}",
            pts[0]
        );
        for p in &pts {
            assert!((p.distance(Vec2::new(5.0, -2.0)) - 10.0).abs() < 1e-4);
        }
        let esperado = 3.0 * 3f32.sqrt() / 2.0 * 100.0;
        assert!((signed_area(&pts) - esperado).abs() < 0.01);
    }
}

#[cfg(test)]
mod tests_dimensoes {
    use super::*;

    #[test]
    fn redimensionar_mantem_o_centro() {
        let mut r = Shape::new(
            Geometry::Rect {
                min: Vec2::new(0.0, 0.0),
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        );
        assert_eq!(r.size(), Some((20.0, 10.0)));
        r.set_size(40.0, 6.0);
        assert_eq!(r.size(), Some((40.0, 6.0)));
        assert!((r.center() - Vec2::new(10.0, 5.0)).length() < 1e-4);

        let mut c = Shape::new(
            Geometry::Circle {
                center: Vec2::new(3.0, 4.0),
                radius: 2.0,
            },
            Op::Cut,
        );
        c.set_size(10.0, 99.0);
        assert_eq!(c.size(), Some((10.0, 10.0)));
        assert!((c.center() - Vec2::new(3.0, 4.0)).length() < 1e-4);

        let mut s = Shape::new(
            Geometry::Slot {
                center: Vec2::ZERO,
                length: 20.0,
                width: 6.0,
                angle: 0.0,
            },
            Op::Cut,
        );
        s.set_size(4.0, 8.0); // comprimento nunca fica menor que a largura
        assert_eq!(s.size(), Some((8.0, 8.0)));
    }

    #[test]
    fn poligono_livre_nao_tem_dimensoes_simples() {
        let p = Shape::new(regular_polygon(Vec2::ZERO, 5.0, 5, 0.0), Op::Add);
        assert_eq!(p.size(), None);
    }
}
