//! Monta o sólido 3D a partir das vistas.
//!
//! 1. Base  = interseção das extrusões das formas "Base" de cada vista.
//! 2. Cavidades prévias são removidas antes das uniões.
//! 3. Une   = formas "Une" (cada uma num trecho de profundidade) somadas ao sólido.
//! 4. Corta = demais formas subtraídas (atravessando tudo, ou só no trecho dado).
//!
//! Eixos que nenhuma vista com "Base" restringe ficam com espessura padrão.

use crate::sketch::{Op, Shape, Sketches, ViewKind};
use glam::Vec3;
use manifold3d::{CrossSection, JoinType, Manifold};
use std::collections::HashMap;

const BIG: f64 = 5000.0;
/// Espessura padrão (mm) para eixos que nenhuma vista restringe.
pub const DEFAULT_SPAN: f64 = 20.0;

#[derive(Clone, Copy)]
pub struct BuildOpts {
    /// Folga por lado aplicada às formas "Corta" com `fit` (mm). 0 = nominal.
    pub clearance: f32,
    /// Fator de escala (compensação de encolhimento). 1 = nominal.
    pub scale: f32,
    /// Vira a peça 180° (em torno de X) e a apoia no plano Y=0: para imprimir tampas
    /// modeladas na posição de montagem com o lado plano para baixo.
    pub flip: bool,
}

impl Default for BuildOpts {
    fn default() -> Self {
        BuildOpts {
            clearance: 0.0,
            scale: 1.0,
            flip: false,
        }
    }
}

pub struct Solid {
    pub verts: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    /// Arestas de vinco (ângulo entre faces > 30°), para realçar no desenho
    pub edges: Vec<[u32; 2]>,
}

fn solid_section(s: &Shape) -> CrossSection {
    let pts: Vec<[f64; 2]> = s
        .outline()
        .iter()
        .map(|p| [p.x as f64, p.y as f64])
        .collect();
    CrossSection::from_polygons(&[pts])
}

/// Parte de dentro do contorno de uma forma oca (o vazio que a parede cerca).
fn hollow_inside(cs: &CrossSection, wall: f32) -> CrossSection {
    cs.offset(-(wall as f64), JoinType::Miter, 2.0, 24)
}

fn shape_section(s: &Shape, grow: f32) -> CrossSection {
    let mut cs = solid_section(s);
    if s.wall > 0.0 {
        // oca: só a parede (o contorno menos o interior encolhido)
        cs = cs.difference(&hollow_inside(&cs, s.wall));
    }
    if grow > 0.0 {
        cs.offset(grow as f64, JoinType::Round, 2.0, 24)
    } else {
        cs
    }
}

/// Contornos internos de uma forma oca (para desenhar a espessura nas vistas).
pub fn wall_inner(s: &Shape) -> Vec<Vec<glam::Vec2>> {
    if s.wall <= 0.0 {
        return vec![];
    }
    hollow_inside(&solid_section(s), s.wall)
        .to_polygons()
        .into_iter()
        .map(|p| {
            p.into_iter()
                .map(|[x, y]| glam::Vec2::new(x as f32, y as f32))
                .collect()
        })
        .collect()
}

fn union_all(list: impl Iterator<Item = CrossSection>) -> Option<CrossSection> {
    list.reduce(|a, b| a.union(&b))
}

/// Extrusão entre `lo` e `hi` no eixo de profundidade da vista, já no espaço do modelo.
fn prism(cs: &CrossSection, view: ViewKind, lo: f64, hi: f64) -> Manifold {
    let m = cs.extrude(hi - lo);
    match view {
        // (u,v,w) -> (x,y,z)
        ViewKind::Front => m.translate(0.0, 0.0, lo),
        // v = -z ; rotação -90° em X leva (u,v,w) -> (u, w, -v)
        ViewKind::Top => m.rotate(-90.0, 0.0, 0.0).translate(0.0, lo, 0.0),
        // u = -z ; rotação 90° em Y leva (u,v,w) -> (w, v, -u)
        ViewKind::Right => m.rotate(0.0, 90.0, 0.0).translate(lo, 0.0, 0.0),
    }
}

fn apply_cuts(mut solid: Manifold, sk: &Sketches, opts: BuildOpts, pre: bool) -> Manifold {
    for k in ViewKind::ALL {
        let grow = |s: &Shape| if s.fit { opts.clearance } else { 0.0 };
        let is_cut = |s: &&Shape| s.op == Op::Cut && s.pre == pre && s.is_valid();
        // Atravessando tudo: junta numa extrusão só
        let through = sk
            .view(k)
            .iter()
            .filter(is_cut)
            .filter(|s| s.span.is_none());
        if let Some(cs) = union_all(through.map(|s| shape_section(s, grow(s)))) {
            solid = solid.difference(&prism(&cs, k, -BIG, BIG));
        }
        for s in sk
            .view(k)
            .iter()
            .filter(is_cut)
            .filter(|s| s.span.is_some())
        {
            let (lo, hi) = span_of(s);
            if hi - lo > 1e-4 {
                solid = solid.difference(&prism(&shape_section(s, grow(s)), k, lo, hi));
            }
        }
    }
    solid
}

fn span_of(s: &Shape) -> (f64, f64) {
    let (a, b) = s.span.unwrap_or((0.0, 10.0));
    (a.min(b) as f64, a.max(b) as f64)
}

/// Contorno deslocado `delta` mm para fora (positivo) ou para dentro (negativo).
/// Devolve o maior contorno resultante, ou `None` se a forma some.
pub fn offset_polygon(pts: &[glam::Vec2], delta: f32) -> Option<Vec<glam::Vec2>> {
    offset_polygon_com(pts, delta, false)
}

/// Como [`offset_polygon`], com cantos arredondados quando `round`.
pub fn offset_polygon_com(pts: &[glam::Vec2], delta: f32, round: bool) -> Option<Vec<glam::Vec2>> {
    if pts.len() < 3 || !delta.is_finite() || delta.abs() > 1e4 {
        return None;
    }
    let poly: Vec<[f64; 2]> = pts.iter().map(|p| [p.x as f64, p.y as f64]).collect();
    let junta = if round {
        JoinType::Round
    } else {
        JoinType::Miter
    };
    let cs = CrossSection::from_polygons(&[poly]).offset(delta as f64, junta, 2.0, 24);
    cs.to_polygons()
        .into_iter()
        .max_by(|a, b| {
            let area = |p: &Vec<[f64; 2]>| {
                (0..p.len())
                    .map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1])
                    .sum::<f64>()
                    .abs()
            };
            area(a).total_cmp(&area(b))
        })
        .filter(|p| p.len() >= 3)
        .map(|p| {
            p.into_iter()
                .map(|[x, y]| glam::Vec2::new(x as f32, y as f32))
                .collect()
        })
}

/// Cópia da forma deslocada `delta` mm (positivo = cresce, negativo = encolhe).
pub fn offset_shape(s: &Shape, delta: f32) -> Option<Shape> {
    use crate::sketch::Geometry;
    let mut o = s.clone();
    match &mut o.geom {
        Geometry::Rect { min, max, .. } => {
            let (lo, hi) = (
                min.min(*max) - glam::Vec2::splat(delta),
                min.max(*max) + glam::Vec2::splat(delta),
            );
            if hi.x - lo.x < 1e-3 || hi.y - lo.y < 1e-3 {
                return None;
            }
            *min = lo;
            *max = hi;
        }
        Geometry::Circle { radius, .. } => {
            *radius = radius.abs() + delta;
            if *radius < 1e-3 {
                return None;
            }
        }
        Geometry::Slot { length, width, .. } => {
            *length = length.abs() + 2.0 * delta;
            *width = width.abs() + 2.0 * delta;
            if *width < 1e-3 || *length < *width {
                return None;
            }
        }
        Geometry::Poly { .. } => {
            let pts = offset_polygon(&s.outline(), delta)?;
            let n = pts.len();
            o.geom = Geometry::Poly {
                pts,
                corners: vec![crate::sketch::Corner::default(); n],
            };
        }
    }
    o.is_valid().then_some(o)
}

/// Eixos (x, y, z) que as formas "Base" já definem. Cada vista com uma Base
/// define dois eixos; um 3D só nasce quando os três estão definidos.
pub fn constrained_axes(sk: &Sketches) -> [bool; 3] {
    let mut c = [false; 3];
    for k in ViewKind::ALL {
        if sk
            .view(k)
            .iter()
            .any(|s| s.op == Op::Add && s.is_valid() && sk.is_visible(s))
        {
            let axes = match k {
                ViewKind::Front => [0, 1],
                ViewKind::Top => [0, 2],
                ViewKind::Right => [2, 1],
            };
            for a in axes {
                c[a] = true;
            }
        }
    }
    c
}

/// Há vistas desenhadas o bastante para gerar o 3D? Desenhar só uma vista não
/// basta (a profundidade seria inventada). Peças geradas automaticamente
/// (caixa dos componentes) sempre contam como definidas.
pub fn is_defined(sk: &Sketches) -> bool {
    sk.views.iter().flatten().any(|s| s.auto) || constrained_axes(sk).iter().all(|c| *c)
}

/// Como [`build`], mas só gera o 3D quando [`is_defined`].
pub fn build_defined(sk: &Sketches, opts: BuildOpts) -> Option<Solid> {
    if is_defined(sk) {
        build(sk, opts)
    } else {
        None
    }
}

pub fn build(sk: &Sketches, opts: BuildOpts) -> Option<Solid> {
    // camadas ocultas ficam fora do sólido
    if sk.has_hidden() {
        return build(&sk.visible_only().without_layers(), opts);
    }
    let mut solid: Option<Manifold> = None;
    let mut constrained = [false; 3]; // x, y, z

    for k in ViewKind::ALL {
        let adds = sk
            .view(k)
            .iter()
            .filter(|s| s.op == Op::Add && s.is_valid());
        let Some(cs) = union_all(adds.map(|s| shape_section(s, 0.0))) else {
            continue;
        };
        let p = prism(&cs, k, -BIG, BIG);
        solid = Some(match solid {
            None => p,
            Some(s) => s.intersection(&p),
        });
        let axes = match k {
            ViewKind::Front => [0, 1],
            ViewKind::Top => [0, 2],
            ViewKind::Right => [2, 1],
        };
        for a in axes {
            constrained[a] = true;
        }
    }

    let mut solid = solid?;

    for (a, c) in constrained.iter().enumerate() {
        if !*c {
            let mut d = [2.0 * BIG; 3];
            let mut o = [-BIG; 3];
            d[a] = DEFAULT_SPAN;
            o[a] = 0.0;
            let slab = Manifold::cube(d[0], d[1], d[2], false).translate(o[0], o[1], o[2]);
            solid = solid.intersection(&slab);
        }
    }

    // Cortes "prévios" (cavidade), depois uniões (postes, suportes), depois os demais cortes
    solid = apply_cuts(solid, sk, opts, true);

    for k in ViewKind::ALL {
        for s in sk
            .view(k)
            .iter()
            .filter(|s| s.op == Op::Join && s.is_valid())
        {
            let (lo, hi) = span_of(s);
            if hi - lo > 1e-4 {
                solid = solid.union(&prism(&shape_section(s, 0.0), k, lo, hi));
            }
        }
    }

    solid = apply_cuts(solid, sk, opts, false);

    if (opts.scale - 1.0).abs() > 1e-6 {
        let f = opts.scale as f64;
        solid = solid.scale(f, f, f);
    }

    if opts.flip {
        solid = solid.rotate(180.0, 0.0, 0.0);
        if let Some(bb) = solid.bounding_box() {
            solid = solid.translate(0.0, -bb.min()[1], 0.0);
        }
    }

    solid_from_manifold(&solid)
}

/// Converte o resultado do Manifold em `Solid` (com as arestas vivas).
pub fn solid_from_manifold(solid: &Manifold) -> Option<Solid> {
    if solid.is_empty() {
        return None;
    }
    let (props, n_props, idx) = solid.to_mesh_f32();
    let verts: Vec<Vec3> = props
        .chunks(n_props)
        .map(|c| Vec3::new(c[0], c[1], c[2]))
        .collect();
    let tris: Vec<[u32; 3]> = idx.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
    let edges = crease_edges(&verts, &tris);
    Some(Solid { verts, tris, edges })
}

fn crease_edges(verts: &[Vec3], tris: &[[u32; 3]]) -> Vec<[u32; 2]> {
    let mut map: HashMap<(u32, u32), Vec<Vec3>> = HashMap::new();
    for t in tris {
        let [a, b, c] = t.map(|i| verts[i as usize]);
        let cross = (b - a).cross(c - a);
        // Triângulos quase sem área (lascas da triangulação) têm normal
        // instável e criariam vincos falsos no meio de faces planas.
        let n = if cross.length() < 1e-3 {
            Vec3::ZERO
        } else {
            cross.normalize()
        };
        for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            map.entry((i.min(j), i.max(j))).or_default().push(n);
        }
    }
    let cos = 30f32.to_radians().cos();
    map.into_iter()
        .filter(|(_, ns)| {
            ns.len() == 2 && ns.iter().all(|n| *n != Vec3::ZERO) && ns[0].dot(ns[1]) < cos
        })
        .map(|((a, b), _)| [a, b])
        .collect()
}

impl Solid {
    /// Cópia do sólido (a malha é pequena; evita `Clone` espalhado).
    pub fn clone_solid(&self) -> Solid {
        Solid {
            verts: self.verts.clone(),
            tris: self.tris.clone(),
            edges: self.edges.clone(),
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for v in &self.verts {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
        (lo, hi)
    }

    pub fn volume(&self) -> f32 {
        self.tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.verts[i as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    /// Modelo (Y para cima) -> Bambu/STL (Z para cima): (x, y, z) -> (x, -z, y).
    pub fn stl_vertices(&self) -> Vec<Vec3> {
        self.verts
            .iter()
            .map(|v| Vec3::new(v.x, -v.z, v.y))
            .collect()
    }

    /// STL binário em mm.
    pub fn to_stl(&self) -> Vec<u8> {
        let vs = self.stl_vertices();
        let mut out = vec![0u8; 80];
        out.extend_from_slice(&(self.tris.len() as u32).to_le_bytes());
        for t in &self.tris {
            let [a, b, c] = t.map(|i| vs[i as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            for v in [n, a, b, c] {
                for f in v.to_array() {
                    out.extend_from_slice(&f.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Corner, Geometry};
    use glam::Vec2;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32, op: Op) -> Shape {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(x0, y0),
                max: Vec2::new(x1, y1),
                corner: Corner::default(),
            },
            op,
        )
    }

    fn assert_bounds(s: &Solid, lo: [f32; 3], hi: [f32; 3]) {
        let (l, h) = s.bounds();
        for i in 0..3 {
            assert!(
                (l[i] - lo[i]).abs() < 1e-3 && (h[i] - hi[i]).abs() < 1e-3,
                "{l:?} {h:?} esperado {lo:?} {hi:?}"
            );
        }
    }

    fn caixa() -> Sketches {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect(0., 0., 40., 20., Op::Add));
        sk.view_mut(ViewKind::Top)
            .push(rect(0., -30., 40., 0., Op::Add));
        sk
    }

    #[test]
    fn tres_vistas_formam_caixa() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect(0., 0., 40., 20., Op::Add));
        sk.view_mut(ViewKind::Top)
            .push(rect(0., -30., 40., 0., Op::Add));
        sk.view_mut(ViewKind::Right)
            .push(rect(-30., 0., 0., 20., Op::Add));
        let s = build(&sk, BuildOpts::default()).unwrap();
        assert_bounds(&s, [0., 0., 0.], [40., 20., 30.]);
    }

    #[test]
    fn so_gera_3d_com_vistas_suficientes() {
        let mut sk = Sketches::default();
        assert!(!is_defined(&sk));
        sk.view_mut(ViewKind::Top)
            .push(rect(0., -30., 40., 0., Op::Add));
        assert!(!is_defined(&sk), "uma vista só não define a profundidade");
        assert_eq!(constrained_axes(&sk), [true, false, true]);
        assert!(build_defined(&sk, BuildOpts::default()).is_none());
        sk.view_mut(ViewKind::Front)
            .push(rect(0., 0., 40., 20., Op::Add));
        assert!(is_defined(&sk));
        assert!(build_defined(&sk, BuildOpts::default()).is_some());
        // peças geradas automaticamente (caixa) valem sozinhas
        let mut auto = Sketches::default();
        let mut r = rect(0., 0., 10., 10., Op::Add);
        r.auto = true;
        auto.view_mut(ViewKind::Top).push(r);
        assert!(is_defined(&auto));
    }

    #[test]
    fn forma_oca_vira_so_parede() {
        let mut sk = caixa(); // 40 x 30 (Superior) por 20 de altura (Frontal)
        let cheio = build(&sk, BuildOpts::default()).unwrap().volume();
        assert!((cheio - 40.0 * 30.0 * 20.0).abs() < 1.0);
        sk.view_mut(ViewKind::Top)[0].wall = 2.0;
        let oco = build(&sk, BuildOpts::default()).unwrap();
        // anel de 2 mm: (40*30 - 36*26) * 20
        assert!(
            (oco.volume() - (1200.0 - 936.0) * 20.0).abs() < 5.0,
            "{}",
            oco.volume()
        );
        assert_bounds(&oco, [0., 0., 0.], [40., 20., 30.]);
        // parede grossa demais para o vão: vira maciço
        sk.view_mut(ViewKind::Top)[0].wall = 50.0;
        let v = build(&sk, BuildOpts::default()).unwrap().volume();
        assert!((v - cheio).abs() < 1.0);
        let interno = wall_inner(&sk.view(ViewKind::Top)[0]);
        assert!(interno.is_empty() || interno[0].is_empty());
    }

    #[test]
    fn camada_oculta_sai_do_solid_e_apagar_devolve_as_formas() {
        let mut sk = caixa();
        let id = sk.add_layer("Tampa");
        assert_eq!(id, 1);
        sk.view_mut(ViewKind::Top)[0].layer = id;
        let todo = build(&sk, BuildOpts::default()).unwrap().volume();
        assert!(todo > 1000.0);
        sk.layers[1].visible = false;
        assert!(sk.has_hidden());
        // sem a base da Superior só sobra a Frontal (espessura padrão)
        let sem = build(&sk, BuildOpts::default()).unwrap();
        assert!((sem.volume() - 40.0 * 20.0 * DEFAULT_SPAN as f32).abs() < 1.0);
        assert!(!is_defined(&sk), "oculta não conta para definir o 3D");
        sk.layers[1].visible = true;
        sk.layers[1].locked = true;
        assert!(sk.is_visible(&sk.view(ViewKind::Top)[0]));
        assert!(!sk.is_pickable(&sk.view(ViewKind::Top)[0]));
        assert!(
            (build(&sk, BuildOpts::default()).unwrap().volume() - todo).abs() < 1e-2,
            "travada continua no 3D"
        );
        assert!(!sk.remove_layer(0), "a Padrão não se apaga");
        assert!(sk.remove_layer(id));
        assert_eq!(sk.view(ViewKind::Top)[0].layer, 0);
    }

    #[test]
    fn so_frontal_usa_espessura_padrao() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect(0., 0., 10., 10., Op::Add));
        let s = build(&sk, BuildOpts::default()).unwrap();
        assert_bounds(&s, [0., 0., 0.], [10., 10., DEFAULT_SPAN as f32]);
    }

    #[test]
    fn furo_atravessa() {
        let mut sk = caixa();
        sk.view_mut(ViewKind::Front)
            .push(rect(15., 5., 25., 15., Op::Cut));
        let s = build(&sk, BuildOpts::default()).unwrap();
        assert!(
            (s.volume() - (40. * 20. * 30. - 10. * 10. * 30.)).abs() < 1.0,
            "volume {}",
            s.volume()
        );
    }

    #[test]
    fn furo_cego_so_remove_o_trecho() {
        let mut sk = caixa();
        let mut c = rect(15., 5., 25., 15., Op::Cut);
        c.span = Some((25.0, 30.0)); // z 25..30 (face frontal)
        sk.view_mut(ViewKind::Front).push(c);
        let s = build(&sk, BuildOpts::default()).unwrap();
        assert!(
            (s.volume() - (40. * 20. * 30. - 10. * 10. * 5.)).abs() < 1.0,
            "volume {}",
            s.volume()
        );
    }

    #[test]
    fn une_adiciona_pino_fora_da_base() {
        let mut sk = caixa();
        let mut j = rect(0., 20., 5., 25., Op::Join); // vista frontal: acima da caixa
        j.span = Some((0.0, 5.0));
        sk.view_mut(ViewKind::Front).push(j);
        let s = build(&sk, BuildOpts::default()).unwrap();
        assert!(
            (s.volume() - (40. * 20. * 30. + 5. * 5. * 5.)).abs() < 1.0,
            "volume {}",
            s.volume()
        );
    }

    #[test]
    fn folga_aumenta_o_furo_e_escala_aumenta_a_peca() {
        let mut sk = caixa();
        sk.view_mut(ViewKind::Front)
            .push(rect(15., 5., 25., 15., Op::Cut));
        let nominal = build(&sk, BuildOpts::default()).unwrap().volume();
        let folga = build(
            &sk,
            BuildOpts {
                clearance: 0.2,
                scale: 1.0,
                flip: false,
            },
        )
        .unwrap()
        .volume();
        assert!(folga < nominal - 1.0);
        let grande = build(
            &sk,
            BuildOpts {
                clearance: 0.0,
                scale: 1.01,
                flip: false,
            },
        )
        .unwrap();
        let (_, h) = grande.bounds();
        assert!((h.x - 40.4).abs() < 1e-2, "{}", h.x);
    }

    #[test]
    fn virar_apoia_a_peca_no_plano_zero_com_o_mesmo_volume() {
        let mut sk = caixa();
        let mut j = rect(0., 20., 5., 25., Op::Join);
        j.span = Some((0.0, 5.0));
        sk.view_mut(ViewKind::Front).push(j); // saliência no topo
        let normal = build(&sk, BuildOpts::default()).unwrap();
        let virada = build(
            &sk,
            BuildOpts {
                flip: true,
                ..BuildOpts::default()
            },
        )
        .unwrap();
        let (lo, hi) = virada.bounds();
        assert!(lo.y.abs() < 1e-3, "base em y={}", lo.y);
        let (nlo, nhi) = normal.bounds();
        assert!(((hi.y - lo.y) - (nhi.y - nlo.y)).abs() < 1e-3);
        assert!((virada.volume() - normal.volume()).abs() < 0.5);
        // a saliência (5×5×5) que estava em cima agora está embaixo-esquerda: o centro de massa desce
        let cy = |s: &Solid| s.verts.iter().map(|v| v.y).sum::<f32>() / s.verts.len() as f32;
        assert!(cy(&virada) != cy(&normal));
    }

    #[test]
    fn arestas_de_vinco_da_caixa() {
        let s = build(&caixa(), BuildOpts::default()).unwrap();
        assert_eq!(s.edges.len(), 12);
    }
}

#[cfg(test)]
mod tests_vinco {
    use super::*;

    #[test]
    fn lasca_de_triangulo_nao_cria_vinco_no_meio_de_face_plana() {
        // Quadrado plano em z=0 dividido em dois triângulos, com um terceiro
        // triângulo quase sem área colado à diagonal.
        let verts = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 10.0, 0.0),
            Vec3::new(0.0, 10.0, 0.0),
            Vec3::new(5.0, 5.0, 0.0), // sobre a diagonal 0-2
        ];
        let tris = vec![[0, 1, 2], [0, 2, 3], [0, 2, 4]];
        assert!(
            crease_edges(&verts, &tris).is_empty(),
            "nenhum vinco numa face plana"
        );
    }

    #[test]
    fn vinco_real_continua_sendo_detectado() {
        // dois triângulos formando uma dobra de 90° ao longo de 0-1
        let verts = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(5.0, 10.0, 0.0),
            Vec3::new(5.0, 0.0, 10.0),
        ];
        let tris = vec![[0, 1, 2], [1, 0, 3]];
        assert_eq!(crease_edges(&verts, &tris), vec![[0, 1]]);
    }
}

#[cfg(test)]
mod tests_slot {
    use super::*;
    use crate::sketch::{Corner, Geometry};
    use glam::Vec2;

    #[test]
    fn slot_atravessado_reduz_o_volume() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(40.0, 20.0),
                corner: Corner::default(),
            },
            Op::Add,
        ));
        sk.view_mut(ViewKind::Top).push(Shape::new(
            Geometry::Rect {
                min: Vec2::new(0.0, -30.0),
                max: Vec2::new(40.0, 0.0),
                corner: Corner::default(),
            },
            Op::Add,
        ));
        let cheio = build(&sk, BuildOpts::default()).unwrap().volume();

        sk.view_mut(ViewKind::Top).push(Shape::new(
            Geometry::Slot {
                center: Vec2::new(20.0, -15.0),
                length: 20.0,
                width: 6.0,
                angle: 0.0,
            },
            Op::Cut,
        ));
        let aberto = build(&sk, BuildOpts::default()).unwrap().volume();
        assert!(
            cheio - aberto > 1000.0,
            "volume cheio {cheio}, com slot {aberto}"
        );
    }
}

#[cfg(test)]
mod tests_join_top {
    use super::*;
    use crate::sketch::{Corner, Geometry};
    use glam::Vec2;

    #[test]
    fn une_na_vista_superior_aparece_nos_limites() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Rect {
                min: Vec2::new(0., 0.),
                max: Vec2::new(60., 30.),
                corner: Corner::default(),
            },
            Op::Add,
        ));
        sk.view_mut(ViewKind::Top).push(Shape::new(
            Geometry::Rect {
                min: Vec2::new(0., -40.),
                max: Vec2::new(60., 0.),
                corner: Corner::default(),
            },
            Op::Add,
        ));
        let mut pino = Shape::new(
            Geometry::Circle {
                center: Vec2::new(-20., -20.),
                radius: 4.0,
            },
            Op::Join,
        );
        pino.span = Some((0.0, 12.0));
        sk.view_mut(ViewKind::Top).push(pino);
        let s = build(&sk, BuildOpts::default()).unwrap();
        let (lo, hi) = s.bounds();
        eprintln!("bounds {lo:?} {hi:?} vol {}", s.volume());
        assert!(lo.x < -23.0, "pino ausente: {lo:?}");
    }
}
