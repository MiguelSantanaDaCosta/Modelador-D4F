//! Gerador de caixa ao redor dos moldes + recursos (parafusos, suportes, encaixes).
//!
//! Tudo vira formas normais nas vistas (Base / Une / Corta), então pode ser movido,
//! editado e exportado como qualquer outra forma. Formas geradas ficam marcadas como
//! `auto` e são substituídas quando se gera de novo.
//!
//! Montagem: a caixa fica aberta em cima; a tampa fica sobre ela, com uma borda
//! (lip) que entra na cavidade. Y é a altura.

mod ui;

use crate::mold::{PlacedMold, view_rect};
use crate::ports::{self, PortKind};
use crate::sketch::{Corner, Geometry, Op, Shape, ViewKind};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Part {
    #[default]
    Base,
    Lid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ScrewMode {
    /// Furo piloto para parafuso autoatarraxante direto no plástico
    SelfTap,
    /// Furo com folga (parafuso passa livre)
    Clearance,
    /// Furo para inserto metálico de rosca (aquecido)
    Insert,
}

impl ScrewMode {
    pub fn label(self) -> &'static str {
        match self {
            ScrewMode::SelfTap => "Autoatarraxante (piloto)",
            ScrewMode::Clearance => "Passante (folga)",
            ScrewMode::Insert => "Inserto de rosca",
        }
    }
}

/// Diâmetro do furo para um parafuso de diâmetro nominal `d` (mm).
pub fn hole_diameter(mode: ScrewMode, d: f32) -> f32 {
    match mode {
        ScrewMode::SelfTap => (d * 0.8 * 10.0).round() / 10.0,
        ScrewMode::Clearance => d + 0.4,
        ScrewMode::Insert => d + 1.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SnapKind {
    None,
    /// Ressalto na borda da tampa que entra num rebaixo da parede
    Bump,
    /// Gancho flexível: língua cortada na borda da tampa com ressalto na ponta
    Hook,
}

/// Onde ficam as orelhas de fixação da caixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EarLayout {
    #[default]
    None,
    /// Uma orelha no meio de cada lado menor (±X).
    TwoSides,
    /// Duas orelhas em cada lado menor (±X), perto dos cantos.
    FourCorners,
}

impl EarLayout {
    pub const ALL: [EarLayout; 3] = [EarLayout::None, EarLayout::TwoSides, EarLayout::FourCorners];

    pub fn label(self) -> &'static str {
        match self {
            EarLayout::None => "Sem orelhas",
            EarLayout::TwoSides => "2 orelhas (uma em cada lado)",
            EarLayout::FourCorners => "4 orelhas (nos cantos)",
        }
    }
}

/// Abas com furo, na base da caixa, para parafusá-la numa superfície.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ears {
    pub layout: EarLayout,
    /// Quanto a aba sai para fora da parede.
    pub len: f32,
    /// Largura da aba ao longo da parede.
    pub width: f32,
    /// Espessura da aba (a partir do fundo da caixa).
    pub thick: f32,
    /// Diâmetro do furo de fixação.
    pub hole: f32,
}

impl Default for Ears {
    fn default() -> Self {
        Ears {
            layout: EarLayout::None,
            len: 10.0,
            width: 12.0,
            thick: 3.0,
            hole: 4.2,
        }
    }
}

/// Reforços triangulares (cotovelos) nos cantos internos da caixa.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Braces {
    pub on: bool,
    /// Comprimento de cada cateto ao longo das paredes.
    pub size: f32,
    /// Altura a partir do piso.
    pub height: f32,
}

impl Default for Braces {
    fn default() -> Self {
        Braces {
            on: false,
            size: 8.0,
            height: 10.0,
        }
    }
}

/// Dobradiça de pino na parede de trás: dois apoios na caixa e um nó com pino
/// na tampa. A tampa é montada flexionando levemente os apoios.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hinge {
    pub on: bool,
    /// Diâmetro do pino.
    pub pin_d: f32,
    /// Folga radial e axial entre as peças que se movem.
    pub gap: f32,
    /// Largura máxima da dobradiça (limitada a metade da caixa).
    pub width: f32,
}

impl Default for Hinge {
    fn default() -> Self {
        Hinge {
            on: false,
            pin_d: 3.0,
            gap: 0.4,
            width: 40.0,
        }
    }
}

/// Medidas calculadas da dobradiça para uma caixa.
#[derive(Clone, Copy, Debug)]
pub struct HingeGeo {
    /// Apoios da caixa (faixas em X).
    pub lugs: [(f32, f32); 2],
    /// Nó da tampa (faixa em X).
    pub knuckle: (f32, f32),
    /// Pino (faixa em X).
    pub pin: (f32, f32),
    /// Profundidade do furo cego em cada apoio.
    pub bore: f32,
    /// Eixo (z, y) e raio externo do nó.
    pub axis: (f32, f32),
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncParams {
    pub wall: f32,
    pub floor: f32,
    pub lid: f32,
    /// Folga lateral entre os componentes e a parede
    pub gap: f32,
    /// Folga acima do componente mais alto
    pub gap_top: f32,
    /// Altura dos suportes sob a placa
    pub standoff_h: f32,
    pub corner_r: f32,
    pub lip_h: f32,
    pub lip_w: f32,
    /// Folga de encaixe da borda da tampa (por lado)
    pub fit: f32,
    pub corner_posts: bool,
    pub screw_d: f32,
    pub screw_mode: ScrewMode,
    pub post_wall: f32,
    pub pilot_depth: f32,
    pub standoffs: bool,
    pub cutouts: bool,
    pub cutout_margin: f32,
    pub snap: SnapKind,
    pub snap_per_side: u32,
    pub snap_w: f32,
    pub snap_prot: f32,
    /// Arredondamento (ou chanfro) das arestas horizontais externas.
    #[serde(default)]
    pub edge_r: f32,
    /// Usa chanfro em vez de arredondado nos cantos e arestas.
    #[serde(default)]
    pub edge_chamfer: bool,
    /// Parafusos da tampa em posições livres (X, Z), além dos 4 cantos.
    #[serde(default)]
    pub lid_screws: Vec<[f32; 2]>,
    /// Orelhas de fixação da caixa.
    #[serde(default)]
    pub ears: Ears,
    /// Reforços de canto.
    #[serde(default)]
    pub braces: Braces,
    /// Dobradiça de pino.
    #[serde(default)]
    pub hinge: Hinge,
}

impl Default for EncParams {
    fn default() -> Self {
        EncParams {
            wall: 2.0,
            floor: 2.0,
            lid: 2.0,
            gap: 2.0,
            gap_top: 3.0,
            standoff_h: 3.0,
            corner_r: 3.0,
            lip_h: 3.0,
            lip_w: 1.2,
            fit: 0.2,
            corner_posts: true,
            screw_d: 3.0,
            screw_mode: ScrewMode::SelfTap,
            post_wall: 1.6,
            pilot_depth: 8.0,
            standoffs: true,
            cutouts: true,
            cutout_margin: 0.2,
            snap: SnapKind::None,
            snap_per_side: 1,
            snap_w: 8.0,
            snap_prot: 0.5,
            edge_r: 0.0,
            edge_chamfer: false,
            lid_screws: vec![],
            ears: Ears::default(),
            braces: Braces::default(),
            hinge: Hinge::default(),
        }
    }
}

/// Medidas derivadas da caixa (úteis para mostrar na interface e nos testes).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub cav_min: Vec3,
    pub cav_max: Vec3,
    pub out_min: Vec3,
    pub out_max: Vec3,
}

pub fn layout(molds: &[PlacedMold], p: &EncParams) -> Result<Layout, String> {
    if [p.wall, p.floor, p.lid, p.lip_w, p.lip_h, p.screw_d]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
        || [p.gap, p.gap_top, p.standoff_h, p.fit]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
    {
        return Err("Dimensões inválidas para a caixa.".into());
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut any = false;
    for m in molds.iter().filter(|m| m.boxed()) {
        let (a, b) = m.body_box();
        lo = lo.min(a);
        hi = hi.max(b);
        any = true;
    }
    if !any {
        return Err(if molds.iter().any(|m| m.visible) {
            "Marque ao menos um componente como \"Na caixa\" (árvore de recursos) para gerar a caixa."
                .into()
        } else {
            "Adicione componentes (aba Moldes ou Fritzing) antes de gerar a caixa".into()
        });
    }
    // Reservar espaço para os postes fora da projeção dos componentes.
    let post_d = hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall;
    let gap_x = if p.corner_posts {
        p.gap.max(post_d + p.fit)
    } else {
        p.gap
    };
    let cav_min = Vec3::new(lo.x - gap_x, lo.y - p.standoff_h, lo.z - p.gap);
    let cav_max = Vec3::new(hi.x + gap_x, hi.y + p.gap_top, hi.z + p.gap);
    let out_min = Vec3::new(cav_min.x - p.wall, cav_min.y - p.floor, cav_min.z - p.wall);
    let out_max = Vec3::new(cav_max.x + p.wall, cav_max.y, cav_max.z + p.wall);
    if (cav_max.x - cav_min.x).min(cav_max.z - cav_min.z) <= 2.0 * (p.fit + p.lip_w) {
        return Err("A borda da tampa é grande demais para a cavidade.".into());
    }
    Ok(Layout {
        cav_min,
        cav_max,
        out_min,
        out_max,
    })
}

pub struct Gen {
    pub shapes: Vec<(ViewKind, Shape)>,
    pub next_group: u32,
    /// Avisos para o usuário (ex.: suportes dispensados por invadirem componentes).
    pub notes: Vec<String>,
}

impl Gen {
    fn group(&mut self) -> u32 {
        self.next_group += 1;
        self.next_group
    }

    fn push(
        &mut self,
        view: ViewKind,
        geom: Geometry,
        op: Op,
        span: Option<(f32, f32)>,
        group: u32,
    ) {
        let mut s = Shape::new(geom, op);
        s.span = span;
        s.group = group;
        s.auto = true;
        // Folgas de montagem já estão expressas nos parâmetros do gerador.
        s.fit = false;
        self.shapes.push((view, s));
    }

    /// Caixa 3D alinhada aos eixos. Escolhe a vista em que a menor dimensão vira a profundidade.
    fn box3(&mut self, op: Op, lo: Vec3, hi: Vec3, group: u32) {
        let d = hi - lo;
        let axis = if d.x <= d.y && d.x <= d.z {
            0
        } else if d.y <= d.z {
            1
        } else {
            2
        };
        let view = match axis {
            0 => ViewKind::Right,
            1 => ViewKind::Top,
            _ => ViewKind::Front,
        };
        let (a, b) = view_rect(view, lo, hi);
        self.push(
            view,
            Geometry::Rect {
                min: a,
                max: b,
                corner: Corner::default(),
            },
            op,
            Some((lo[axis], hi[axis])),
            group,
        );
    }

    /// Cilindro vertical (eixo Y) desenhado na vista superior.
    /// Cilindro com eixo em X (vista lateral), centrado em (z, y).
    fn cyl_x(&mut self, op: Op, z: f32, y: f32, d: f32, x0: f32, x1: f32, group: u32) {
        self.push(
            ViewKind::Right,
            Geometry::Circle {
                center: Vec2::new(-z, y),
                radius: d / 2.0,
            },
            op,
            Some((x0, x1)),
            group,
        );
    }

    /// Prisma com perfil poligonal em (z, y) extrudado em X.
    fn prism_x(&mut self, op: Op, profile: &[(f32, f32)], x0: f32, x1: f32, group: u32) {
        let mut pts: Vec<Vec2> = profile.iter().map(|(z, y)| Vec2::new(-z, *y)).collect();
        let area: f32 = (0..pts.len())
            .map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()]))
            .sum();
        if area < 0.0 {
            pts.reverse();
        }
        self.push(
            ViewKind::Right,
            Geometry::Poly {
                corners: vec![Corner::default(); pts.len()],
                pts,
            },
            op,
            Some((x0, x1)),
            group,
        );
    }

    fn cyl_y(&mut self, op: Op, x: f32, z: f32, d: f32, y0: f32, y1: f32, group: u32) {
        self.push(
            ViewKind::Top,
            Geometry::Circle {
                center: Vec2::new(x, -z),
                radius: d / 2.0,
            },
            op,
            Some((y0, y1)),
            group,
        );
    }
}

/// Menor espessura de parede que o arredondamento deve preservar no canto.
const MIN_EDGE_WALL: f32 = 1.2;

/// Maior raio de arredondamento do fundo da caixa sem que a curva externa
/// atravesse o canto interno da cavidade: o canto interno fica a (parede, piso)
/// do canto externo e precisa sobrar `MIN_EDGE_WALL` de material na diagonal.
pub fn bottom_edge_limit(wall: f32, floor: f32) -> f32 {
    let (a, b, t) = (wall, floor, MIN_EDGE_WALL.min(wall.min(floor)));
    let s = a + b - t;
    let disc = s * s - (a * a + b * b - t * t);
    let root = if disc >= 0.0 { s + disc.sqrt() } else { s };
    root.max(a.min(b))
}

/// Raios efetivos (fundo da caixa, topo da tampa) para estes parâmetros.
pub fn edge_radii(p: &EncParams, l: &Layout) -> (f32, f32) {
    if p.edge_r < 0.2 {
        return (0.0, 0.0);
    }
    let size = l.out_max - l.out_min;
    // nunca mais que ~45% da menor dimensão externa
    let cap = 0.45 * size.x.min(size.z).min(size.y);
    let bottom = p.edge_r.min(bottom_edge_limit(p.wall, p.floor)).min(cap);
    // o topo da tampa mantém ao menos 0,8 mm de borda na parede da tampa
    let top = p.edge_r.min((p.lid - 0.8).max(0.0)).min(cap);
    (
        if bottom < 0.2 { 0.0 } else { bottom },
        if top < 0.2 { 0.0 } else { top },
    )
}

/// Perfil retangular (no plano da vista) com cantos inferiores de raio `rb` e
/// superiores de raio `rt` (arco ou chanfro), em ordem anti-horária.
fn rounded_profile(min: Vec2, max: Vec2, rb: f32, rt: f32, chamfer: bool) -> Geometry {
    use std::f32::consts::{FRAC_PI_2, PI};
    const SEG: usize = 10;
    let mut pts: Vec<Vec2> = vec![];
    // cada canto: centro, raio, ângulo inicial (varre +90°)
    let corners = [
        (Vec2::new(min.x + rb, min.y + rb), rb, PI),
        (Vec2::new(max.x - rb, min.y + rb), rb, PI + FRAC_PI_2),
        (Vec2::new(max.x - rt, max.y - rt), rt, 0.0),
        (Vec2::new(min.x + rt, max.y - rt), rt, FRAC_PI_2),
    ];
    let sharp = [
        Vec2::new(min.x, min.y),
        Vec2::new(max.x, min.y),
        Vec2::new(max.x, max.y),
        Vec2::new(min.x, max.y),
    ];
    for (i, (c, r, a0)) in corners.into_iter().enumerate() {
        if r < 0.05 {
            pts.push(sharp[i]);
        } else if chamfer {
            // dois pontos nas extremidades do arco
            for a in [a0, a0 + FRAC_PI_2] {
                pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
            }
        } else {
            for k in 0..=SEG {
                let a = a0 + FRAC_PI_2 * k as f32 / SEG as f32;
                pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
            }
        }
    }
    Geometry::Poly {
        corners: vec![Corner::default(); pts.len()],
        pts,
    }
}

/// Perfil externo em vista frontal ou lateral com o arredondamento pedido.
fn push_profile(g: &mut Gen, view: ViewKind, lo: Vec3, hi: Vec3, rb: f32, rt: f32, chamfer: bool) {
    let (a, b) = view_rect(view, lo, hi);
    g.push(
        view,
        rounded_profile(a.min(b), a.max(b), rb, rt, chamfer),
        Op::Add,
        None,
        0,
    );
}

fn rect_top(lo: Vec3, hi: Vec3, r: f32, chamfer: bool) -> Geometry {
    let (a, b) = view_rect(ViewKind::Top, lo, hi);
    Geometry::Rect {
        min: a,
        max: b,
        corner: Corner {
            size: r.max(0.0),
            chamfer,
        },
    }
}

/// Posições dos postes de canto (centro, em X e Z).
fn corner_post_centers(l: &Layout, post_d: f32) -> [(f32, f32); 4] {
    let r = post_d / 2.0;
    [
        (l.cav_min.x + r, l.cav_min.z + r),
        (l.cav_max.x - r, l.cav_min.z + r),
        (l.cav_min.x + r, l.cav_max.z - r),
        (l.cav_max.x - r, l.cav_max.z - r),
    ]
}

/// Vértices (x, z) do reforço de um canto. O vértice do canto fica 0,3 mm
/// dentro da parede *na curva real* da cavidade (que é arredondada quando o raio
/// dos cantos é grande); assim o reforço nunca sai pela parede externa.
pub fn brace_triangle(p: &EncParams, cx: f32, cz: f32, sx: f32, sz: f32, len: f32) -> [Vec2; 3] {
    let ri = (p.corner_r - p.wall).max(0.0);
    // a curva recua ri·(1 − 1/√2) do canto quadrado, ao longo da diagonal
    let k = ri * (1.0 - std::f32::consts::FRAC_1_SQRT_2) - 0.3;
    [
        Vec2::new(cx + sx * k, cz + sz * k),
        Vec2::new(cx + sx * len, cz - sz * 0.4),
        Vec2::new(cx - sx * 0.4, cz + sz * len),
    ]
}

/// Calcula a dobradiça (None se desligada ou se a caixa for estreita demais).
pub fn hinge_geometry(l: &Layout, p: &EncParams) -> Option<HingeGeo> {
    let h = &p.hinge;
    if !h.on {
        return None;
    }
    const LUG_W: f32 = 6.0;
    let width_out = l.out_max.x - l.out_min.x;
    let w = h
        .width
        .min(width_out * 0.5)
        .min(width_out - 2.0 * p.corner_r - 2.0);
    let min_knuckle = 6.0;
    if w < 2.0 * LUG_W + 2.0 * h.gap + min_knuckle {
        return None;
    }
    let xc = (l.out_min.x + l.out_max.x) / 2.0;
    let (x0, x1) = (xc - w / 2.0, xc + w / 2.0);
    let radius = h.pin_d / 2.0 + 1.6;
    let top = l.cav_max.y;
    let axis = (l.out_max.z + radius + h.gap, top + p.lid / 2.0);
    let lugs = [(x0, x0 + LUG_W), (x1 - LUG_W, x1)];
    let bore = LUG_W - 1.2;
    Some(HingeGeo {
        lugs,
        knuckle: (lugs[0].1 + h.gap, lugs[1].0 - h.gap),
        pin: (lugs[0].1 - bore + 0.6, lugs[1].0 + bore - 0.6),
        bore,
        axis,
        radius,
    })
}

/// Reforços de canto: (canto x, canto z, sinal x, sinal z, cateto, altura). O
/// cateto é reduzido para não tocar nos componentes e a altura para não bater
/// na borda da tampa; cantos tomados por componentes ficam sem reforço.
pub fn brace_corners(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
) -> Vec<(f32, f32, f32, f32, f32, f32)> {
    let b = &p.braces;
    if !b.on {
        return vec![];
    }
    let cav_h = l.cav_max.y - l.cav_min.y;
    let height = b.height.min(cav_h - p.lip_h - 0.3);
    if height < 1.0 {
        return vec![];
    }
    let top = l.cav_min.y + height;
    let mut out = vec![];
    for (cx, cz, sx, sz) in [
        (l.cav_min.x, l.cav_min.z, 1.0f32, 1.0f32),
        (l.cav_max.x, l.cav_min.z, -1.0, 1.0),
        (l.cav_min.x, l.cav_max.z, 1.0, -1.0),
        (l.cav_max.x, l.cav_max.z, -1.0, -1.0),
    ] {
        let mut len = b.size;
        for m in molds.iter().filter(|m| m.visible) {
            let (lo, hi) = m.body_box();
            if hi.y < l.cav_min.y || lo.y > top {
                continue; // acima ou abaixo do reforço
            }
            // distância (soma dos recuos) do canto ao retângulo do componente
            let dx = if sx > 0.0 { lo.x - cx } else { cx - hi.x }.max(0.0);
            let dz = if sz > 0.0 { lo.z - cz } else { cz - hi.z }.max(0.0);
            len = len.min(dx + dz - 0.4);
        }
        if len >= 2.0 {
            out.push((cx, cz, sx, sz, len, height));
        }
    }
    out
}

/// Centros (lado -1/+1 em X, z) das orelhas de fixação.
pub fn ear_positions(l: &Layout, p: &EncParams) -> Vec<(f32, f32)> {
    let e = &p.ears;
    let zc = (l.out_min.z + l.out_max.z) / 2.0;
    let depth = l.out_max.z - l.out_min.z;
    let margin = e.width / 2.0 + p.corner_r + 1.0;
    let zs: Vec<f32> = match e.layout {
        EarLayout::None => vec![],
        EarLayout::TwoSides => vec![zc],
        // sem espaço para duas abas por lado, cai para uma no meio
        EarLayout::FourCorners if depth < 2.0 * margin + 2.0 => vec![zc],
        EarLayout::FourCorners => vec![l.out_min.z + margin, l.out_max.z - margin],
    };
    let mut out = vec![];
    for side in [-1.0f32, 1.0] {
        for z in &zs {
            out.push((side, *z));
        }
    }
    out
}

/// Algum componente (exceto `skip`) ocupa o volume `lo`..`hi`? Serve para não
/// pôr suportes e postes dentro de outro componente.
fn blocked_by_other(molds: &[PlacedMold], skip: Option<usize>, lo: Vec3, hi: Vec3) -> bool {
    const E: f32 = 0.05;
    molds.iter().enumerate().any(|(j, m)| {
        if Some(j) == skip || !m.visible {
            return false;
        }
        let (blo, bhi) = m.body_box();
        bhi.x > lo.x + E
            && blo.x < hi.x - E
            && bhi.y > lo.y + E
            && blo.y < hi.y - E
            && bhi.z > lo.z + E
            && blo.z < hi.z - E
    })
}

/// Diâmetro externo do poste de parafuso para estes parâmetros.
pub fn post_diameter(p: &EncParams) -> f32 {
    hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall
}

/// Posições de todos os parafusos da tampa: cantos (se ligados) e livres.
/// Os livres ficam dentro da cavidade, com o poste inteiro dentro das paredes.
pub fn screw_points(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
    post_d: f32,
) -> Vec<(f32, f32)> {
    screw_points_report(molds, l, p, post_d).0
}

/// Como `screw_points`, e informa quantos pontos foram dispensados por
/// caírem dentro de um componente.
pub fn screw_points_report(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
    post_d: f32,
) -> (Vec<(f32, f32)>, usize) {
    let mut out: Vec<(f32, f32)> = vec![];
    if p.corner_posts {
        out.extend(corner_post_centers(l, post_d));
    }
    // Com dobradiça, a borda da tampa gira para a frente e bate em postes
    // muito perto da parede de trás: ficam sem parafuso (medido por rotação).
    let hinge_band = post_d / 2.0 + 1.5 * p.lip_h;
    let behind_hinge = |z: f32| p.hinge.on && l.cav_max.z - z < hinge_band;
    out.retain(|pt| !behind_hinge(pt.1));
    let r = post_d / 2.0;
    for [x, z] in &p.lid_screws {
        let fit = |v: f32, lo: f32, hi: f32| {
            if hi - lo > 2.0 * r {
                v.clamp(lo + r, hi - r)
            } else {
                (lo + hi) / 2.0
            }
        };
        let pt = (
            fit(*x, l.cav_min.x, l.cav_max.x),
            fit(*z, l.cav_min.z, l.cav_max.z),
        );
        if !behind_hinge(pt.1)
            && !out
                .iter()
                .any(|o| (o.0 - pt.0).abs() < 0.5 && (o.1 - pt.1).abs() < 0.5)
        {
            out.push(pt);
        }
    }
    // Pontos que cairiam dentro de um componente são dispensados.
    let before = out.len();
    out.retain(|(x, z)| {
        !blocked_by_other(
            molds,
            None,
            Vec3::new(x - r, l.cav_min.y, z - r),
            Vec3::new(x + r, l.cav_max.y, z + r),
        )
    });
    let skipped = before - out.len();
    (out, skipped)
}

pub fn generate(
    molds: &[PlacedMold],
    p: &EncParams,
    part: Part,
    next_group: u32,
) -> Result<Gen, String> {
    let l = layout(molds, p)?;
    let mut g = Gen {
        shapes: vec![],
        next_group,
        notes: vec![],
    };
    let inner_r = (p.corner_r - p.wall).max(0.0);
    let pilot = hole_diameter(p.screw_mode, p.screw_d);
    let clear = hole_diameter(ScrewMode::Clearance, p.screw_d);
    let post_d = pilot.max(p.screw_d) + 2.0 * p.post_wall;
    let (cav_bot, cav_top) = (l.cav_min.y, l.cav_max.y);

    match part {
        Part::Base => {
            // Casca externa e cavidade (aberta em cima). Fundo arredondado; a
            // borda de cima fica reta para a emenda com a tampa ser limpa.
            let (rb, _) = edge_radii(p, &l);
            push_profile(
                &mut g,
                ViewKind::Front,
                l.out_min,
                l.out_max,
                rb,
                0.0,
                p.edge_chamfer,
            );
            if rb > 0.0 {
                push_profile(
                    &mut g,
                    ViewKind::Right,
                    l.out_min,
                    l.out_max,
                    rb,
                    0.0,
                    p.edge_chamfer,
                );
            }
            g.push(
                ViewKind::Top,
                rect_top(l.out_min, l.out_max, p.corner_r, p.edge_chamfer),
                Op::Add,
                None,
                0,
            );
            g.push(
                ViewKind::Top,
                rect_top(l.cav_min, l.cav_max, inner_r, p.edge_chamfer),
                Op::Cut,
                Some((cav_bot, cav_top + 1.0)),
                0,
            );
            g.shapes.last_mut().unwrap().1.pre = true; // a cavidade é cavada antes de entrarem postes e suportes

            // Postes de parafuso (cantos e posições livres)
            let (pts, skipped_screws) = screw_points_report(molds, &l, p, post_d);
            if skipped_screws > 0 {
                g.notes.push(format!(
                    "{skipped_screws} parafuso(s) da tampa ignorado(s): ficariam dentro de um componente."
                ));
            }
            for (x, z) in pts {
                let gr = g.group();
                g.cyl_y(Op::Join, x, z, post_d, cav_bot - 0.01, cav_top, gr);
                g.cyl_y(
                    Op::Cut,
                    x,
                    z,
                    pilot,
                    (cav_top - p.pilot_depth).max(cav_bot),
                    cav_top + 1.0,
                    gr,
                );
            }

            // Dobradiça: apoios na parede de trás, com furo cego para o pino
            if let Some(hg) = hinge_geometry(&l, p) {
                let (za, ya) = hg.axis;
                let top = l.cav_max.y;
                let gap = p.hinge.gap;
                let far = za + hg.radius;
                for (i, (x0, x1)) in hg.lugs.iter().enumerate() {
                    let gr = g.group();
                    // pé preso à parede, haste até o eixo e mancal cilíndrico
                    // (redondo para a tampa poder girar sem bater nos cantos)
                    g.prism_x(
                        Op::Join,
                        &[
                            (l.out_max.z - 0.5, top - 8.0),
                            (far, top - 8.0),
                            (far, ya),
                            (za - hg.radius, ya),
                            (za - hg.radius, top),
                            (l.out_max.z - 0.5, top),
                        ],
                        *x0,
                        *x1,
                        gr,
                    );
                    g.cyl_x(Op::Join, za, ya, 2.0 * hg.radius, *x0, *x1, gr);
                    // furo cego a partir da face interna do apoio
                    let (b0, b1) = if i == 0 {
                        (x1 - hg.bore, x1 + 0.01)
                    } else {
                        (x0 - 0.01, x0 + hg.bore)
                    };
                    g.cyl_x(Op::Cut, za, ya, p.hinge.pin_d + 2.0 * gap, b0, b1, gr);
                }
            }

            // Reforços triangulares nos cantos internos
            for (cx, cz, sx, sz, len, height) in brace_corners(molds, &l, p) {
                // Triângulo em (x, z) do mundo -> vista Superior (x, -z).
                let tri = brace_triangle(p, cx, cz, sx, sz, len);
                let mut pts: Vec<Vec2> = tri.iter().map(|q| Vec2::new(q.x, -q.y)).collect();
                let area = (pts[1] - pts[0]).perp_dot(pts[2] - pts[0]);
                if area < 0.0 {
                    pts.reverse();
                }
                let gr = g.group();
                g.push(
                    ViewKind::Top,
                    Geometry::Poly {
                        corners: vec![Corner::default(); pts.len()],
                        pts,
                    },
                    Op::Join,
                    Some((cav_bot - 0.01, cav_bot + height)),
                    gr,
                );
            }

            // Orelhas de fixação na base da caixa
            for (side, z) in ear_positions(&l, p) {
                let e = &p.ears;
                let (x0, x1) = if side < 0.0 {
                    (l.out_min.x - e.len, l.out_min.x + 0.6)
                } else {
                    (l.out_max.x - 0.6, l.out_max.x + e.len)
                };
                let y0 = l.out_min.y;
                let gr = g.group();
                g.push(
                    ViewKind::Top,
                    rect_top(
                        Vec3::new(x0, y0, z - e.width / 2.0),
                        Vec3::new(x1, y0, z + e.width / 2.0),
                        2.0_f32.min(e.width / 3.0),
                        p.edge_chamfer,
                    ),
                    Op::Join,
                    Some((y0 - 0.01, y0 + e.thick)),
                    gr,
                );
                // Raiz da aba: preenche o canto arredondado do fundo, só na altura
                // do piso, para a aba não ficar presa por uma lasca fina.
                let (rb, _) = edge_radii(p, &l);
                let root = rb.max(0.6) + 0.6;
                let (rx0, rx1) = if side < 0.0 {
                    (l.out_min.x - 0.01, l.out_min.x + root)
                } else {
                    (l.out_max.x - root, l.out_max.x + 0.01)
                };
                g.push(
                    ViewKind::Top,
                    rect_top(
                        Vec3::new(rx0, y0, z - e.width / 2.0),
                        Vec3::new(rx1, y0, z + e.width / 2.0),
                        0.0,
                        false,
                    ),
                    Op::Join,
                    Some((y0 - 0.01, y0 + e.thick.min(p.floor))),
                    gr,
                );
                let hx = if side < 0.0 {
                    l.out_min.x - e.len / 2.0 - 0.3
                } else {
                    l.out_max.x + e.len / 2.0 + 0.3
                };
                g.cyl_y(Op::Cut, hx, z, e.hole, y0 - 1.0, y0 + e.thick + 1.0, gr);
            }

            // Suportes sob a placa (furos de fixação) ou bordas de apoio
            let mut skipped_supports = 0usize;
            if p.standoffs {
                for (mi, m) in molds.iter().enumerate().filter(|(_, m)| m.boxed()) {
                    let (blo, bhi) = m.body_box();
                    if blo.y - cav_bot < 0.6 {
                        // Encostado no fundo não precisa de suporte, mas cada
                        // furo marcado ganha um furo piloto cego no piso.
                        let depth = (l.cav_min.y - l.out_min.y - 0.6).min(p.pilot_depth);
                        if depth > 0.4 {
                            for h in m.comp.holes.iter().filter(|h| h.mark) {
                                let w = m.to_world(Vec3::new(h.x, 0.0, h.z));
                                let nominal = (h.diameter - 0.2).max(1.5);
                                let gr = g.group();
                                g.cyl_y(
                                    Op::Cut,
                                    w.x,
                                    w.z,
                                    hole_diameter(p.screw_mode, nominal),
                                    cav_bot - depth,
                                    cav_bot + 0.5,
                                    gr,
                                );
                            }
                        }
                        continue;
                    }
                    if m.comp.holes.iter().any(|h| h.mark) {
                        for h in m.comp.holes.iter().filter(|h| h.mark) {
                            let w = m.to_world(Vec3::new(h.x, 0.0, h.z));
                            let nominal = (h.diameter - 0.2).max(1.5);
                            let pil = hole_diameter(p.screw_mode, nominal);
                            let d = (pil + 2.0 * p.post_wall).max(5.0);
                            // não atravessa outro componente que esteja embaixo
                            if blocked_by_other(
                                molds,
                                Some(mi),
                                Vec3::new(w.x - d / 2.0, cav_bot, w.z - d / 2.0),
                                Vec3::new(w.x + d / 2.0, blo.y, w.z + d / 2.0),
                            ) {
                                skipped_supports += 1;
                                continue;
                            }
                            let gr = g.group();
                            g.cyl_y(Op::Join, w.x, w.z, d, cav_bot - 0.01, blo.y, gr);
                            g.cyl_y(
                                Op::Cut,
                                w.x,
                                w.z,
                                pil,
                                blo.y - p.pilot_depth.min(blo.y - cav_bot),
                                blo.y + 0.5,
                                gr,
                            );
                        }
                    } else if !covered_below(molds, mi) {
                        // Duas nervuras de apoio nas bordas mais longas
                        let (w, dpt) = (bhi.x - blo.x, bhi.z - blo.z);
                        let t = 2.0;
                        let ribs = if w >= dpt {
                            [
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, blo.z),
                                    Vec3::new(bhi.x, blo.y, blo.z + t),
                                ),
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, bhi.z - t),
                                    Vec3::new(bhi.x, blo.y, bhi.z),
                                ),
                            ]
                        } else {
                            [
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, blo.z),
                                    Vec3::new(blo.x + t, blo.y, bhi.z),
                                ),
                                (
                                    Vec3::new(bhi.x - t, cav_bot - 0.01, blo.z),
                                    Vec3::new(bhi.x, blo.y, bhi.z),
                                ),
                            ]
                        };
                        let gr = g.group();
                        for (lo, hi) in ribs {
                            // nervura que cairia dentro de outro componente é dispensada
                            if blocked_by_other(molds, Some(mi), lo, hi) {
                                skipped_supports += 1;
                                continue;
                            }
                            g.box3(Op::Join, lo, hi, gr);
                        }
                    }
                }
            }

            if skipped_supports > 0 {
                g.notes.push(format!(
                    "{skipped_supports} suporte(s) dispensado(s): ficariam dentro de outro componente."
                ));
            }

            // Recortes de conectores nas paredes laterais e no fundo
            if p.cutouts {
                for c in cutouts(molds, &l, p) {
                    match c.wall {
                        Wall::Side(axis, neg) => {
                            let span = if neg {
                                (l.out_min[axis] - 1.0, l.cav_min[axis] + 0.5)
                            } else {
                                (l.cav_max[axis] - 0.5, l.out_max[axis] + 1.0)
                            };
                            let gr = g.group();
                            g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                        }
                        Wall::Bottom => {
                            let span = (l.out_min.y - 1.0, l.cav_min.y + 0.5);
                            let gr = g.group();
                            g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                        }
                        Wall::Top => {}
                    }
                }
            }

            // Rebaixos para os ressaltos/ganchos da tampa
            if p.snap != SnapKind::None {
                let depth = p.snap_prot + 0.4;
                for (axis, neg, along, c) in snap_positions(&l, p) {
                    let yc = snap_y(&l, p);
                    let (lo, hi) = snap_box(
                        axis,
                        neg,
                        along,
                        c,
                        yc,
                        p.snap_w + 0.6,
                        1.4 + 0.8,
                        l_wall_face(&l, axis, neg),
                        -depth,
                        0.2,
                    );
                    let gr = g.group();
                    g.box3(Op::Cut, lo, hi, gr);
                }
            }
        }
        Part::Lid => {
            let top = cav_top;
            // Placa da tampa: topo arredondado, base reta (emenda com a caixa)
            let (_, rt) = edge_radii(p, &l);
            let (plo, phi) = (
                Vec3::new(l.out_min.x, top, l.out_min.z),
                Vec3::new(l.out_max.x, top + p.lid, l.out_max.z),
            );
            push_profile(&mut g, ViewKind::Front, plo, phi, 0.0, rt, p.edge_chamfer);
            if rt > 0.0 {
                push_profile(&mut g, ViewKind::Right, plo, phi, 0.0, rt, p.edge_chamfer);
            }
            g.push(
                ViewKind::Top,
                rect_top(l.out_min, l.out_max, p.corner_r, p.edge_chamfer),
                Op::Add,
                None,
                0,
            );

            // Dobradiça: ponte, nó e pino na parede de trás da tampa
            if let Some(hg) = hinge_geometry(&l, p) {
                let (za, ya) = hg.axis;
                let gr = g.group();
                g.box3(
                    Op::Join,
                    Vec3::new(hg.knuckle.0, top, l.out_max.z - 0.5),
                    Vec3::new(hg.knuckle.1, top + p.lid, za),
                    gr,
                );
                g.cyl_x(
                    Op::Join,
                    za,
                    ya,
                    2.0 * hg.radius,
                    hg.knuckle.0,
                    hg.knuckle.1,
                    gr,
                );
                g.cyl_x(Op::Join, za, ya, p.hinge.pin_d, hg.pin.0, hg.pin.1, gr);
            }

            // Borda (lip): anel que entra na cavidade
            let lip_lo = Vec3::new(l.cav_min.x + p.fit, top, l.cav_min.z + p.fit);
            let lip_hi = Vec3::new(l.cav_max.x - p.fit, top, l.cav_max.z - p.fit);
            let lip_r = (inner_r - p.fit).max(0.0);
            g.push(
                ViewKind::Top,
                rect_top(lip_lo, lip_hi, lip_r, p.edge_chamfer),
                Op::Join,
                Some((top - p.lip_h, top + 0.01)),
                0,
            );
            let in_lo = lip_lo + Vec3::new(p.lip_w, 0.0, p.lip_w);
            let in_hi = lip_hi - Vec3::new(p.lip_w, 0.0, p.lip_w);
            g.push(
                ViewKind::Top,
                rect_top(in_lo, in_hi, (lip_r - p.lip_w).max(0.0), p.edge_chamfer),
                Op::Cut,
                Some((top - p.lip_h - 1.0, top)),
                0,
            );

            // Furos dos parafusos e folga da borda nos postes
            for (x, z) in screw_points(molds, &l, p, post_d) {
                let gr = g.group();
                g.cyl_y(Op::Cut, x, z, post_d + 0.8, top - p.lip_h - 1.0, top, gr);
                g.cyl_y(Op::Cut, x, z, clear, top - 0.5, top + p.lid + 1.0, gr);
                let head_d = p.screw_d * 1.9;
                let head_h = p.screw_d * 0.6;
                if p.lid >= head_h + 0.8 {
                    g.cyl_y(
                        Op::Cut,
                        x,
                        z,
                        head_d,
                        top + p.lid - head_h,
                        top + p.lid + 1.0,
                        gr,
                    );
                }
            }

            // Recortes na tampa (conectores voltados para cima, ex.: janela do display)
            if p.cutouts {
                for c in cutouts(molds, &l, p) {
                    if c.wall == Wall::Top {
                        let span = (top - 0.5, top + p.lid + 1.0);
                        let gr = g.group();
                        g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                    }
                }
            }

            // Ressaltos / ganchos
            if p.snap != SnapKind::None {
                for (axis, neg, along, c) in snap_positions(&l, p) {
                    let yc = snap_y(&l, p);
                    let outer = if neg { lip_lo[axis] } else { lip_hi[axis] };
                    let barb_h = 1.4;
                    let gr = g.group();
                    let (lo, hi) = snap_box(
                        axis,
                        neg,
                        along,
                        c,
                        yc,
                        p.snap_w,
                        barb_h,
                        outer,
                        p.snap_prot,
                        0.3,
                    );
                    g.box3(Op::Join, lo, hi, gr);
                    if p.snap == SnapKind::Hook {
                        // fendas dos dois lados do ressalto soltam uma língua flexível
                        let sw = 0.8;
                        for side in [-1.0f32, 1.0] {
                            let off = p.snap_w / 2.0 + 0.5 + sw / 2.0;
                            let (a0, a1) = (c + side * off - sw / 2.0, c + side * off + sw / 2.0);
                            // a borda ocupa [outer, outer+lip_w] no lado negativo e [outer-lip_w, outer] no positivo
                            let (w0, w1) = if neg {
                                (outer - 0.3, outer + p.lip_w + 0.3)
                            } else {
                                (outer - p.lip_w - 0.3, outer + 0.3)
                            };
                            let (mut slo, mut shi) = (Vec3::ZERO, Vec3::ZERO);
                            slo[axis] = w0;
                            shi[axis] = w1;
                            slo[along] = a0;
                            shi[along] = a1;
                            slo.y = top - p.lip_h - 1.0;
                            shi.y = top - 1.2;
                            let gr = g.group();
                            g.box3(Op::Cut, slo, shi, gr);
                        }
                    }
                }
            }
        }
    }
    Ok(g)
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Wall {
    /// (eixo 0=x ou 2=z, lado negativo?)
    Side(usize, bool),
    Bottom,
    Top,
}

struct Cutout {
    wall: Wall,
    view: ViewKind,
    geom: Geometry,
}

/// Vista em que a face da parede aparece de frente.
fn wall_view(wall: Wall) -> ViewKind {
    match wall {
        Wall::Side(0, _) => ViewKind::Right,
        Wall::Side(_, _) => ViewKind::Front,
        Wall::Top | Wall::Bottom => ViewKind::Top,
    }
}

/// Peça embaixo cobrindo a maior parte da pegada (ex.: componente sobre a PCB).
fn covered_below(molds: &[PlacedMold], i: usize) -> bool {
    let (alo, ahi) = molds[i].body_box();
    let area = ((ahi.x - alo.x) * (ahi.z - alo.z)).max(1e-3);
    molds.iter().enumerate().any(|(j, m)| {
        if j == i || !m.visible {
            return false;
        }
        let (blo, bhi) = m.body_box();
        if (bhi.y - alo.y).abs() > 0.6 {
            return false;
        }
        let ox = (ahi.x.min(bhi.x) - alo.x.max(blo.x)).max(0.0);
        let oz = (ahi.z.min(bhi.z) - alo.z.max(blo.z)).max(0.0);
        ox * oz > 0.5 * area
    })
}

fn cutouts(molds: &[PlacedMold], l: &Layout, p: &EncParams) -> Vec<Cutout> {
    let mg = p.cutout_margin;
    let mut out = vec![];
    for m in molds.iter().filter(|m| m.boxed()) {
        for c in m.comp.connectors.iter().filter(|c| c.mark) {
            let (lo, hi) = m.world_box(c.min, c.max);
            let d = m.world_dir(c.face.dir());
            let wall = if d.x.abs() > 0.5 {
                Wall::Side(0, d.x < 0.0)
            } else if d.z.abs() > 0.5 {
                Wall::Side(2, d.z < 0.0)
            } else if d.y > 0.0 {
                Wall::Top
            } else {
                Wall::Bottom
            };
            let view = wall_view(wall);
            let (a, b) = view_rect(view, lo, hi);
            let center = (a + b) / 2.0;
            let size = (b - a).abs() + Vec2::splat(2.0 * mg);
            let kind = ports::resolve_connector(c.kind, &c.name);
            out.push(Cutout {
                wall,
                view,
                geom: ports::profile(kind, center, size.x, size.y),
            });
        }
        // Peças de parede (USB, jack...) sem conectores: abertura na parede mais próxima.
        // Com um perfil conhecido, usa a medida nominal da saída em vez do corpo inteiro.
        if m.comp.port && m.comp.connectors.is_empty() {
            let (lo, hi) = m.body_box();
            let c = (lo + hi) / 2.0;
            let dists = [
                (c.x - l.cav_min.x, Wall::Side(0, true)),
                (l.cav_max.x - c.x, Wall::Side(0, false)),
                (c.z - l.cav_min.z, Wall::Side(2, true)),
                (l.cav_max.z - c.z, Wall::Side(2, false)),
            ];
            let wall = dists.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            let view = wall_view(wall);
            let (a, b) = view_rect(view, lo, hi);
            let center = (a + b) / 2.0;
            let body = (b - a).abs();
            let kind = ports::resolve_component(m.comp.port_kind, &m.comp.name);
            let (w, h) = if kind == PortKind::Generic {
                (body.x, body.y)
            } else {
                kind.nominal_size()
            };
            out.push(Cutout {
                wall,
                view,
                geom: ports::profile(kind, center, w + 2.0 * mg, h + 2.0 * mg),
            });
        }
    }
    out
}

/// (eixo da parede, lado negativo?, eixo ao longo da parede, centro ao longo)
fn snap_positions(l: &Layout, p: &EncParams) -> Vec<(usize, bool, usize, f32)> {
    let (lx, lz) = (l.cav_max.x - l.cav_min.x, l.cav_max.z - l.cav_min.z);
    // paredes paralelas ao lado mais longo
    let (axis, along, len, start) = if lx >= lz {
        (2, 0, lx, l.cav_min.x)
    } else {
        (0, 2, lz, l.cav_min.z)
    };
    let n = p.snap_per_side.max(1);
    let mut out = vec![];
    for neg in [true, false] {
        for i in 0..n {
            let c = start + len * (i as f32 + 1.0) / (n as f32 + 1.0);
            out.push((axis, neg, along, c));
        }
    }
    out
}

fn snap_y(l: &Layout, p: &EncParams) -> f32 {
    match p.snap {
        SnapKind::Hook => l.cav_max.y - p.lip_h + 0.9,
        _ => l.cav_max.y - p.lip_h * 0.5,
    }
}

fn l_wall_face(l: &Layout, axis: usize, neg: bool) -> f32 {
    if neg {
        l.cav_min[axis]
    } else {
        l.cav_max[axis]
    }
}

/// Caixa junto a uma parede: `base` é a face, `dir_mm` o quanto avança para fora
/// (positivo = para fora da cavidade, negativo = para dentro da parede) e `back` o recuo para o lado oposto.
fn snap_box(
    axis: usize,
    neg: bool,
    along: usize,
    c: f32,
    yc: f32,
    w: f32,
    h: f32,
    base: f32,
    dir_mm: f32,
    back: f32,
) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::ZERO, Vec3::ZERO);
    // para fora da cavidade em direção à parede: sinal -1 no lado negativo, +1 no positivo
    let sgn = if neg { -1.0 } else { 1.0 };
    let (a, b) = if dir_mm >= 0.0 {
        // ressalto na borda da tampa: sai da borda para fora
        (base - sgn * back, base + sgn * dir_mm)
    } else {
        // rebaixo na parede: afunda na parede
        (base + sgn * dir_mm.abs(), base - sgn * back)
    };
    lo[axis] = a.min(b);
    hi[axis] = a.max(b);
    lo[along] = c - w / 2.0;
    hi[along] = c + w / 2.0;
    lo.y = yc - h / 2.0;
    hi.y = yc + h / 2.0;
    (lo, hi)
}

// ------------------------------------------------------------------ recursos avulsos

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    /// Poste (une) com furo piloto: vista superior
    ScrewPost,
    /// Furo passante para parafuso: qualquer vista
    ScrewHole,
    /// Furo passante com rebaixo para a cabeça
    ScrewHoleCounterbore,
    Support,
    Hook,
    FitPin,
    FitSocket,
}

impl Feature {
    pub const ALL: [Feature; 7] = [
        Feature::ScrewPost,
        Feature::ScrewHole,
        Feature::ScrewHoleCounterbore,
        Feature::Support,
        Feature::Hook,
        Feature::FitPin,
        Feature::FitSocket,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Feature::ScrewPost => "Poste de parafuso",
            Feature::ScrewHole => "Furo de parafuso",
            Feature::ScrewHoleCounterbore => "Furo com rebaixo (cabeça)",
            Feature::Support => "Suporte / nervura",
            Feature::Hook => "Gancho em L",
            Feature::FitPin => "Pino de encaixe",
            Feature::FitSocket => "Alojamento de encaixe",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FeatureParams {
    pub screw_d: f32,
    pub mode: ScrewMode,
    pub post_wall: f32,
    pub post_h: f32,
    pub pilot_depth: f32,
    /// Y da base do poste
    pub base_y: f32,
    /// Face próxima na profundidade da vista (rebaixo parte dela)
    pub near: f32,
}

/// Cria as formas do recurso no ponto (u, v) da vista.
pub fn place_feature(
    _view: ViewKind,
    at: Vec2,
    f: Feature,
    fp: &FeatureParams,
    group: u32,
) -> Result<Vec<Shape>, String> {
    let mk = |geom, op, span| {
        let mut s = Shape::new(geom, op);
        s.span = span;
        s.group = group;
        s
    };
    let circle = |d: f32| Geometry::Circle {
        center: at,
        radius: d / 2.0,
    };
    match f {
        Feature::Support | Feature::Hook => {
            let w = fp.screw_d + fp.post_wall * 2.0;
            let t = fp.post_wall;
            let rect = |a, b| Geometry::Rect {
                min: at + a,
                max: at + b,
                corner: Corner::default(),
            };
            let span = Some((fp.base_y - 0.05, fp.base_y + fp.post_h));
            let mut parts = vec![mk(
                rect(Vec2::new(-w / 2.0, -t / 2.0), Vec2::new(w / 2.0, t / 2.0)),
                Op::Join,
                span,
            )];
            if f == Feature::Hook {
                parts.push(mk(
                    rect(Vec2::new(-w / 2.0, -t / 2.0), Vec2::new(w / 2.0, w / 2.0)),
                    Op::Join,
                    Some((fp.base_y + fp.post_h - t, fp.base_y + fp.post_h)),
                ));
            }
            Ok(parts)
        }
        Feature::FitPin => Ok(vec![mk(
            circle(fp.screw_d),
            Op::Join,
            Some((fp.base_y - 0.05, fp.base_y + fp.post_h)),
        )]),
        Feature::FitSocket => {
            let mut s = mk(
                circle(fp.screw_d + 0.4),
                Op::Cut,
                Some((fp.near - fp.post_h, fp.near + 0.05)),
            );
            s.fit = false;
            Ok(vec![s])
        }
        Feature::ScrewPost => {
            let pil = hole_diameter(fp.mode, fp.screw_d);
            let d = pil.max(fp.screw_d) + 2.0 * fp.post_wall;
            let top = fp.base_y + fp.post_h;
            Ok(vec![
                mk(circle(d), Op::Join, Some((fp.base_y - 0.05, top))),
                mk(
                    circle(pil),
                    Op::Cut,
                    Some((top - fp.pilot_depth.min(fp.post_h), top + 0.5)),
                ),
            ])
        }
        Feature::ScrewHole => Ok(vec![mk(
            circle(hole_diameter(ScrewMode::Clearance, fp.screw_d)),
            Op::Cut,
            None,
        )]),
        Feature::ScrewHoleCounterbore => {
            let head_h = fp.screw_d * 0.6;
            let sign = 1.0; // face próxima é o máximo da profundidade
            Ok(vec![
                mk(
                    circle(hole_diameter(ScrewMode::Clearance, fp.screw_d)),
                    Op::Cut,
                    None,
                ),
                mk(
                    circle(fp.screw_d * 1.9),
                    Op::Cut,
                    Some((fp.near - sign * head_h, fp.near + 1.0)),
                ),
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mold::{MountHole, custom_component};
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};

    fn molds() -> Vec<PlacedMold> {
        // placa 50×1.6×30 com 4 furos, a 10 mm do canto, e um conector USB voltado para -X
        let mut c = custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
        c.holes = vec![
            MountHole {
                mark: true,
                x: 3.0,
                z: 3.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 47.0,
                z: 3.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 3.0,
                z: 27.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 47.0,
                z: 27.0,
                diameter: 3.2,
            },
        ];
        c.connectors.push(crate::mold::Connector {
            mark: true,
            name: "USB".into(),
            kind: crate::ports::PortKind::Auto,
            face: crate::mold::Face::NegX,
            min: Vec3::new(-1.0, 1.6, 10.0),
            max: Vec3::new(5.0, 4.6, 18.0),
        });
        let mut m = PlacedMold::new(c);
        m.pos = Vec3::new(10.0, 5.0, 10.0);
        vec![m]
    }

    fn apply(g: Gen) -> Sketches {
        let mut sk = Sketches::default();
        for (v, s) in g.shapes {
            sk.view_mut(v).push(s);
        }
        sk
    }

    #[test]
    fn caixa_envolve_os_componentes() {
        let ms = molds();
        let p = EncParams::default();
        let l = layout(&ms, &p).unwrap();
        let sk = apply(generate(&ms, &p, Part::Base, 0).unwrap());
        let s = build(&sk, BuildOpts::default()).expect("sólido");
        let (lo, hi) = s.bounds();
        assert!(
            (lo.x - l.out_min.x).abs() < 0.01 && (hi.x - l.out_max.x).abs() < 0.01,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo.y - l.out_min.y).abs() < 0.01 && (hi.y - l.out_max.y).abs() < 0.01,
            "{lo:?} {hi:?}"
        );
        assert!((lo.z - l.out_min.z).abs() < 0.01 && (hi.z - l.out_max.z).abs() < 0.01);
        // oco: bem menos volume que o bloco cheio
        let cheio = (hi.x - lo.x) * (hi.y - lo.y) * (hi.z - lo.z);
        assert!(s.volume() < 0.45 * cheio, "{} vs {cheio}", s.volume());
        // a placa (molde) cabe dentro da cavidade
        let (blo, bhi) = ms[0].body_box();
        assert!(
            blo.x > l.cav_min.x
                && bhi.x < l.cav_max.x
                && blo.y > l.cav_min.y
                && bhi.y < l.cav_max.y
        );
    }

    #[test]
    fn parede_tem_o_recorte_do_conector() {
        let ms = molds();
        let mut p = EncParams::default();
        let com = build(
            &apply(generate(&ms, &p, Part::Base, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume();
        p.cutouts = false;
        let sem = build(
            &apply(generate(&ms, &p, Part::Base, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume();
        // o recorte remove material da parede de -X (≈ 8,4 × 3,4 × 2 mm)
        assert!(
            sem - com > 30.0 && sem - com < 80.0,
            "diferença {}",
            sem - com
        );
    }

    fn volume_base(ms: &[PlacedMold], p: &EncParams) -> f32 {
        build(
            &apply(generate(ms, p, Part::Base, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume()
    }

    fn volume_lid(ms: &[PlacedMold], p: &EncParams) -> f32 {
        build(
            &apply(generate(ms, p, Part::Lid, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume()
    }

    #[test]
    fn arestas_arredondadas_ou_chanfradas_tiram_volume_e_mantem_as_medidas() {
        let ms = molds();
        let reta = EncParams::default();
        let v0 = volume_base(&ms, &reta);
        let (lo0, hi0) = build(
            &apply(generate(&ms, &reta, Part::Base, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .bounds();
        let mut arred = reta.clone();
        arred.edge_r = 1.5;
        let v1 = volume_base(&ms, &arred);
        let mut cham = arred.clone();
        cham.edge_chamfer = true;
        let v2 = volume_base(&ms, &cham);
        assert!(v1 < v0 - 1.0, "arredondado {v1} < reto {v0}");
        assert!(v2 < v0 - 1.0, "chanfrado {v2} < reto {v0}");
        assert!((v1 - v2).abs() > 0.05, "chanfro difere do arredondado");
        let (lo1, hi1) = build(
            &apply(generate(&ms, &arred, Part::Base, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .bounds();
        assert!((lo0 - lo1).length() < 0.01 && (hi0 - hi1).length() < 0.01);
        assert!(volume_lid(&ms, &arred) < volume_lid(&ms, &reta) - 0.5);
    }

    #[test]
    fn raio_de_aresta_maior_que_a_parede_e_limitado() {
        let ms = molds();
        let mut p = EncParams::default();
        p.edge_r = 50.0;
        let l = layout(&ms, &p).unwrap();
        let (rb, rt) = edge_radii(&p, &l);
        assert!(
            rb <= bottom_edge_limit(p.wall, p.floor) + 1e-4,
            "fundo {rb}"
        );
        assert!(rt <= p.lid - 0.8 + 1e-4, "topo da tampa {rt}");
        assert!(volume_base(&ms, &p) > 1000.0, "ainda gera uma caixa");
        p.edge_r = 0.0;
        assert_eq!(edge_radii(&p, &l), (0.0, 0.0));
    }

    #[test]
    fn conector_desmarcado_nao_gera_recorte() {
        let mut ms = molds();
        let p = EncParams::default();
        let marcado = volume_base(&ms, &p);
        ms[0].comp.set_marks(crate::mold::MarkGroup::Ports, false);
        assert_eq!(ms[0].comp.mark_count(crate::mold::MarkGroup::Ports), (0, 1));
        let desmarcado = volume_base(&ms, &p);
        assert!(
            desmarcado - marcado > 30.0,
            "sem a marca a parede fica inteira: {marcado} vs {desmarcado}"
        );
        ms[0].comp.set_marks(crate::mold::MarkGroup::Ports, true);
        assert!((volume_base(&ms, &p) - marcado).abs() < 1e-3);
    }

    #[test]
    fn parafusos_desmarcados_trocam_suportes_por_nervuras() {
        let mut ms = molds();
        let p = EncParams::default();
        let marcado = volume_base(&ms, &p);
        ms[0].comp.set_marks(crate::mold::MarkGroup::Screws, false);
        let desmarcado = volume_base(&ms, &p);
        assert!(
            (marcado - desmarcado).abs() > 1.0,
            "mudou de suportes para nervuras: {marcado} vs {desmarcado}"
        );
    }

    #[test]
    fn placa_no_fundo_ganha_furos_piloto_no_piso() {
        let mut ms = molds();
        let p = EncParams {
            standoff_h: 0.0, // placa encostada no fundo
            ..EncParams::default()
        };
        let l = layout(&ms, &p).unwrap();
        assert!(ms[0].body_box().0.y - l.cav_min.y < 0.6);
        let marcado = volume_base(&ms, &p);
        ms[0].comp.set_marks(crate::mold::MarkGroup::Screws, false);
        let desmarcado = volume_base(&ms, &p);
        assert!(
            desmarcado - marcado > 1.0,
            "quatro furos piloto removem material: {marcado} vs {desmarcado}"
        );
    }

    #[test]
    fn recorte_automatico_usa_a_medida_real_e_o_perfil_do_conector() {
        let mut ms = molds();
        // micro-USB de 12 mm de largura real (nominal seria 7 mm)
        ms[0].comp.connectors[0].name = "micro-USB".into();
        ms[0].comp.connectors[0].max = Vec3::new(5.0, 4.6, 22.0);
        let p = EncParams::default();
        let g = generate(&ms, &p, Part::Base, 0).unwrap();
        let (view, cut) = g
            .shapes
            .iter()
            .find(|(v, s)| *v == ViewKind::Right && s.op == Op::Cut)
            .expect("recorte na parede -X");
        assert_eq!(*view, ViewKind::Right);
        assert!(
            matches!(cut.geom, Geometry::Poly { .. }),
            "micro-USB deveria usar o perfil trapezoidal"
        );
        let pts = Shape::new(cut.geom.clone(), Op::Cut).outline();
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
        assert!(
            ((hi.x - lo.x) - (12.0 + 2.0 * p.cutout_margin)).abs() < 1e-3,
            "largura real com margem: {}",
            hi.x - lo.x
        );
    }

    #[test]
    fn tela_voltada_para_cima_abre_janela_na_tampa() {
        let mut c = custom_component("OLED", Vec3::new(30.0, 8.0, 20.0));
        c.connectors.push(crate::mold::Connector {
            mark: true,
            name: "Janela do display".into(),
            kind: crate::ports::PortKind::Auto,
            face: crate::mold::Face::PosY,
            min: Vec3::new(5.0, 7.0, 4.0),
            max: Vec3::new(25.0, 9.0, 16.0),
        });
        let mut m = PlacedMold::new(c);
        m.pos = Vec3::new(10.0, 3.0, 10.0);
        let ms = vec![m];
        let p = EncParams::default();
        let l = layout(&ms, &p).unwrap();

        let lid = generate(&ms, &p, Part::Lid, 0).unwrap();
        let janela = lid
            .shapes
            .iter()
            .find(|(v, s)| {
                *v == ViewKind::Top
                    && s.op == Op::Cut
                    && matches!(&s.geom, Geometry::Rect { corner, .. } if corner.size >= 0.8)
                    && s.span.is_some_and(|(a, _)| a > l.cav_max.y - 1.0)
            })
            .expect("janela na face de cima da tampa");
        let (clo, chi) =
            ms[0].world_box(ms[0].comp.connectors[0].min, ms[0].comp.connectors[0].max);
        let (a, b) = view_rect(ViewKind::Top, clo, chi);
        let center = (a + b) / 2.0;
        let janela_center = match &janela.1.geom {
            Geometry::Rect { min, max, .. } => (*min + *max) / 2.0,
            _ => panic!("janela deveria ser retângulo arredondado"),
        };
        assert!(
            (janela_center.x - center.x).abs() < 1e-3 && (janela_center.y - center.y).abs() < 1e-3,
            "janela {janela_center:?} x conector {center:?}"
        );

        // a caixa não recebe esse corte: a janela é só na tampa
        let base = generate(&ms, &p, Part::Base, 0).unwrap();
        assert!(
            !base.shapes.iter().any(|(v, s)| {
                *v == ViewKind::Top
                    && s.op == Op::Cut
                    && matches!(&s.geom, Geometry::Rect { corner, .. } if corner.size >= 0.8)
                    && s.span.is_some_and(|(a, _)| a > l.cav_max.y - 1.0)
            }),
            "a tampa é a única peça que deve abrir a janela"
        );
    }

    #[test]
    fn suportes_e_postes_aparecem_como_uniao() {
        let ms = molds();
        let p = EncParams::default();
        let g = generate(&ms, &p, Part::Base, 0).unwrap();
        let joins = g.shapes.iter().filter(|(_, s)| s.op == Op::Join).count();
        assert_eq!(joins, 4 + 4, "4 postes de canto + 4 suportes da placa");
        assert!(g.shapes.iter().all(|(_, s)| s.auto));
    }

    #[test]
    fn tampa_tem_borda_e_furos() {
        let ms = molds();
        let p = EncParams::default();
        let l = layout(&ms, &p).unwrap();
        let sk = apply(generate(&ms, &p, Part::Lid, 0).unwrap());
        let s = build(&sk, BuildOpts::default()).expect("sólido da tampa");
        let (lo, hi) = s.bounds();
        assert!((hi.y - (l.cav_max.y + p.lid)).abs() < 0.01, "topo {}", hi.y);
        assert!(
            (lo.y - (l.cav_max.y - p.lip_h)).abs() < 0.01,
            "base da borda {}",
            lo.y
        );
        assert!(s.volume() > 0.0);
    }

    #[test]
    fn encaixes_geram_formas_nas_duas_pecas() {
        let ms = molds();
        for kind in [SnapKind::Bump, SnapKind::Hook] {
            let p = EncParams {
                snap: kind,
                snap_per_side: 2,
                ..EncParams::default()
            };
            let base = generate(&ms, &p, Part::Base, 0).unwrap();
            let lid = generate(&ms, &p, Part::Lid, 0).unwrap();
            let sem = EncParams::default();
            let base0 = generate(&ms, &sem, Part::Base, 0).unwrap();
            let lid0 = generate(&ms, &sem, Part::Lid, 0).unwrap();
            assert_eq!(base.shapes.len() - base0.shapes.len(), 4, "rebaixos");
            let extra = lid.shapes.len() - lid0.shapes.len();
            assert_eq!(extra, if kind == SnapKind::Hook { 4 * 3 } else { 4 });
            assert!(build(&apply(lid), BuildOpts::default()).is_some());
            assert!(build(&apply(base), BuildOpts::default()).is_some());
        }
    }

    #[test]
    fn ressalto_adiciona_na_tampa_e_rebaixo_remove_na_caixa() {
        let ms = molds();
        let sem = EncParams::default();
        let com = EncParams {
            snap: SnapKind::Bump,
            ..EncParams::default()
        };
        let vol = |p: &EncParams, part| {
            build(
                &apply(generate(&ms, p, part, 0).unwrap()),
                BuildOpts::default(),
            )
            .unwrap()
            .volume()
        };
        // 2 ressaltos de 8 × 1,4 mm saindo 0,5 mm da borda (0,3 mm embutido na borda)
        let d_lid = vol(&com, Part::Lid) - vol(&sem, Part::Lid);
        assert!(
            (d_lid - 2.0 * 8.0 * 1.4 * 0.5).abs() < 0.8,
            "tampa +{d_lid}"
        );
        // 2 rebaixos de 8,6 × 2,2 mm, 0,9 mm fundo na parede
        let d_base = vol(&sem, Part::Base) - vol(&com, Part::Base);
        assert!(
            (d_base - 2.0 * 8.6 * 2.2 * 0.9).abs() < 2.0,
            "caixa -{d_base}"
        );
    }

    #[test]
    fn gancho_corta_fendas_que_removem_material_da_borda() {
        let ms = molds();
        let bump = EncParams {
            snap: SnapKind::Bump,
            ..EncParams::default()
        };
        let hook = EncParams {
            snap: SnapKind::Hook,
            ..EncParams::default()
        };
        let vol = |p: &EncParams| {
            build(
                &apply(generate(&ms, p, Part::Lid, 0).unwrap()),
                BuildOpts::default(),
            )
            .unwrap()
            .volume()
        };
        // as fendas (2 por gancho, 0,8 mm de largura) tiram material da borda
        assert!(
            vol(&hook) < vol(&bump) - 3.0,
            "gancho {} vs ressalto {}",
            vol(&hook),
            vol(&bump)
        );
    }

    #[test]
    fn sem_componentes_da_erro() {
        assert!(generate(&[], &EncParams::default(), Part::Base, 0).is_err());
    }

    #[test]
    fn diametros_de_furo_por_modo() {
        assert_eq!(hole_diameter(ScrewMode::SelfTap, 3.0), 2.4);
        assert_eq!(hole_diameter(ScrewMode::Clearance, 3.0), 3.4);
        assert_eq!(hole_diameter(ScrewMode::Insert, 3.0), 4.0);
    }

    #[test]
    fn recursos_avulsos() {
        let fp = FeatureParams {
            screw_d: 3.0,
            mode: ScrewMode::SelfTap,
            post_wall: 1.6,
            post_h: 6.0,
            pilot_depth: 5.0,
            base_y: 0.0,
            near: 10.0,
        };
        let post = place_feature(
            ViewKind::Top,
            Vec2::new(5.0, -5.0),
            Feature::ScrewPost,
            &fp,
            7,
        )
        .unwrap();
        assert_eq!(post.len(), 2);
        assert!(post.iter().all(|s| s.group == 7));
        assert!(place_feature(ViewKind::Front, Vec2::ZERO, Feature::ScrewPost, &fp, 1).is_ok());
        let cb = place_feature(
            ViewKind::Front,
            Vec2::ZERO,
            Feature::ScrewHoleCounterbore,
            &fp,
            1,
        )
        .unwrap();
        assert_eq!(cb.len(), 2);
    }
}

#[cfg(test)]
mod tests_postes {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};

    #[test]
    fn postes_de_canto_acrescentam_volume() {
        let mut c = crate::mold::custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
        c.holes = vec![];
        let mut m = PlacedMold::new(c);
        m.pos = Vec3::new(0.0, 5.0, 0.0);
        let ms = vec![m];
        let vol = |p: &EncParams| {
            let g = generate(&ms, p, Part::Base, 0).unwrap();
            let mut sk = Sketches::default();
            for (v, s) in g.shapes {
                sk.view_mut(v).push(s);
            }
            build(&sk, BuildOpts::default()).unwrap().volume()
        };
        let sem = vol(&EncParams {
            corner_posts: false,
            standoffs: false,
            ..EncParams::default()
        });
        let com = vol(&EncParams {
            corner_posts: true,
            standoffs: false,
            ..EncParams::default()
        });
        let p = EncParams::default();
        let l = layout(&ms, &p).unwrap();
        let pilot = hole_diameter(p.screw_mode, p.screw_d);
        let post_d = pilot.max(p.screw_d) + 2.0 * p.post_wall;
        let h = l.cav_max.y - l.cav_min.y;
        // 4 postes cheios menos o furo piloto, descontando o que já é parede/canto arredondado
        let esperado = 4.0
            * (std::f32::consts::PI * (post_d / 2.0).powi(2) * h
                - std::f32::consts::PI * (pilot / 2.0).powi(2) * p.pilot_depth);
        eprintln!("sem {sem} com {com} esperado≈{esperado} (post_d {post_d}, h {h})");
        assert!(
            com - sem > 0.5 * esperado,
            "postes não aparecem: +{}",
            com - sem
        );
    }

    #[test]
    fn suportes_da_placa_acrescentam_volume() {
        use crate::mold::MountHole;
        let mut c = crate::mold::custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
        c.holes = vec![
            MountHole {
                mark: true,
                x: 3.0,
                z: 3.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 47.0,
                z: 3.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 3.0,
                z: 27.0,
                diameter: 3.2,
            },
            MountHole {
                mark: true,
                x: 47.0,
                z: 27.0,
                diameter: 3.2,
            },
        ];
        let mut m = PlacedMold::new(c);
        m.pos = Vec3::new(0.0, 5.0, 0.0);
        let ms = vec![m];
        let vol = |standoffs| {
            let p = EncParams {
                corner_posts: false,
                standoffs,
                ..EncParams::default()
            };
            let g = generate(&ms, &p, Part::Base, 0).unwrap();
            let mut sk = Sketches::default();
            for (v, s) in g.shapes {
                sk.view_mut(v).push(s);
            }
            build(&sk, BuildOpts::default()).unwrap().volume()
        };
        let (sem, com) = (vol(false), vol(true));
        // 4 suportes: Ø = 2,4 piloto + 2×1,6 = 5,6 (mín. 5), altura 3 mm até a placa, furo piloto de 3 mm
        let esperado = 4.0
            * (std::f32::consts::PI * (5.6f32 / 2.0).powi(2) * 3.0
                - std::f32::consts::PI * (2.4f32 / 2.0).powi(2) * 3.0);
        assert!(
            (com - sem - esperado).abs() < 0.25 * esperado,
            "+{} esperado≈{esperado}",
            com - sem
        );
    }

    #[test]
    fn montagem_sem_interferencia_e_malhas_fechadas() {
        use manifold3d::Manifold;
        let c = crate::mold::custom_component("Placa", Vec3::new(50.0, 12.0, 30.0));
        let molds = vec![PlacedMold::new(c)];
        for snap in [SnapKind::None, SnapKind::Bump, SnapKind::Hook] {
            let p = EncParams {
                snap,
                ..Default::default()
            };
            let make = |part| {
                let generated = generate(&molds, &p, part, 0).unwrap();
                let mut sk = Sketches::default();
                for (v, s) in generated.shapes {
                    sk.view_mut(v).push(s);
                }
                let solid = build(&sk, BuildOpts::default()).unwrap();
                let vertices: Vec<f32> = solid.verts.iter().flat_map(|v| v.to_array()).collect();
                let indices: Vec<u32> = solid.tris.iter().flatten().copied().collect();
                // O importador Manifold rejeita malhas abertas e orientações inconsistentes.
                Manifold::from_mesh_f32(&vertices, 3, &indices).unwrap()
            };
            let base = make(Part::Base);
            let lid = make(Part::Lid);
            assert!(
                base.intersection(&lid).volume().abs() < 0.01,
                "Interferência na tampa: {snap:?}"
            );
            let board = Manifold::cube(50.0, 12.0, 30.0, false);
            assert!(
                base.intersection(&board).volume().abs() < 0.01,
                "Postes invadem a placa: {snap:?}"
            );
            assert!(
                lid.intersection(&board).volume().abs() < 0.01,
                "Tampa invade a placa: {snap:?}"
            );
        }
    }
}

#[cfg(test)]
mod tests_parafusos_livres {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};
    use manifold3d::Manifold;

    fn placa() -> Vec<PlacedMold> {
        vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(50.0, 12.0, 30.0),
        ))]
    }

    fn sk(ms: &[PlacedMold], p: &EncParams, part: Part) -> Sketches {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, p, part, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        sk
    }

    fn vol(ms: &[PlacedMold], p: &EncParams, part: Part) -> f32 {
        build(&sk(ms, p, part), BuildOpts::default())
            .unwrap()
            .volume()
    }

    /// Parâmetros com folga lateral grande para sobrar lugar ao lado da placa.
    fn params() -> EncParams {
        EncParams {
            gap: 9.0,
            corner_posts: false,
            ..EncParams::default()
        }
    }

    fn ponto_livre(ms: &[PlacedMold], p: &EncParams) -> [f32; 2] {
        let l = layout(ms, p).unwrap();
        // junto à parede frontal, no meio do comprimento (fora da placa)
        [(l.cav_min.x + l.cav_max.x) / 2.0, l.cav_min.z + 3.0]
    }

    #[test]
    fn parafuso_livre_gera_poste_na_caixa_e_furo_na_tampa() {
        let ms = placa();
        let sem = params();
        let mut com = sem.clone();
        com.lid_screws = vec![ponto_livre(&ms, &sem)];
        assert!(
            vol(&ms, &com, Part::Base) > vol(&ms, &sem, Part::Base) + 20.0,
            "o poste acrescenta material na caixa"
        );
        assert!(
            vol(&ms, &com, Part::Lid) < vol(&ms, &sem, Part::Lid) - 5.0,
            "a tampa ganha o furo passante e o rebaixo"
        );
    }

    #[test]
    fn livres_somam_aos_cantos_sem_duplicar() {
        let ms = placa();
        let mut p = params();
        p.corner_posts = true;
        let l = layout(&ms, &p).unwrap();
        let post_d = hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall;
        assert_eq!(screw_points(&ms, &l, &p, post_d).len(), 4);
        // um ponto livre exatamente sobre um canto não vira poste duplicado
        let canto = corner_post_centers(&l, post_d)[0];
        p.lid_screws = vec![[canto.0, canto.1], [l.cav_min.x + 20.0, l.cav_min.z + 3.0]];
        assert_eq!(screw_points(&ms, &l, &p, post_d).len(), 5);
    }

    #[test]
    fn ponto_fora_da_cavidade_e_trazido_para_dentro() {
        let ms = placa();
        let mut p = params();
        p.lid_screws = vec![[10_000.0, -10_000.0]];
        let l = layout(&ms, &p).unwrap();
        let post_d = hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall;
        let pts = screw_points(&ms, &l, &p, post_d);
        assert_eq!(pts.len(), 1);
        let (x, z) = pts[0];
        assert!(x <= l.cav_max.x - post_d / 2.0 + 1e-4 && z >= l.cav_min.z + post_d / 2.0 - 1e-4);
    }

    #[test]
    fn caixa_e_tampa_com_parafuso_livre_nao_interferem() {
        let ms = placa();
        let mut p = params();
        p.lid_screws = vec![ponto_livre(&ms, &p)];
        let make = |part| {
            let s = build(&sk(&ms, &p, part), BuildOpts::default()).unwrap();
            let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
            let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
            Manifold::from_mesh_f32(&v, 3, &i).unwrap()
        };
        let (base, lid) = (make(Part::Base), make(Part::Lid));
        assert!(base.intersection(&lid).volume().abs() < 0.01);
        let board = Manifold::cube(50.0, 12.0, 30.0, false);
        assert!(
            base.intersection(&board).volume().abs() < 0.01,
            "o poste livre não invade a placa"
        );
    }

    #[test]
    fn projetos_antigos_sem_o_campo_abrem() {
        let mut v = serde_json::to_value(EncParams::default()).unwrap();
        v.as_object_mut().unwrap().remove("lid_screws");
        let p: EncParams = serde_json::from_value(v).unwrap();
        assert!(p.lid_screws.is_empty());
    }
}

#[cfg(test)]
mod tests_orelhas {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, Solid, build};
    use manifold3d::Manifold;

    fn placa() -> Vec<PlacedMold> {
        vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 45.0),
        ))]
    }

    fn base(ms: &[PlacedMold], p: &EncParams) -> Solid {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, p, Part::Base, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    fn com(layout: EarLayout) -> EncParams {
        EncParams {
            ears: Ears {
                layout,
                ..Ears::default()
            },
            ..EncParams::default()
        }
    }

    #[test]
    fn orelhas_aumentam_a_largura_e_o_volume() {
        let ms = placa();
        let sem = base(&ms, &com(EarLayout::None));
        let duas = base(&ms, &com(EarLayout::TwoSides));
        let quatro = base(&ms, &com(EarLayout::FourCorners));
        let e = Ears::default();
        let (lo0, hi0) = sem.bounds();
        let (lo1, hi1) = duas.bounds();
        assert!((lo0.x - lo1.x - e.len).abs() < 0.05 && (hi1.x - hi0.x - e.len).abs() < 0.05);
        // altura e profundidade não mudam
        assert!((hi1.y - hi0.y).abs() < 1e-3 && (hi1.z - hi0.z).abs() < 1e-3);
        let aba = e.len * e.width * e.thick;
        let ganho2 = duas.volume() - sem.volume();
        let ganho4 = quatro.volume() - sem.volume();
        // 2 abas ≈ 2 × (aba − furo); 4 abas ≈ o dobro
        assert!(
            ganho2 > 1.2 * aba && ganho2 < 2.2 * aba,
            "{ganho2} vs {aba}"
        );
        assert!(
            (ganho4 - 2.0 * ganho2).abs() < 0.15 * ganho4,
            "{ganho4} vs {ganho2}"
        );
    }

    #[test]
    fn orelha_tem_furo_passante_do_tamanho_pedido() {
        let ms = placa();
        let mut p = com(EarLayout::TwoSides);
        let a = base(&ms, &p).volume();
        p.ears.hole = 6.0;
        let b = base(&ms, &p).volume();
        // furo maior remove mais material (≈ 2 × π/4 × (6² − 4.2²) × espessura)
        let esperado = 2.0 * std::f32::consts::FRAC_PI_4 * (36.0 - 4.2 * 4.2) * p.ears.thick;
        assert!(
            (a - b - esperado).abs() < 0.2 * esperado,
            "{} vs {esperado}",
            a - b
        );
    }

    #[test]
    fn quatro_abas_viram_duas_quando_a_caixa_e_estreita() {
        let ms = vec![PlacedMold::new(crate::mold::custom_component(
            "Pequena",
            Vec3::new(30.0, 10.0, 12.0),
        ))];
        let p = com(EarLayout::FourCorners);
        let l = layout(&ms, &p).unwrap();
        assert_eq!(ear_positions(&l, &p).len(), 2, "uma aba por lado");
        let grande = placa();
        let l = layout(&grande, &p).unwrap();
        assert_eq!(ear_positions(&l, &p).len(), 4);
    }

    #[test]
    fn caixa_com_orelhas_e_valida_e_nao_interfere_com_a_tampa() {
        let ms = placa();
        let p = com(EarLayout::FourCorners);
        let s = base(&ms, &p);
        let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
        let b = Manifold::from_mesh_f32(&v, 3, &i).expect("malha fechada");
        let mut sk = Sketches::default();
        for (vw, sh) in generate(&ms, &p, Part::Lid, 0).unwrap().shapes {
            sk.view_mut(vw).push(sh);
        }
        let lid = build(&sk, BuildOpts::default()).unwrap();
        let v: Vec<f32> = lid.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = lid.tris.iter().flatten().copied().collect();
        let t = Manifold::from_mesh_f32(&v, 3, &i).unwrap();
        assert!(b.intersection(&t).volume().abs() < 0.01);
    }

    #[test]
    fn projetos_antigos_sem_orelhas_abrem() {
        let mut v = serde_json::to_value(EncParams::default()).unwrap();
        v.as_object_mut().unwrap().remove("ears");
        let p: EncParams = serde_json::from_value(v).unwrap();
        assert_eq!(p.ears.layout, EarLayout::None);
    }
}

#[cfg(test)]
mod tests_reforcos {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, Solid, build};
    use manifold3d::Manifold;

    fn placa(w: f32, d: f32) -> Vec<PlacedMold> {
        vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(w, 12.0, d),
        ))]
    }

    fn solido(ms: &[PlacedMold], p: &EncParams, part: Part) -> Solid {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, p, part, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    fn manifold(s: &Solid) -> Manifold {
        let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
        Manifold::from_mesh_f32(&v, 3, &i).expect("malha fechada")
    }

    fn com_reforco() -> EncParams {
        let mut p = EncParams {
            gap: 10.0,
            corner_posts: false,
            ..EncParams::default()
        };
        p.braces.on = true;
        p
    }

    #[test]
    fn reforcos_somam_quatro_triangulos() {
        let ms = placa(50.0, 30.0);
        let mut sem = com_reforco();
        sem.braces.on = false;
        let com = com_reforco();
        let ganho = solido(&ms, &com, Part::Base).volume() - solido(&ms, &sem, Part::Base).volume();
        let l = layout(&ms, &com).unwrap();
        let cantos = brace_corners(&ms, &l, &com);
        assert_eq!(cantos.len(), 4);
        let esperado: f32 = cantos.iter().map(|c| 0.5 * c.4 * c.4 * c.5).sum();
        assert!(
            (ganho - esperado).abs() < 0.12 * esperado,
            "{ganho} vs {esperado}"
        );
    }

    #[test]
    fn tamanho_e_reduzido_para_nao_tocar_o_componente() {
        // folga pequena: o canto da placa fica a ~2 mm da parede
        let ms = placa(50.0, 30.0);
        let mut p = com_reforco();
        p.gap = 2.0;
        p.braces.size = 20.0;
        let l = layout(&ms, &p).unwrap();
        let cantos = brace_corners(&ms, &l, &p);
        for c in &cantos {
            assert!(c.4 < 20.0, "cateto {} deveria ser reduzido", c.4);
        }
        let base = manifold(&solido(&ms, &p, Part::Base));
        let board = Manifold::cube(50.0, 12.0, 30.0, false);
        assert!(
            base.intersection(&board).volume().abs() < 0.01,
            "reforço invade a placa"
        );
    }

    #[test]
    fn altura_respeita_a_borda_da_tampa() {
        let ms = placa(50.0, 30.0);
        let mut p = com_reforco();
        p.braces.height = 500.0;
        let l = layout(&ms, &p).unwrap();
        for c in brace_corners(&ms, &l, &p) {
            let topo = l.cav_min.y + c.5;
            assert!(
                topo <= l.cav_max.y - p.lip_h,
                "topo {topo} bate no lábio da tampa"
            );
        }
        let base = manifold(&solido(&ms, &p, Part::Base));
        let lid = manifold(&solido(&ms, &p, Part::Lid));
        assert!(base.intersection(&lid).volume().abs() < 0.01);
    }

    #[test]
    fn canto_tomado_pelo_componente_fica_sem_reforco() {
        // componente encostado num canto da cavidade
        let mut ms = placa(50.0, 30.0);
        let mut vizinho = PlacedMold::new(crate::mold::custom_component(
            "Vizinho",
            Vec3::new(10.0, 12.0, 10.0),
        ));
        vizinho.pos = Vec3::new(-6.0, 0.0, 0.0);
        ms.push(vizinho);
        let p = com_reforco();
        let l = layout(&ms, &p).unwrap();
        // um canto encostado deixa de receber reforço ou recebe cateto mínimo
        let cantos = brace_corners(&ms, &l, &p);
        assert!(cantos.len() <= 4);
        for c in &cantos {
            assert!(c.4 >= 2.0);
        }
        let base = manifold(&solido(&ms, &p, Part::Base));
        for m in &ms {
            let (lo, hi) = m.body_box();
            let cube = Manifold::cube(
                (hi.x - lo.x) as f64,
                (hi.y - lo.y) as f64,
                (hi.z - lo.z) as f64,
                false,
            )
            .translate(lo.x as f64, lo.y as f64, lo.z as f64);
            assert!(
                base.intersection(&cube).volume().abs() < 0.01,
                "{}",
                m.comp.name
            );
        }
    }

    #[test]
    fn projetos_antigos_sem_reforcos_abrem() {
        let mut v = serde_json::to_value(EncParams::default()).unwrap();
        v.as_object_mut().unwrap().remove("braces");
        let p: EncParams = serde_json::from_value(v).unwrap();
        assert!(!p.braces.on);
    }
}

#[cfg(test)]
mod tests_dobradica {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, Solid, build};
    use manifold3d::Manifold;

    fn placa() -> Vec<PlacedMold> {
        vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 45.0),
        ))]
    }

    fn com() -> EncParams {
        let mut p = EncParams::default();
        p.hinge.on = true;
        p
    }

    fn solido(ms: &[PlacedMold], p: &EncParams, part: Part) -> Solid {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, p, part, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    fn manifold(s: &Solid) -> Manifold {
        let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
        Manifold::from_mesh_f32(&v, 3, &i).expect("malha fechada")
    }

    #[test]
    fn desligada_ou_em_caixa_estreita_nao_gera() {
        let ms = placa();
        let l = layout(&ms, &EncParams::default()).unwrap();
        assert!(hinge_geometry(&l, &EncParams::default()).is_none());
        assert!(hinge_geometry(&l, &com()).is_some());
        let estreita = vec![PlacedMold::new(crate::mold::custom_component(
            "Fina",
            Vec3::new(14.0, 10.0, 20.0),
        ))];
        let l = layout(&estreita, &com()).unwrap();
        assert!(
            hinge_geometry(&l, &com()).is_none(),
            "sem largura para a dobradiça"
        );
    }

    #[test]
    fn medidas_da_dobradiça_sao_coerentes() {
        let ms = placa();
        let p = com();
        let l = layout(&ms, &p).unwrap();
        let h = hinge_geometry(&l, &p).unwrap();
        // apoios nas pontas, nó e pino entre eles, com folga
        assert!(h.lugs[0].1 + p.hinge.gap <= h.knuckle.0 + 1e-4);
        assert!(h.knuckle.1 + p.hinge.gap <= h.lugs[1].0 + 1e-4);
        assert!(h.pin.0 > h.lugs[0].0 && h.pin.1 < h.lugs[1].1);
        // a haste do pino entra nos furos cegos sem atravessar a face externa
        assert!(h.pin.0 >= h.lugs[0].1 - h.bore + 0.5);
        assert!(h.axis.0 > l.out_max.z && h.radius > p.hinge.pin_d / 2.0);
    }

    #[test]
    fn caixa_e_tampa_ganham_a_parte_de_tras() {
        let ms = placa();
        let sem = EncParams::default();
        let p = com();
        let h = hinge_geometry(&layout(&ms, &p).unwrap(), &p).unwrap();
        for part in [Part::Base, Part::Lid] {
            let (_, a) = solido(&ms, &sem, part).bounds();
            let (_, b) = solido(&ms, &p, part).bounds();
            assert!(
                b.z > a.z + p.hinge.gap,
                "{part:?}: dobradiça atrás da parede"
            );
            if part == Part::Lid {
                assert!(
                    (b.z - (h.axis.0 + h.radius)).abs() < 0.05,
                    "nó termina no raio do eixo"
                );
            }
        }
    }

    #[test]
    fn montada_nao_interfere_e_malhas_sao_fechadas() {
        let ms = placa();
        let p = com();
        let base = manifold(&solido(&ms, &p, Part::Base));
        let lid = manifold(&solido(&ms, &p, Part::Lid));
        assert!(
            base.intersection(&lid).volume().abs() < 0.01,
            "interferência fechada"
        );
    }

    #[test]
    fn a_tampa_gira_ate_90_graus_sem_bater_na_caixa() {
        let ms = placa();
        let p = com();
        let h = hinge_geometry(&layout(&ms, &p).unwrap(), &p).unwrap();
        let (za, ya) = (h.axis.0 as f64, h.axis.1 as f64);
        let base = manifold(&solido(&ms, &p, Part::Base));
        let lid = manifold(&solido(&ms, &p, Part::Lid));
        for ang in [0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
            let aberta = lid
                .translate(0.0, -ya, -za)
                .rotate(ang, 0.0, 0.0)
                .translate(0.0, ya, za);
            let v = base.intersection(&aberta).volume().abs();
            assert!(v < 0.02, "a {ang}° a tampa interfere {v} mm³ com a caixa");
        }
    }

    #[test]
    fn projetos_antigos_sem_dobradica_abrem() {
        let mut v = serde_json::to_value(EncParams::default()).unwrap();
        v.as_object_mut().unwrap().remove("hinge");
        let p: EncParams = serde_json::from_value(v).unwrap();
        assert!(!p.hinge.on);
    }
}

#[cfg(test)]
mod tests_dobradica_postes {
    use super::*;

    #[test]
    fn com_dobradica_os_postes_de_tras_saem_e_os_da_frente_ficam() {
        let ms = vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 45.0),
        ))];
        // folga grande: sobra espaço livre atrás da placa para o parafuso livre
        let mut p = EncParams {
            gap: 20.0,
            ..EncParams::default()
        };
        let l = layout(&ms, &p).unwrap();
        let post_d = post_diameter(&p);
        assert_eq!(screw_points(&ms, &l, &p, post_d).len(), 4);
        p.hinge.on = true;
        let pts = screw_points(&ms, &l, &p, post_d);
        assert_eq!(pts.len(), 2, "só os dois da frente");
        assert!(
            pts.iter()
                .all(|(_, z)| *z < (l.cav_min.z + l.cav_max.z) / 2.0)
        );
        // um parafuso livre perto da parede de trás também é dispensado
        p.lid_screws = vec![[30.0, l.cav_max.z - 3.0], [30.0, l.cav_max.z - 15.0]];
        let pts = screw_points(&ms, &l, &p, post_d);
        assert_eq!(pts.len(), 3, "o livre a 15 mm de trás fica, o a 3 mm sai");
    }
}

#[cfg(test)]
mod tests_suportes_livres_de_componentes {
    use super::*;
    use crate::mold::MountHole;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};
    use manifold3d::Manifold;

    fn com_furos(nome: &str, size: Vec3) -> PlacedMold {
        let mut c = crate::mold::custom_component(nome, size);
        let (x, z) = (size.x, size.z);
        c.holes = [
            (3.0, 3.0),
            (x - 3.0, 3.0),
            (3.0, z - 3.0),
            (x - 3.0, z - 3.0),
        ]
        .into_iter()
        .map(|(hx, hz)| MountHole {
            mark: true,
            x: hx,
            z: hz,
            diameter: 3.2,
        })
        .collect();
        PlacedMold::new(c)
    }

    fn base(ms: &[PlacedMold], p: &EncParams) -> Manifold {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, p, Part::Base, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
        Manifold::from_mesh_f32(&v, 3, &i).expect("malha fechada")
    }

    fn corpo(m: &PlacedMold) -> Manifold {
        let (lo, hi) = m.body_box();
        Manifold::cube(
            (hi.x - lo.x) as f64,
            (hi.y - lo.y) as f64,
            (hi.z - lo.z) as f64,
            false,
        )
        .translate(lo.x as f64, lo.y as f64, lo.z as f64)
    }

    /// Volume de caixa que invade cada componente (deve ser zero).
    fn invasao(ms: &[PlacedMold], p: &EncParams) -> Vec<(String, f64)> {
        let b = base(ms, p);
        ms.iter()
            .map(|m| {
                (
                    m.comp.name.clone(),
                    b.intersection(&corpo(m)).volume().abs(),
                )
            })
            .collect()
    }

    #[test]
    fn suportes_do_componente_alto_nao_atravessam_o_baixo() {
        // A fica no piso; B está mais alto e sobreposto a A em planta, sem
        // estar encostado nele (não é "pilha direta").
        let a = com_furos("Baixo", Vec3::new(50.0, 4.0, 30.0));
        let mut b = com_furos("Alto", Vec3::new(40.0, 2.0, 24.0));
        b.pos = Vec3::new(10.0, 14.0, 4.0);
        let ms = vec![a, b];
        let p = EncParams::default();
        for (nome, v) in invasao(&ms, &p) {
            assert!(v < 0.05, "a caixa invade o componente {nome}: {v} mm³");
        }
    }

    #[test]
    fn varios_componentes_em_alturas_diferentes_nao_sao_invadidos() {
        let mut a = com_furos("A", Vec3::new(60.0, 3.0, 35.0));
        a.pos = Vec3::new(0.0, 0.0, 0.0);
        let mut b = com_furos("B", Vec3::new(30.0, 8.0, 20.0));
        b.pos = Vec3::new(20.0, 6.0, 8.0); // em cima de A, mais alto
        let mut c = com_furos("C", Vec3::new(25.0, 2.0, 18.0));
        c.pos = Vec3::new(5.0, 20.0, 5.0); // flutuando acima dos dois
        let mut d = com_furos("D", Vec3::new(20.0, 5.0, 15.0));
        d.pos = Vec3::new(62.0, 2.0, 10.0); // ao lado
        let ms = vec![a, b, c, d];
        let p = EncParams::default();
        for (nome, v) in invasao(&ms, &p) {
            assert!(v < 0.05, "a caixa invade o componente {nome}: {v} mm³");
        }
    }

    #[test]
    fn parafuso_livre_em_cima_de_um_componente_nao_o_invade() {
        let ms = vec![com_furos("Placa", Vec3::new(50.0, 4.0, 30.0))];
        let mut p = EncParams::default();
        let l = layout(&ms, &p).unwrap();
        // posição escolhida no meio da placa (por engano do usuário)
        p.lid_screws = vec![[
            (l.cav_min.x + l.cav_max.x) / 2.0,
            (l.cav_min.z + l.cav_max.z) / 2.0,
        ]];
        for (nome, v) in invasao(&ms, &p) {
            assert!(v < 0.05, "o poste livre invade {nome}: {v} mm³");
        }
    }
}

#[cfg(test)]
mod tests_bordas_redondas {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, Solid, build};

    fn placa() -> Vec<PlacedMold> {
        vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 40.0),
        ))]
    }

    fn solido(p: &EncParams, part: Part) -> Solid {
        let mut sk = Sketches::default();
        for (v, s) in generate(&placa(), p, part, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    /// Caixa simples, sem recursos internos que criariam paredes finas próprias.
    fn lisa(edge: f32, wall: f32) -> EncParams {
        EncParams {
            wall,
            floor: wall,
            corner_r: 6.0,
            corner_posts: false,
            standoffs: false,
            cutouts: false,
            edge_r: edge,
            ..EncParams::default()
        }
    }

    #[test]
    fn limite_do_fundo_cresce_com_a_espessura() {
        let a = bottom_edge_limit(2.0, 2.0);
        assert!((a - 3.93).abs() < 0.05, "{a}");
        assert!(bottom_edge_limit(3.0, 3.0) > a + 1.5);
        // raio pequeno nunca é limitado
        assert!(bottom_edge_limit(2.0, 2.0) >= 2.0);
    }

    #[test]
    fn raios_efetivos_respeitam_os_limites() {
        let ms = placa();
        let p = lisa(10.0, 2.0);
        let l = layout(&ms, &p).unwrap();
        let (rb, rt) = edge_radii(&p, &l);
        assert!(
            (rb - bottom_edge_limit(2.0, 2.0)).abs() < 1e-3,
            "fundo {rb}"
        );
        assert!((rt - (p.lid - 0.8)).abs() < 1e-3, "topo {rt}");
        assert_eq!(edge_radii(&lisa(0.0, 2.0), &l), (0.0, 0.0));
    }

    #[test]
    fn raio_grande_no_fundo_mantem_a_parede_acima_do_minimo() {
        // a análise de espessura mede a parede em todo o contorno, inclusive no canto
        for (edge, wall) in [(3.9, 2.0), (6.0, 3.0)] {
            let p = lisa(edge, wall);
            let s = solido(&p, Part::Base);
            let r = crate::thickness::analyze(&s, 1.0, 4000);
            let min = r.min.unwrap();
            assert!(
                min >= MIN_EDGE_WALL * 0.85,
                "raio {edge}, parede {wall}: espessura mínima {min}"
            );
        }
    }

    #[test]
    fn mais_arredondado_tira_mais_material_e_mantem_as_medidas() {
        let reta = solido(&lisa(0.0, 2.0), Part::Base);
        let suave = solido(&lisa(2.0, 2.0), Part::Base);
        let redonda = solido(&lisa(3.9, 2.0), Part::Base);
        assert!(redonda.volume() < suave.volume() - 5.0);
        assert!(suave.volume() < reta.volume() - 5.0);
        let (l0, h0) = reta.bounds();
        let (l1, h1) = redonda.bounds();
        assert!((l0 - l1).length() < 0.01 && (h0 - h1).length() < 0.01);
    }

    #[test]
    fn emenda_entre_caixa_e_tampa_fica_reta() {
        let p = lisa(3.0, 2.0);
        let sem = lisa(0.0, 2.0);
        // a borda de cima da caixa e a de baixo da tampa não perdem material
        // nas extremidades: as alturas e larguras externas continuam iguais
        for part in [Part::Base, Part::Lid] {
            let (a0, a1) = solido(&sem, part).bounds();
            let (b0, b1) = solido(&p, part).bounds();
            assert!(
                (a0 - b0).length() < 0.01 && (a1 - b1).length() < 0.01,
                "{part:?}"
            );
        }
        // e a tampa arredondada em cima perde volume
        assert!(solido(&p, Part::Lid).volume() < solido(&sem, Part::Lid).volume() - 0.5);
    }

    #[test]
    fn chanfro_tambem_funciona_no_fundo() {
        let mut p = lisa(3.0, 2.0);
        let arred = solido(&p, Part::Base).volume();
        p.edge_chamfer = true;
        let cham = solido(&p, Part::Base).volume();
        let reta = solido(&lisa(0.0, 2.0), Part::Base).volume();
        assert!(cham < reta - 1.0 && (cham - arred).abs() > 0.1);
    }
}

#[cfg(test)]
mod tests_orelhas_com_fundo_redondo {
    use super::*;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};
    use manifold3d::Manifold;

    /// Com o fundo bem arredondado a aba continua inteira e unida à caixa:
    /// a malha é um único corpo e não há peça solta.
    #[test]
    fn orelha_fica_ligada_a_caixa_com_fundo_arredondado() {
        let ms = vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 45.0),
        ))];
        let p = EncParams {
            edge_r: 3.9,
            corner_r: 8.0,
            ears: Ears {
                layout: EarLayout::FourCorners,
                ..Ears::default()
            },
            ..EncParams::default()
        };
        let mut sk = Sketches::default();
        for (v, s) in generate(&ms, &p, Part::Base, 0).unwrap().shapes {
            sk.view_mut(v).push(s);
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
        let m = Manifold::from_mesh_f32(&v, 3, &i).expect("malha fechada");
        assert_eq!(m.decompose().len(), 1, "peças soltas na caixa");
        // a aba tem espessura cheia onde sai da parede
        let (lo, _) = s.bounds();
        assert!(lo.x < -5.0, "as abas existem: {}", lo.x);
    }
}

#[cfg(test)]
mod tests_reforco_em_canto_redondo {
    use super::*;
    use crate::sketch::{Op, Shape};

    /// Com raio de canto grande, nenhum vértice do reforço sai do contorno
    /// externo arredondado da caixa.
    #[test]
    fn reforco_nao_sai_pela_parede_externa() {
        let ms = vec![PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(60.0, 12.0, 45.0),
        ))];
        for corner_r in [0.0, 3.0, 8.0, 14.0] {
            let mut p = EncParams {
                gap: 10.0,
                corner_posts: false,
                corner_r,
                ..EncParams::default()
            };
            p.braces.on = true;
            let l = layout(&ms, &p).unwrap();
            let fora = Shape::new(rect_top(l.out_min, l.out_max, p.corner_r, false), Op::Add);
            for (cx, cz, sx, sz, len, _) in brace_corners(&ms, &l, &p) {
                for q in brace_triangle(&p, cx, cz, sx, sz, len) {
                    assert!(
                        fora.contains(Vec2::new(q.x, -q.y)),
                        "raio {corner_r}: vértice ({}, {}) fora do contorno externo",
                        q.x,
                        q.y
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests_caixa_em_volta_dos_escolhidos {
    use super::*;
    use crate::mold::MountHole;
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};

    fn placa(nome: &str, pos: Vec3) -> PlacedMold {
        let mut c = crate::mold::custom_component(nome, Vec3::new(40.0, 10.0, 25.0));
        c.holes = vec![MountHole {
            mark: true,
            x: 4.0,
            z: 4.0,
            diameter: 3.2,
        }];
        c.connectors.push(crate::mold::Connector {
            mark: true,
            name: "USB".into(),
            kind: crate::ports::PortKind::Auto,
            face: crate::mold::Face::NegX,
            min: Vec3::new(-1.0, 1.0, 8.0),
            max: Vec3::new(5.0, 4.0, 16.0),
        });
        let mut m = PlacedMold::new(c);
        m.pos = pos;
        m
    }

    fn base(ms: &[PlacedMold]) -> crate::solid::Solid {
        let mut sk = Sketches::default();
        for (v, s) in generate(ms, &EncParams::default(), Part::Base, 0)
            .unwrap()
            .shapes
        {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    #[test]
    fn a_caixa_so_envolve_os_componentes_marcados() {
        let a = placa("A", Vec3::new(0.0, 5.0, 0.0));
        let mut b = placa("B", Vec3::new(200.0, 5.0, 0.0)); // longe
        let ms = vec![a.clone(), b.clone()];
        let l2 = layout(&ms, &EncParams::default()).unwrap();
        assert!(
            l2.out_max.x - l2.out_min.x > 200.0,
            "com os dois a caixa é enorme"
        );
        b.in_box = false;
        let ms = vec![a.clone(), b];
        let l1 = layout(&ms, &EncParams::default()).unwrap();
        let so_a = layout(&[a], &EncParams::default()).unwrap();
        assert!((l1.out_min - so_a.out_min).length() < 1e-4);
        assert!((l1.out_max - so_a.out_max).length() < 1e-4);
    }

    #[test]
    fn componente_de_fora_nao_gera_recortes_nem_suportes() {
        let a = placa("A", Vec3::new(0.0, 5.0, 0.0));
        let mut b = placa("B", Vec3::new(0.0, 5.0, 0.0));
        b.in_box = false; // mesmo lugar: só os recortes/suportes de A contam
        let com_b_fora = base(&[a.clone(), b]);
        let so_a = base(&[a]);
        assert!(
            (com_b_fora.volume() - so_a.volume()).abs() < 0.01,
            "{} vs {}",
            com_b_fora.volume(),
            so_a.volume()
        );
    }

    #[test]
    fn sem_nenhum_componente_marcado_avisa() {
        let mut a = placa("A", Vec3::ZERO);
        a.in_box = false;
        let e = generate(&[a], &EncParams::default(), Part::Base, 0)
            .err()
            .unwrap();
        assert!(e.contains("Na caixa"), "{e}");
        let vazio: Vec<PlacedMold> = vec![];
        let e = generate(&vazio, &EncParams::default(), Part::Base, 0)
            .err()
            .unwrap();
        assert!(e.contains("Adicione componentes"), "{e}");
    }

    #[test]
    fn projetos_antigos_sem_in_box_abrem_com_tudo_na_caixa() {
        let m = placa("A", Vec3::ZERO);
        let mut v = serde_json::to_value(&m).unwrap();
        v.as_object_mut().unwrap().remove("in_box");
        let back: PlacedMold = serde_json::from_value(v).unwrap();
        assert!(back.in_box && back.boxed());
    }
}
