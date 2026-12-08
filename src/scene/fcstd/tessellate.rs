//! Malha a partir do BREP, no mesmo espírito do `BRepMesh` do OpenCASCADE:
//! 1. cada aresta é discretizada uma vez (pela curva 3D) e todas as faces que
//!    a usam recebem exatamente os mesmos pontos, então a malha fecha;
//! 2. em cada face, as arestas viram laços no espaço (u, v) da superfície;
//! 3. o domínio é triangulado com restrições (Delaunay, crate `spade`), com
//!    pontos internos nas superfícies curvas, e os triângulos fora dos laços
//!    (ou dentro de furos) são descartados;
//! 4. os triângulos voltam ao espaço 3D com a orientação da face.

use super::brep::{Axes, Brep, Curve3, EdgeRep, Orient, ShapeRef, Surface, TShape};
use crate::mold::MeshData;
use glam::{DAffine3, DVec2, DVec3, Vec3};
use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct TessParams {
    /// Desvio linear máximo entre a malha e a superfície (mm).
    pub tol: f64,
    /// Giro angular máximo entre elementos vizinhos (radianos).
    pub ang: f64,
}

impl Default for TessParams {
    fn default() -> Self {
        TessParams {
            tol: 0.1,
            ang: 0.35,
        }
    }
}

/// Maior coordenada aceita na tesselação (mm): 1000 km. Acima disso o arquivo
/// só pode estar corrompido ou forjado.
const LIMITE_COORD: f64 = 1e9;

/// Resultado: a malha e o que não deu para fazer.
#[derive(Debug)]
pub struct Tess {
    pub mesh: MeshData,
    /// Quantas faces o sólido tem (para diagnóstico).
    #[allow(dead_code)]
    pub faces: usize,
    /// Faces que não puderam ser trianguladas (motivo de cada uma).
    pub skipped: Vec<String>,
}

type R<T> = Result<T, String>;

// ------------------------------------------------------------- travessia

struct FaceInst {
    index: usize,
    loc: DAffine3,
    ori: Orient,
}

fn walk(b: &Brep, r: ShapeRef, loc: DAffine3, ori: Orient, out: &mut Vec<FaceInst>, depth: usize) {
    if depth > 64 {
        return;
    }
    let loc = loc * b.location(r.loc);
    let ori = ori.compose(r.orient);
    match &b.shapes[r.index] {
        TShape::Face { .. } => out.push(FaceInst {
            index: r.index,
            loc,
            ori,
        }),
        TShape::Shell(c) | TShape::Solid(c) | TShape::CompSolid(c) | TShape::Compound(c) => {
            for x in c {
                walk(b, *x, loc, ori, out, depth + 1);
            }
        }
        // arestas e fios soltos não formam superfície
        TShape::Wire(_) | TShape::Edge { .. } | TShape::Vertex { .. } => {}
    }
}

// ---------------------------------------------------------------- arestas

/// Amostragem adaptativa de `f` em `[a, b]`: divide enquanto o ponto do meio
/// se afasta da corda mais que `tol` ou o giro passa de `ang`.
fn adaptive(
    f: &dyn Fn(f64) -> Option<DVec3>,
    a: f64,
    b: f64,
    tol: f64,
    ang: f64,
    min_depth: u32,
) -> Option<Vec<f64>> {
    fn rec(
        f: &dyn Fn(f64) -> Option<DVec3>,
        (a, pa): (f64, DVec3),
        (b, pb): (f64, DVec3),
        tol: f64,
        ang: f64,
        depth: u32,
        min_depth: u32,
        out: &mut Vec<f64>,
    ) -> Option<()> {
        let m = (a + b) / 2.0;
        let pm = f(m)?;
        let dev = (pm - (pa + pb) / 2.0).length();
        let (d1, d2) = (pm - pa, pb - pm);
        let turn = if d1.length() > 1e-12 && d2.length() > 1e-12 {
            d1.normalize().dot(d2.normalize()).clamp(-1.0, 1.0).acos()
        } else {
            0.0
        };
        if depth < 14 && (depth < min_depth || dev > tol || turn > ang) {
            rec(f, (a, pa), (m, pm), tol, ang, depth + 1, min_depth, out)?;
            rec(f, (m, pm), (b, pb), tol, ang, depth + 1, min_depth, out)?;
        } else {
            out.push(b);
        }
        Some(())
    }
    let mut out = vec![a];
    rec(f, (a, f(a)?), (b, f(b)?), tol, ang, 0, min_depth, &mut out)?;
    Some(out)
}

/// Pontos de uma aresta no quadro dela, amostrados uma vez e reaproveitados
/// por todas as faces que a usam.
struct EdgeSamples {
    /// Parâmetros normalizados em [0, 1].
    s: Vec<f64>,
    /// Um ponto por amostra, no quadro da aresta.
    pts: Vec<DVec3>,
}

fn edge_samples(b: &Brep, edge: usize, p: &TessParams) -> Option<EdgeSamples> {
    let TShape::Edge {
        reps,
        degenerated,
        children,
        ..
    } = &b.shapes[edge]
    else {
        return None;
    };
    // vértices: o de orientação direta fica no início, o invertido no fim
    let vpos = |r: &ShapeRef| -> Option<DVec3> {
        match &b.shapes[r.index] {
            TShape::Vertex { point, .. } => Some(b.location(r.loc).transform_point3(*point)),
            _ => None,
        }
    };
    let start = children
        .iter()
        .find(|c| c.orient == Orient::Forward)
        .and_then(vpos);
    let end = children
        .iter()
        .find(|c| c.orient == Orient::Reversed)
        .and_then(vpos);
    if *degenerated {
        let v = start.or(end)?;
        return Some(EdgeSamples {
            s: vec![0.0, 1.0],
            pts: vec![v, v],
        });
    }
    let c3 = reps.iter().find_map(|r| match r {
        EdgeRep::Curve3D {
            curve,
            loc,
            first,
            last,
        } => Some((*curve, *loc, *first, *last)),
        _ => None,
    });
    let (curve, loc, first, last) = c3?;
    let c = b.curve3(curve)?;
    let l = b.location(loc);
    let f = |t: f64| c.point(t).map(|q| l.transform_point3(q));
    let min_depth = match c {
        Curve3::Line { .. } => 0,
        Curve3::Spline(_) => 3,
        _ => 2,
    };
    let ts = adaptive(&f, first, last, p.tol, p.ang, min_depth)?;
    let mut pts: Vec<DVec3> = ts.iter().map(|t| f(*t)).collect::<Option<_>>()?;
    let n = pts.len();
    // cola as pontas nos vértices: faces vizinhas concordam exatamente
    if let Some(s) = start {
        pts[0] = s;
    }
    if let Some(e) = end {
        pts[n - 1] = e;
    }
    let span = last - first;
    let s = ts
        .iter()
        .map(|t| {
            if span.abs() < 1e-300 {
                0.0
            } else {
                (t - first) / span
            }
        })
        .collect();
    Some(EdgeSamples { s, pts })
}

// ----------------------------------------------------------------- faces

/// Trecho do contorno de uma face: pontos em (u, v) e em 3D (mundo).
struct Piece {
    uv: Vec<DVec2>,
    p3: Vec<DVec3>,
}

fn same_loc(a: &DAffine3, b: &DAffine3) -> bool {
    a.matrix3.abs_diff_eq(b.matrix3, 1e-7) && (a.translation - b.translation).length() < 1e-7
}

/// Eixos do plano, quando a superfície é um plano (ou um plano recortado).
fn plane_axes(s: &Surface) -> Option<&Axes> {
    match s {
        Surface::Plane(ax) => Some(ax),
        Surface::Trimmed { basis, .. } => plane_axes(basis),
        _ => None,
    }
}

/// Curva 2D da aresta nesta superfície: índice, intervalo e se é a curva
/// "de costura" invertida.
fn pcurve_for(
    reps: &[EdgeRep],
    b: &Brep,
    surface: usize,
    needed: &DAffine3,
    reversed: bool,
) -> Option<(usize, f64, f64)> {
    let pick = |exact: bool| {
        reps.iter().find_map(|r| match r {
            EdgeRep::OnSurface {
                pcurve,
                surface: s,
                loc,
                first,
                last,
            } if *s == surface && (!exact || same_loc(&b.location(*loc), needed)) => {
                Some((*pcurve, *first, *last))
            }
            EdgeRep::OnClosedSurface {
                pcurve1,
                pcurve2,
                surface: s,
                loc,
                first,
                last,
            } if *s == surface && (!exact || same_loc(&b.location(*loc), needed)) => {
                Some((if reversed { *pcurve2 } else { *pcurve1 }, *first, *last))
            }
            _ => None,
        })
    };
    pick(true).or_else(|| pick(false))
}

struct Loop {
    uv: Vec<DVec2>,
    p3: Vec<DVec3>,
}

/// Une os trechos em laços fechados: um trecho continua no outro quando
/// compartilham o ponto 3D, e, entre vários candidatos, vence o mais próximo
/// em (u, v) (é isso que separa as duas bordas de uma costura).
fn chain(pieces: Vec<Piece>) -> R<Vec<Loop>> {
    const EPS3: f64 = 1e-4;
    let extent = pieces.iter().flat_map(|p| p.uv.iter()).fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), q| (lo.min(*q), hi.max(*q)),
    );
    let ext = (extent.1 - extent.0).max_element().max(1e-9);
    let uv_limit = 0.25 * ext;
    let mut used = vec![false; pieces.len()];
    let mut loops = vec![];
    while let Some(first) = used.iter().position(|u| !u) {
        used[first] = true;
        let mut uv = pieces[first].uv.clone();
        let mut p3 = pieces[first].p3.clone();
        loop {
            let (s3, e3) = (p3[0], *p3.last().unwrap());
            let (suv, euv) = (uv[0], *uv.last().unwrap());
            let same3 = (s3 - e3).length() < EPS3 && uv.len() > 1;
            let gap = (suv - euv).length();
            // fechou de verdade: mesmo ponto 3D e mesmo (u, v). Numa costura o
            // ponto 3D coincide mas (u, v) está a um período de distância.
            if same3 && gap < 1e-3 * ext {
                break;
            }
            // melhor continuação entre os trechos livres, por qualquer ponta
            let mut best: Option<(usize, bool, f64)> = None;
            for (j, pc) in pieces.iter().enumerate().filter(|(j, _)| !used[*j]) {
                for (at_end, idx) in [(false, 0), (true, pc.p3.len() - 1)] {
                    if (pc.p3[idx] - e3).length() < EPS3 {
                        let d = (pc.uv[idx] - euv).length();
                        if best.is_none_or(|b| d < b.2) {
                            best = Some((j, at_end, d));
                        }
                    }
                }
            }
            let Some((j, from_end, _)) = best.filter(|b| b.2 <= uv_limit) else {
                // sem continuação: aceita fechar com folga (arestas com tolerância alta)
                if same3 && gap < uv_limit {
                    break;
                }
                return Err("contorno da face não fecha (aresta solta)".into());
            };
            used[j] = true;
            let (mut nu, mut n3) = (pieces[j].uv.clone(), pieces[j].p3.clone());
            if from_end {
                nu.reverse();
                n3.reverse();
            }
            uv.extend(nu.into_iter().skip(1));
            p3.extend(n3.into_iter().skip(1));
        }
        // fecha sem repetir o ponto inicial
        uv.pop();
        p3.pop();
        if uv.len() >= 3 {
            loops.push(Loop { uv, p3 });
        }
    }
    Ok(loops)
}

/// Vértice do CDT: posição (u, v escalados) e índice na tabela de pontos 3D.
struct V {
    p: Point2<f64>,
    id: u32,
}

impl HasPosition for V {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.p
    }
}

const NEW: u32 = u32::MAX;

fn point_in_polygon(poly: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_to_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = if ab.length_squared() < 1e-300 {
        0.0
    } else {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    };
    (p - (a + ab * t)).length()
}

/// Escala de (u, v) para mm no centro do domínio.
fn uv_scale(s: &Surface, lo: DVec2, hi: DVec2) -> (f64, f64) {
    let mut su = vec![];
    let mut sv = vec![];
    for (fu, fv) in [
        (0.5, 0.5),
        (0.25, 0.25),
        (0.75, 0.25),
        (0.25, 0.75),
        (0.75, 0.75),
    ] {
        let (u, v) = (lo.x + (hi.x - lo.x) * fu, lo.y + (hi.y - lo.y) * fv);
        let (hu, hv) = (
            ((hi.x - lo.x) * 1e-3).max(1e-9),
            ((hi.y - lo.y) * 1e-3).max(1e-9),
        );
        if let (Some(a), Some(b), Some(c), Some(d)) = (
            s.point(u - hu, v),
            s.point(u + hu, v),
            s.point(u, v - hv),
            s.point(u, v + hv),
        ) {
            let (x, y) = ((b - a).length() / (2.0 * hu), (d - c).length() / (2.0 * hv));
            if x > 1e-9 {
                su.push(x);
            }
            if y > 1e-9 {
                sv.push(y);
            }
        }
    }
    let mean = |v: &[f64]| {
        if v.is_empty() {
            1.0
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    (mean(&su), mean(&sv))
}

/// Quantas divisões u e v a superfície pede (giro angular e desvio linear).
fn grid_counts(s: &Surface, lo: DVec2, hi: DVec2, p: &TessParams) -> (usize, usize) {
    if matches!(s, Surface::Plane(_)) {
        return (1, 1);
    }
    const K: usize = 9;
    let at = |i: usize, j: usize| {
        let (u, v) = (
            lo.x + (hi.x - lo.x) * i as f64 / (K - 1) as f64,
            lo.y + (hi.y - lo.y) * j as f64 / (K - 1) as f64,
        );
        (s.normal(u, v), s.point(u, v))
    };
    let grid: Vec<Vec<(Option<DVec3>, Option<DVec3>)>> =
        (0..K).map(|i| (0..K).map(|j| at(i, j)).collect()).collect();
    let ang = |a: Option<DVec3>, b: Option<DVec3>| match (a, b) {
        (Some(a), Some(b)) => a.dot(b).clamp(-1.0, 1.0).acos(),
        _ => 0.0,
    };
    let (mut turn_u, mut turn_v, mut len_u, mut len_v) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for j in 0..K {
        let t: f64 = (0..K - 1)
            .map(|i| ang(grid[i][j].0, grid[i + 1][j].0))
            .sum();
        turn_u = turn_u.max(t);
        let l: f64 = (0..K - 1)
            .filter_map(|i| Some((grid[i + 1][j].1? - grid[i][j].1?).length()))
            .sum();
        len_u = len_u.max(l);
    }
    for i in 0..K {
        let t: f64 = (0..K - 1)
            .map(|j| ang(grid[i][j].0, grid[i][j + 1].0))
            .sum();
        turn_v = turn_v.max(t);
        let l: f64 = (0..K - 1)
            .filter_map(|j| Some((grid[i][j + 1].1? - grid[i][j].1?).length()))
            .sum();
        len_v = len_v.max(l);
    }
    let count = |turn: f64, len: f64| {
        let by_angle = (turn / p.ang).ceil();
        let by_dev = (len * turn / (8.0 * p.tol)).sqrt().ceil();
        by_angle.max(by_dev).clamp(1.0, 96.0) as usize
    };
    let (mut nu, mut nv) = (count(turn_u, len_u), count(turn_v, len_v));
    // células mais ou menos quadradas, para não sobrar triângulo comprido
    // atravessando a curvatura
    if nu > 1 && nv == 1 && len_u > 0.0 {
        nv = ((len_v / (len_u / nu as f64)).ceil() as usize).clamp(1, 64);
    } else if nv > 1 && nu == 1 && len_v > 0.0 {
        nu = ((len_u / (len_v / nv as f64)).ceil() as usize).clamp(1, 64);
    }
    (nu, nv)
}

/// Triangula uma face. Devolve triângulos no mundo, já com o giro certo.
fn triangulate(
    surf: &Surface,
    ts: &DAffine3,
    loops: &[Loop],
    p: &TessParams,
    flip: bool,
) -> R<Vec<[DVec3; 3]>> {
    let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for l in loops {
        for q in &l.uv {
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
    }
    let (su, sv) = uv_scale(surf, lo, hi);
    let sc = |q: DVec2| DVec2::new(q.x * su, q.y * sv);

    let mut verts: Vec<DVec3> = vec![];
    let mut cdt: ConstrainedDelaunayTriangulation<V> = ConstrainedDelaunayTriangulation::new();
    let mut polys: Vec<Vec<DVec2>> = vec![];
    for l in loops {
        let mut handles = vec![];
        let mut poly = vec![];
        if crate::jobs::cancelada() {
            return Err(crate::jobs::CANCELADO.into());
        }
        for (q, p3) in l.uv.iter().zip(&l.p3) {
            let s = sc(*q);
            // Coordenadas absurdas (1e300 etc.) deixam o Delaunay girando e
            // alocando sem fim; nenhuma peça real passa de alguns metros.
            if !(s.x.abs() < LIMITE_COORD
                && s.y.abs() < LIMITE_COORD
                && p3.abs().max_element() < LIMITE_COORD)
            {
                return Err(
                    "coordenada fora do limite razoável (BREP corrompido ou forjado)".into(),
                );
            }
            poly.push(s);
            verts.push(*p3);
            let h = cdt
                .insert(V {
                    p: Point2::new(s.x, s.y),
                    id: verts.len() as u32 - 1,
                })
                .map_err(|e| format!("ponto inválido na triangulação: {e:?}"))?;
            handles.push(h);
        }
        for i in 0..handles.len() {
            let (a, b) = (handles[i], handles[(i + 1) % handles.len()]);
            if a != b {
                // A versão que divide arestas pode não terminar (e alocar sem
                // fim) com contornos forjados que se cruzam; faces válidas não
                // se cruzam, então o cruzamento vira erro.
                if !cdt.can_add_constraint(a, b) {
                    return Err("contorno da face se cruza (BREP inválido ou forjado)".into());
                }
                cdt.add_constraint(a, b);
            }
        }
        polys.push(poly);
    }

    // pontos internos nas superfícies curvas
    let (nu, nv) = grid_counts(surf, lo, hi, p);
    if nu > 1 || nv > 1 {
        let cell = ((hi.x - lo.x) * su / nu as f64).min((hi.y - lo.y) * sv / nv as f64);
        let keep_away = 0.3 * cell;
        for i in 1..nu {
            for j in 1..nv {
                let q = DVec2::new(
                    lo.x + (hi.x - lo.x) * i as f64 / nu as f64,
                    lo.y + (hi.y - lo.y) * j as f64 / nv as f64,
                );
                let s = sc(q);
                let inside = polys.iter().filter(|pl| point_in_polygon(pl, s)).count() % 2 == 1;
                if !inside {
                    continue;
                }
                let near = polys.iter().any(|pl| {
                    (0..pl.len())
                        .any(|k| dist_to_segment(s, pl[k], pl[(k + 1) % pl.len()]) < keep_away)
                });
                if !near {
                    let _ = cdt.insert(V {
                        p: Point2::new(s.x, s.y),
                        id: NEW,
                    });
                }
            }
        }
    }

    // triângulos dentro do domínio, de volta ao 3D
    let mut cache: HashMap<usize, DVec3> = HashMap::new();
    let mut out = vec![];
    let mut world = |cdt: &ConstrainedDelaunayTriangulation<V>,
                     h: spade::handles::FixedVertexHandle|
     -> Option<DVec3> {
        if let Some(p) = cache.get(&h.index()) {
            return Some(*p);
        }
        let v = cdt.vertex(h);
        let w = if v.data().id != NEW {
            verts[v.data().id as usize]
        } else {
            let pos = v.position();
            ts.transform_point3(surf.point(pos.x / su, pos.y / sv)?)
        };
        cache.insert(h.index(), w);
        Some(w)
    };
    for f in cdt.inner_faces() {
        let vs = f.vertices();
        let c = vs.iter().fold(DVec2::ZERO, |a, v| {
            let p = v.position();
            a + DVec2::new(p.x, p.y)
        }) / 3.0;
        if polys.iter().filter(|pl| point_in_polygon(pl, c)).count() % 2 == 0 {
            continue;
        }
        // Pontos colineares na borda (comum em superfícies de extrusão, onde
        // um arco vira uma reta em UV) podem gerar triângulos de área zero.
        // Eles não cobrem a superfície e deixam uma corda solta na malha.
        let q = vs.map(|v| {
            let p = v.position();
            DVec2::new(p.x, p.y)
        });
        let area2 = (q[1] - q[0]).perp_dot(q[2] - q[0]);
        if area2.abs() < 1e-9 {
            continue;
        }
        let ids = vs.map(|v| v.fix());
        let (Some(a), Some(b), Some(c3)) = (
            world(&cdt, ids[0]),
            world(&cdt, ids[1]),
            world(&cdt, ids[2]),
        ) else {
            continue;
        };
        out.push(if flip { [a, c3, b] } else { [a, b, c3] });
    }
    if out.is_empty() {
        return Err("a face não gerou triângulos".into());
    }
    Ok(out)
}

fn tessellate_face(
    b: &Brep,
    inst: &FaceInst,
    p: &TessParams,
    edges: &mut HashMap<usize, Option<EdgeSamples>>,
) -> R<Vec<[DVec3; 3]>> {
    let TShape::Face {
        surface,
        loc: sloc,
        children,
        ..
    } = &b.shapes[inst.index]
    else {
        return Err("não é uma face".into());
    };
    let surf = b.surface(*surface).ok_or("face sem superfície")?;
    // do quadro da superfície para o mundo
    let ts = inst.loc * b.location(*sloc);
    let mut pieces = vec![];
    for w in children {
        let TShape::Wire(edge_refs) = &b.shapes[w.index] else {
            continue;
        };
        if matches!(w.orient, Orient::Internal | Orient::External) {
            continue;
        }
        let wire_abs = inst.loc * b.location(w.loc);
        for e in edge_refs {
            if matches!(e.orient, Orient::Internal | Orient::External) {
                continue;
            }
            let TShape::Edge { reps, .. } = &b.shapes[e.index] else {
                continue;
            };
            let e_abs = wire_abs * b.location(e.loc);
            let samples = edges
                .entry(e.index)
                .or_insert_with(|| edge_samples(b, e.index, p))
                .as_ref()
                .ok_or("aresta sem curva 3D que dê para amostrar")?;
            // posição relativa entre a aresta e a superfície (como o OpenCASCADE)
            let needed = e_abs.inverse() * ts;
            let reversed = w.orient.compose(e.orient) == Orient::Reversed;
            let mut uv = Vec::with_capacity(samples.s.len());
            let mut p3 = Vec::with_capacity(samples.s.len());
            // Em superfícies planas a curva 2D é só a projeção da curva 3D.
            // Alguns arquivos gravam uma reta no lugar do arco; projetar o 3D
            // mantém o contorno fiel e evita uma emenda reta no meio da peça.
            let planar = plane_axes(surf).is_some();
            let pcurve = if planar {
                None
            } else {
                pcurve_for(reps, b, *surface, &needed, reversed)
            };
            match pcurve {
                Some((pc, first, last)) => {
                    let curve2 = b.curve2(pc).ok_or("curva 2D inexistente")?;
                    for (s, q) in samples.s.iter().zip(&samples.pts) {
                        uv.push(
                            curve2
                                .point(first + (last - first) * s)
                                .ok_or("curva 2D não avaliável")?,
                        );
                        p3.push(e_abs.transform_point3(*q));
                    }
                }
                None => {
                    // faces planas costumam não gravar a curva 2D: ela é a
                    // projeção da curva 3D no plano (como o OpenCASCADE faz)
                    let ax = plane_axes(surf).ok_or("aresta sem curva 2D nesta superfície")?;
                    let inv = ts.inverse();
                    for q in &samples.pts {
                        let world = e_abs.transform_point3(*q);
                        let d = inv.transform_point3(world) - ax.o;
                        uv.push(DVec2::new(
                            d.dot(ax.x) / ax.x.length_squared(),
                            d.dot(ax.y) / ax.y.length_squared(),
                        ));
                        p3.push(world);
                    }
                }
            }
            pieces.push(Piece { uv, p3 });
        }
    }
    if pieces.is_empty() {
        return Err("face sem contorno".into());
    }
    let loops = chain(pieces)?;
    if loops.is_empty() {
        return Err("face sem laço fechado".into());
    }
    let flip = (inst.ori == Orient::Reversed) ^ (ts.matrix3.determinant() < 0.0);
    triangulate(surf, &ts, &loops, p, flip)
}

/// Arestas que não têm exatamente um triângulo em cada sentido.
fn open_edges(m: &MeshData) -> Vec<(u32, u32)> {
    let mut n: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
    for t in &m.tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let e = n.entry((a.min(b), a.max(b))).or_default();
            if a < b {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
        }
    }
    let mut v: Vec<(u32, u32)> = n
        .into_iter()
        .filter(|(_, c)| *c != (1, 1))
        .map(|(e, _)| e)
        .collect();
    v.sort_unstable();
    v
}

/// A malha é um sólido fechado (toda aresta com exatamente um triângulo em cada sentido).
pub(crate) fn is_closed(m: &MeshData) -> bool {
    !m.tris.is_empty() && open_edges(m).is_empty()
}

/// Solda vértices a até `tol` de distância, inclusive quando caem em células
/// vizinhas da grade. Duas faces que chegam à mesma quina por caminhos
/// diferentes podem gravar pontos a alguns micrômetros um do outro; sem isso a
/// malha fica com arestas duplicadas e não fecha.
fn soldar_vertices(m: &mut MeshData, tol: f32) {
    if tol <= 0.0 {
        return;
    }
    let inv = 1.0 / tol;
    let cell = |v: Vec3| {
        (
            (v.x * inv).floor() as i64,
            (v.y * inv).floor() as i64,
            (v.z * inv).floor() as i64,
        )
    };
    let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut novos: Vec<Vec3> = Vec::with_capacity(m.verts.len());
    let mut remap = vec![0u32; m.verts.len()];
    for (i, v) in m.verts.iter().enumerate() {
        let (cx, cy, cz) = cell(*v);
        let mut achou = None;
        'busca: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(ids) = cells.get(&(cx + dx, cy + dy, cz + dz)) {
                        for id in ids {
                            if (novos[*id as usize] - *v).length_squared() <= tol * tol {
                                achou = Some(*id);
                                break 'busca;
                            }
                        }
                    }
                }
            }
        }
        remap[i] = match achou {
            Some(id) => id,
            None => {
                let id = novos.len() as u32;
                novos.push(*v);
                cells.entry((cx, cy, cz)).or_default().push(id);
                id
            }
        };
    }
    m.tris = m
        .tris
        .iter()
        .map(|t| t.map(|i| remap[i as usize]))
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .collect();
    m.verts = novos;
}

/// Repara a malha: tira triângulos de área zero (pontos colineares na borda)
/// e fecha junções em T, dividindo o triângulo que tem a aresta inteira no
/// vértice vizinho que cai sobre ela.
fn heal(m: &mut MeshData) {
    let pos = |m: &MeshData, i: u32| m.verts[i as usize];
    let verts = m.verts.clone();
    m.tris.retain(|t| {
        let (a, b, c) = (
            verts[t[0] as usize],
            verts[t[1] as usize],
            verts[t[2] as usize],
        );
        t[0] != t[1] && t[1] != t[2] && t[0] != t[2] && (b - a).cross(c - a).length() > 1e-7
    });
    for _ in 0..16 {
        let open = open_edges(m);
        if open.is_empty() {
            break;
        }
        let ends: Vec<u32> = {
            let mut v: Vec<u32> = open.iter().flat_map(|(a, b)| [*a, *b]).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let mut changed = false;
        'edges: for (a, b) in open {
            let (pa, pb) = (pos(m, a), pos(m, b));
            let ab = pb - pa;
            let len2 = ab.length_squared();
            if len2 < 1e-12 {
                continue;
            }
            for &v in &ends {
                if v == a || v == b {
                    continue;
                }
                let pv = pos(m, v);
                let t = (pv - pa).dot(ab) / len2;
                if t <= 1e-4 || t >= 1.0 - 1e-4 || (pv - (pa + ab * t)).length() > 1e-3 {
                    continue;
                }
                // divide cada triângulo que tem essa aresta
                let mut novos = vec![];
                m.tris.retain(|tr| {
                    for k in 0..3 {
                        let (x, y, z) = (tr[k], tr[(k + 1) % 3], tr[(k + 2) % 3]);
                        if (x == a && y == b) || (x == b && y == a) {
                            novos.push([x, v, z]);
                            novos.push([v, y, z]);
                            return false;
                        }
                    }
                    true
                });
                if !novos.is_empty() {
                    m.tris.extend(novos);
                    changed = true;
                    break 'edges;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Malha de todo o BREP (as faces de todos os sólidos e cascas).
pub fn tessellate(b: &Brep, p: &TessParams) -> R<Tess> {
    tessellate_com(b, p, None)
}

/// Converte nomes de subelementos do FreeCAD (`Face1`, `Face2`) em índices
/// internos (0-based). Só faces são suportadas para importar malha.
pub fn face_indices(names: &[String]) -> R<Vec<usize>> {
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let name = name.trim();
        let n = name
            .strip_prefix("Face")
            .filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| format!("subelemento '{name}' não suportado; use FaceN"))?
            .parse::<usize>()
            .map_err(|_| format!("subelemento '{name}' inválido"))?;
        if n == 0 {
            return Err(format!(
                "subelemento '{name}' inválido: as faces começam em 1"
            ));
        }
        out.push(n - 1);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Malha só das faces indicadas (índices na ordem de `walk`), usada por
/// links para subelementos como `Face1`.
pub fn tessellate_faces(b: &Brep, p: &TessParams, faces: &[usize]) -> R<Tess> {
    tessellate_com(b, p, Some(faces))
}

fn tessellate_com(b: &Brep, p: &TessParams, selecao: Option<&[usize]>) -> R<Tess> {
    let mut insts = vec![];
    walk(
        b,
        b.root,
        DAffine3::IDENTITY,
        Orient::Forward,
        &mut insts,
        0,
    );
    if insts.is_empty() {
        return Err("a forma não tem faces".into());
    }
    if let Some(sel) = selecao {
        if let Some(&bad) = sel.iter().find(|&&i| i >= insts.len()) {
            return Err(format!(
                "face {} não existe (a forma tem {} faces)",
                bad + 1,
                insts.len()
            ));
        }
    }
    let mut edges: HashMap<usize, Option<EdgeSamples>> = HashMap::new();
    let mut tris: Vec<[DVec3; 3]> = vec![];
    let mut skipped = vec![];
    let mut usadas = 0;
    for (k, inst) in insts.iter().enumerate() {
        if selecao.is_some_and(|s| !s.contains(&k)) {
            continue;
        }
        if crate::jobs::cancelada() {
            return Err(crate::jobs::CANCELADO.into());
        }
        usadas += 1;
        match tessellate_face(b, inst, p, &mut edges) {
            Ok(t) => tris.extend(t),
            Err(e) => skipped.push(format!("face {}: {e}", k + 1)),
        }
    }
    if usadas == 0 {
        return Err("nenhuma das faces indicadas existe".into());
    }
    if tris.is_empty() {
        return Err(format!(
            "nenhuma face pôde ser triangulada ({})",
            skipped.first().cloned().unwrap_or_default()
        ));
    }
    let verts: Vec<Vec3> = tris.iter().flatten().map(|v| v.as_vec3()).collect();
    let idx: Vec<[u32; 3]> = (0..tris.len() as u32)
        .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
        .collect();
    let mut mesh = crate::objects::weld(&verts, &idx);
    soldar_vertices(&mut mesh, (p.tol as f32 * 0.05).clamp(1e-4, 0.05));
    heal(&mut mesh);
    crate::objects::orient_outward(&mut mesh);
    Ok(Tess {
        mesh,
        faces: usadas,
        skipped,
    })
}

#[cfg(test)]
pub(crate) mod tests_util {
    pub(crate) use super::tests::{fechada, volume};
}

#[cfg(test)]
mod tests {
    use super::super::brep::{self, tests::CILINDRO};
    use super::*;
    use std::collections::HashMap;

    const CUBO: &str = include_str!("fixtures/cubo.brp");
    const TRONCO: &str = include_str!("fixtures/tronco_de_cone.brp");

    pub(crate) fn malha(txt: &str, p: &TessParams) -> Tess {
        tessellate(&brep::parse(txt).unwrap(), p).unwrap()
    }

    /// Cada aresta (par de vértices) pertence a exatamente dois triângulos,
    /// em sentidos opostos: a malha é um sólido fechado.
    pub(crate) fn fechada(m: &MeshData) -> Result<(), String> {
        let mut n: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
        for t in &m.tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let e = n.entry((a.min(b), a.max(b))).or_default();
                if a < b {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                }
            }
        }
        let ruins = n.values().filter(|(a, b)| !(*a == 1 && *b == 1)).count();
        if ruins == 0 {
            Ok(())
        } else {
            Err(format!("{ruins} arestas de {} não fecham", n.len()))
        }
    }

    pub(crate) fn volume(m: &MeshData) -> f64 {
        crate::objects::signed_volume(m) as f64
    }

    #[test]
    fn cubo_de_primitiva_vira_doze_triangulos_fechados() {
        let t = malha(CUBO, &TessParams::default());
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
        assert_eq!(t.faces, 6);
        assert_eq!(t.mesh.tris.len(), 12, "dois triângulos por face plana");
        assert_eq!(t.mesh.verts.len(), 8);
        fechada(&t.mesh).unwrap();
        // 2,5 × 12 × (largura da fixture): o volume sai do próprio BREP
        let (lo, hi) = t.mesh.verts.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(l, h), v| (l.min(*v), h.max(*v)),
        );
        let d = hi - lo;
        assert!(
            (volume(&t.mesh) - (d.x * d.y * d.z) as f64).abs() < 1e-3,
            "{d:?} {}",
            volume(&t.mesh)
        );
        assert!(volume(&t.mesh) > 0.0, "faces para fora");
    }

    #[test]
    fn cilindro_fecha_e_tem_o_volume_certo() {
        let t = malha(CILINDRO, &TessParams::default());
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
        fechada(&t.mesh).unwrap();
        let esperado = std::f64::consts::PI * 25.0 * 25.0 * 70.0;
        let v = volume(&t.mesh);
        // polígono inscrito: um pouco menos que o cilindro exato
        assert!(v < esperado && v > esperado * 0.99, "{v} vs {esperado}");
        // a altura sai certa (de 0 a 70 em Z do arquivo)
        let zs: Vec<f32> = t.mesh.verts.iter().map(|v| v.z).collect();
        let (zmin, zmax) = (
            zs.iter().cloned().fold(f32::MAX, f32::min),
            zs.iter().cloned().fold(f32::MIN, f32::max),
        );
        assert!((zmax - zmin - 70.0).abs() < 1e-3);
    }

    #[test]
    fn malha_mais_fina_aproxima_melhor() {
        let grossa = malha(CILINDRO, &TessParams { tol: 1.0, ang: 0.8 });
        let fina = malha(
            CILINDRO,
            &TessParams {
                tol: 0.01,
                ang: 0.1,
            },
        );
        assert!(fina.mesh.tris.len() > grossa.mesh.tris.len() * 2);
        let esperado = std::f64::consts::PI * 25.0 * 25.0 * 70.0;
        assert!((esperado - volume(&fina.mesh)).abs() < (esperado - volume(&grossa.mesh)).abs());
        fechada(&fina.mesh).unwrap();
        fechada(&grossa.mesh).unwrap();
    }

    #[test]
    fn tronco_de_cone_fecha_e_tem_o_volume_do_tronco() {
        let t = malha(
            TRONCO,
            &TessParams {
                tol: 0.02,
                ang: 0.1,
            },
        );
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
        fechada(&t.mesh).unwrap();
        // raio 25 na base, 4 no topo, altura 20: V = πh/3 (R² + Rr + r²)
        let esperado = std::f64::consts::PI * 20.0 / 3.0 * (625.0 + 100.0 + 16.0);
        let v = volume(&t.mesh);
        assert!((v - esperado).abs() / esperado < 0.01, "{v} vs {esperado}");
    }

    #[test]
    fn reparo_fecha_juncao_em_t_e_tira_triangulo_de_area_zero() {
        // cubo de 2: a face de cima usa um vértice extra M no meio da aresta
        // V0-V1, e a face da frente tem a aresta inteira (junção em T)
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let verts = vec![
            v(0., 0., 0.),
            v(2., 0., 0.),
            v(2., 2., 0.),
            v(0., 2., 0.),
            v(0., 0., 2.),
            v(2., 0., 2.),
            v(2., 2., 2.),
            v(0., 2., 2.),
            v(1., 0., 2.), // M, no meio da aresta 4-5 (de cima com a frente)
        ];
        let tris = vec![
            // base e lados (orientados para fora)
            [0, 2, 1],
            [0, 3, 2],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
            // frente (y = 0) com a aresta 4-5 inteira
            [0, 1, 5],
            [0, 5, 4],
            // topo com o vértice M na aresta 4-5
            [4, 8, 7],
            [8, 5, 6],
            [8, 6, 7],
            // triângulo de área zero (colinear)
            [4, 8, 5],
        ];
        let mut m = MeshData { verts, tris };
        assert!(fechada(&m).is_err());
        heal(&mut m);
        fechada(&m).unwrap();
        assert!((volume(&m) - 8.0).abs() < 1e-5, "{}", volume(&m));
        assert_eq!(
            m.tris.len(),
            14 - 1 + 1,
            "tirou o degenerado e dividiu um triângulo"
        );
    }

    #[test]
    fn solda_vertices_quase_coincidentes_fecha_a_malha() {
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let mut verts = vec![
            v(0., 0., 0.),
            v(2., 0., 0.),
            v(2., 2., 0.),
            v(0., 2., 0.),
            v(0., 0., 2.),
            v(2., 0., 2.),
            v(2., 2., 2.),
            v(0., 2., 2.),
        ];
        let mut tris = vec![
            [0, 2, 1],
            [0, 3, 2],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
            // topo com vértices próprios, 2 µm acima dos originais
            [4, 5, 6],
            [4, 6, 7],
        ];
        let topo = [8, 9, 10, 11];
        verts.extend([
            v(0., 0., 2.002),
            v(2., 0., 2.002),
            v(2., 2., 2.002),
            v(0., 2., 2.002),
        ]);
        for t in tris.iter_mut().skip(10) {
            for i in t {
                *i = topo[(*i - 4) as usize];
            }
        }
        let mut m = MeshData { verts, tris };
        assert!(fechada(&m).is_err(), "o topo separado deixa a malha aberta");
        soldar_vertices(&mut m, 0.005);
        fechada(&m).unwrap();
        assert_eq!(m.verts.len(), 8);
        assert_eq!(m.tris.len(), 12);
    }

    #[test]
    fn amostragem_adaptativa_divide_so_o_que_curva() {
        let reta = |t: f64| Some(DVec3::new(t, 2.0 * t, 0.0));
        assert_eq!(
            adaptive(&reta, 0.0, 10.0, 0.1, 0.35, 0).unwrap(),
            vec![0.0, 10.0]
        );
        let circ = |t: f64| Some(DVec3::new(10.0 * t.cos(), 10.0 * t.sin(), 0.0));
        let ts = adaptive(&circ, 0.0, std::f64::consts::TAU, 0.1, 0.35, 2).unwrap();
        assert!(ts.len() > 12, "{}", ts.len());
        assert_eq!(ts[0], 0.0);
        assert!((ts.last().unwrap() - std::f64::consts::TAU).abs() < 1e-12);
        assert!(ts.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn dentro_e_fora_de_um_poligono() {
        let q = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        assert!(point_in_polygon(&q, DVec2::new(2.0, 2.0)));
        assert!(!point_in_polygon(&q, DVec2::new(5.0, 2.0)));
        assert!((dist_to_segment(DVec2::new(2.0, 1.0), q[0], q[1]) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn extrusao_de_arco_nao_gera_triangulo_de_area_zero() {
        // Numa extrusão de arco a borda vira uma reta em UV. Pontos
        // colineares podem virar um triângulo sem área e uma corda solta na
        // malha 3D; a triangulação precisa descartá-los.
        let r = 2.5381774252162463;
        let surf = Surface::LinearExtrusion {
            dir: DVec3::Z,
            basis: Curve3::Circle {
                ax: Axes {
                    o: DVec3::ZERO,
                    z: DVec3::Z,
                    x: DVec3::X,
                    y: DVec3::Y,
                },
                r,
            },
        };
        let (u0, u1) = (2.06032615783921, 6.482685148093234);
        let uv = {
            let mut uv = Vec::new();
            for i in 0..=8 {
                uv.push(DVec2::new(u0 + (u1 - u0) * i as f64 / 8.0, 0.0));
            }
            for j in 1..=8 {
                uv.push(DVec2::new(u1, -j as f64 / 8.0));
            }
            for i in (0..8).rev() {
                uv.push(DVec2::new(u0 + (u1 - u0) * i as f64 / 8.0, -1.0));
            }
            for j in (1..8).rev() {
                uv.push(DVec2::new(u0, -j as f64 / 8.0));
            }
            uv
        };
        let p3 = uv.iter().map(|q| surf.point(q.x, q.y).unwrap()).collect();
        let loops = vec![Loop { uv, p3 }];
        let tris = triangulate(
            &surf,
            &DAffine3::IDENTITY,
            &loops,
            &TessParams::default(),
            false,
        )
        .unwrap();
        assert!(!tris.is_empty());
        for t in &tris {
            let area2 = (t[1] - t[0]).cross(t[2] - t[0]).length();
            assert!(area2 > 1e-9, "triângulo de área zero: {t:?}");
        }
    }

    #[test]
    fn nomes_de_face_viram_indices_sem_repeticao() {
        let nomes = vec![
            "Face1".to_string(),
            "Face3".to_string(),
            "Face1".to_string(),
        ];
        assert_eq!(face_indices(&nomes).unwrap(), [0, 2]);
        assert!(
            face_indices(&["Edge1".into()])
                .unwrap_err()
                .contains("Edge1")
        );
        assert!(face_indices(&["Face0".into()]).is_err());
        assert!(face_indices(&["Face".into()]).is_err());
    }
}

#[cfg(test)]
pub(crate) mod depuracao {
    use super::*;

    /// Triângulos repetidos (mesmos três vértices), que deixam arestas com
    /// quatro triângulos em vez de dois.
    pub(crate) fn triangulos_repetidos(m: &MeshData) -> usize {
        let mut vistos = std::collections::HashSet::new();
        m.tris
            .iter()
            .filter(|t| {
                let mut k = **t;
                k.sort_unstable();
                !vistos.insert(k)
            })
            .count()
    }

    /// Triângulos repetidos com suas coordenadas e orientação.
    pub(crate) fn repetidos_detalhados(m: &MeshData) -> Vec<String> {
        let mut grupos: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
        for (i, t) in m.tris.iter().enumerate() {
            let mut k = *t;
            k.sort_unstable();
            grupos.entry(k).or_default().push(i);
        }
        let mut out = vec![];
        for (k, ids) in grupos.into_iter().filter(|(_, v)| v.len() > 1) {
            let ps = k.map(|i| m.verts[i as usize]);
            let orientacoes: Vec<String> =
                ids.iter().map(|i| format!("{:?}", m.tris[*i])).collect();
            out.push(format!(
                "{:?} em {:.4?}: {}",
                ids,
                ps.map(|p| (p.x, p.y, p.z)),
                orientacoes.join(" | ")
            ));
        }
        out.sort();
        out
    }

    /// Arestas que continuam abertas depois de soldar e reparar a malha.
    pub(crate) fn arestas_abertas_finais(b: &Brep, p: &TessParams) -> Vec<String> {
        let Ok(t) = tessellate(b, p) else {
            return vec!["sem malha".into()];
        };
        let mut n: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
        for tri in &t.mesh.tris {
            for k in 0..3 {
                let (a, c) = (tri[k], tri[(k + 1) % 3]);
                let e = n.entry((a.min(c), a.max(c))).or_default();
                if a < c {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                }
            }
        }
        let mut out: Vec<String> = n
            .into_iter()
            .filter(|(_, c)| *c != (1, 1))
            .map(|((a, c), (ida, idc))| {
                let (pa, pc) = (t.mesh.verts[a as usize], t.mesh.verts[c as usize]);
                format!(
                    "{:.3?}->{:.3?}: {ida} ida, {idc} ida",
                    (pa.x, pa.y, pa.z),
                    (pc.x, pc.y, pc.z)
                )
            })
            .collect();
        out.sort();
        out
    }

    /// Para um BREP, aponta quais faces tocam as arestas que não fecham.
    pub(crate) fn arestas_abertas(b: &Brep, p: &TessParams) -> Vec<String> {
        let mut insts = vec![];
        walk(
            b,
            b.root,
            DAffine3::IDENTITY,
            Orient::Forward,
            &mut insts,
            0,
        );
        let mut edges = HashMap::new();
        type Key = ((i64, i64, i64), (i64, i64, i64));
        let key = |v: DVec3| {
            (
                (v.x * 1e3).round() as i64,
                (v.y * 1e3).round() as i64,
                (v.z * 1e3).round() as i64,
            )
        };
        let mut mapa: HashMap<Key, Vec<(usize, i32)>> = HashMap::new();
        for (k, inst) in insts.iter().enumerate() {
            let Ok(tris) = tessellate_face(b, inst, p, &mut edges) else {
                continue;
            };
            for t in tris {
                for q in 0..3 {
                    let (a, c) = (key(t[q]), key(t[(q + 1) % 3]));
                    let (ka, dir) = if a < c { ((a, c), 1) } else { ((c, a), -1) };
                    mapa.entry(ka).or_default().push((k, dir));
                }
            }
        }
        let mut out = vec![];
        for (e, v) in &mapa {
            let soma: i32 = v.iter().map(|x| x.1).sum();
            if !(v.len() == 2 && soma == 0) {
                let faces: Vec<String> = v
                    .iter()
                    .map(|(k, d)| {
                        let TShape::Face { surface, .. } = &b.shapes[insts[*k].index] else {
                            unreachable!()
                        };
                        let nome = format!("{:?}", b.surface(*surface).unwrap());
                        format!(
                            "inst {k} {} dir {d}",
                            nome.split(|c: char| !c.is_alphanumeric())
                                .next()
                                .unwrap_or("")
                        )
                    })
                    .collect();
                out.push(format!(
                    "{:.3?}->{:.3?}: {}",
                    (e.0.0 as f64 / 1e3, e.0.1 as f64 / 1e3, e.0.2 as f64 / 1e3),
                    (e.1.0 as f64 / 1e3, e.1.1 as f64 / 1e3, e.1.2 as f64 / 1e3),
                    faces.join(" | ")
                ));
            }
        }
        out.sort();
        out
    }
}
