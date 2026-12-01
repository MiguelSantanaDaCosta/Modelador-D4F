//! Análise de espessura de parede: de pontos da superfície, lança um raio para
//! dentro do material (contra a normal) e mede a distância até a face oposta.

use crate::solid::Solid;
use glam::Vec3;

/// Ponto da superfície onde a parede é mais fina que o limite.
#[derive(Clone, Copy, Debug)]
pub struct ThinSpot {
    pub pos: Vec3,
    pub thickness: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Menor espessura encontrada (None se nada pôde ser medido).
    pub min: Option<f32>,
    /// Pontos abaixo do limite, os mais finos primeiro.
    pub thin: Vec<ThinSpot>,
    pub samples: usize,
    pub limit: f32,
}

const MAX_SPOTS: usize = 300;

struct Tri {
    a: Vec3,
    e1: Vec3,
    e2: Vec3,
    n: Vec3,
    lo: Vec3,
    hi: Vec3,
}

fn triangles(s: &Solid) -> Vec<Tri> {
    s.tris
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| s.verts[i as usize]);
            let n = (b - a).cross(c - a);
            (n.length_squared() > 1e-12).then(|| Tri {
                a,
                e1: b - a,
                e2: c - a,
                n: n.normalize(),
                lo: a.min(b).min(c),
                hi: a.max(b).max(c),
            })
        })
        .collect()
}

/// Distância até a primeira face atingida, ignorando `skip`.
fn cast(tris: &[Tri], origin: Vec3, dir: Vec3, skip: usize) -> Option<f32> {
    let inv = Vec3::new(1.0 / dir.x, 1.0 / dir.y, 1.0 / dir.z);
    let mut best: Option<f32> = None;
    for (i, t) in tris.iter().enumerate() {
        if i == skip {
            continue;
        }
        // caixa envolvente do triângulo (slab test)
        let (t1, t2) = ((t.lo - origin) * inv, (t.hi - origin) * inv);
        let (near, far) = (t1.min(t2), t1.max(t2));
        let enter = near.x.max(near.y).max(near.z);
        let exit = far.x.min(far.y).min(far.z);
        if exit < enter.max(1e-4) || best.is_some_and(|b| enter > b) {
            continue;
        }
        // Möller–Trumbore
        let p = dir.cross(t.e2);
        let det = t.e1.dot(p);
        if det.abs() < 1e-9 {
            continue;
        }
        let f = 1.0 / det;
        let s = origin - t.a;
        let u = f * s.dot(p);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(t.e1);
        let v = f * dir.dot(q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let d = f * t.e2.dot(q);
        if d > 1e-4 && best.is_none_or(|b| d < b) {
            best = Some(d);
        }
    }
    best
}

/// Mede a espessura em até `max_samples` pontos da superfície.
pub fn analyze(solid: &Solid, limit: f32, max_samples: usize) -> Report {
    let tris = triangles(solid);
    let mut report = Report {
        limit,
        ..Report::default()
    };
    if tris.is_empty() || max_samples == 0 {
        return report;
    }
    // Um ponto por triângulo (centroide), espaçados para caber no limite.
    let stride = tris.len().div_ceil(max_samples).max(1);
    let mut spots: Vec<ThinSpot> = vec![];
    for (i, t) in tris.iter().enumerate().step_by(stride) {
        let c = t.a + (t.e1 + t.e2) / 3.0;
        let Some(d) = cast(&tris, c - t.n * 1e-3, -t.n, i) else {
            continue;
        };
        let thickness = d + 1e-3;
        report.samples += 1;
        report.min = Some(report.min.map_or(thickness, |m| m.min(thickness)));
        if thickness < limit {
            spots.push(ThinSpot { pos: c, thickness });
        }
    }
    // Agrupa em células de 2 mm guardando o ponto mais fino de cada uma.
    spots.sort_by(|a, b| a.thickness.total_cmp(&b.thickness));
    let mut seen = std::collections::HashSet::new();
    for s in spots {
        let key = (s.pos / 2.0).floor().as_ivec3();
        if seen.insert(key) {
            report.thin.push(s);
            if report.thin.len() >= MAX_SPOTS {
                break;
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Corner, Geometry, Op, Shape, Sketches, ViewKind};
    use crate::solid::{BuildOpts, build};
    use glam::Vec2;

    fn rect(lo: (f32, f32), hi: (f32, f32), op: Op, span: Option<(f32, f32)>) -> Shape {
        let mut s = Shape::new(
            Geometry::Rect {
                min: Vec2::new(lo.0, lo.1),
                max: Vec2::new(hi.0, hi.1),
                corner: Corner::default(),
            },
            op,
        );
        s.span = span;
        s
    }

    /// Caixa aberta 40×20×30 com paredes `wall` e piso de 2 mm.
    fn caixa(wall: f32) -> Solid {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect((0.0, 0.0), (40.0, 20.0), Op::Add, None));
        sk.view_mut(ViewKind::Top)
            .push(rect((0.0, -30.0), (40.0, 0.0), Op::Add, None));
        sk.view_mut(ViewKind::Top).push(rect(
            (wall, -30.0 + wall),
            (40.0 - wall, -wall),
            Op::Cut,
            Some((2.0, 21.0)),
        ));
        build(&sk, BuildOpts::default()).expect("sólido")
    }

    #[test]
    fn mede_a_espessura_da_parede() {
        let r = analyze(&caixa(2.0), 1.2, 3000);
        let min = r.min.expect("mediu");
        assert!((min - 2.0).abs() < 0.05, "mínimo {min}");
        assert!(
            r.thin.is_empty(),
            "nada abaixo de 1,2 mm: {:?}",
            r.thin.len()
        );
        assert!(r.samples > 20);
    }

    #[test]
    fn aponta_paredes_finas() {
        let r = analyze(&caixa(0.8), 1.2, 3000);
        let min = r.min.unwrap();
        assert!((min - 0.8).abs() < 0.05, "mínimo {min}");
        assert!(!r.thin.is_empty());
        assert!(r.thin.iter().all(|s| s.thickness < 1.2));
        assert!(
            r.thin.windows(2).all(|w| w[0].thickness <= w[1].thickness),
            "mais finos primeiro"
        );
    }

    #[test]
    fn bloco_maciço_e_a_propria_dimensao() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect((0.0, 0.0), (10.0, 10.0), Op::Add, None));
        sk.view_mut(ViewKind::Top)
            .push(rect((0.0, -10.0), (10.0, 0.0), Op::Add, None));
        let s = build(&sk, BuildOpts::default()).unwrap();
        let r = analyze(&s, 1.2, 500);
        assert!((r.min.unwrap() - 10.0).abs() < 0.05, "{:?}", r.min);
        assert!(r.thin.is_empty());
    }

    #[test]
    fn respeita_o_limite_de_amostras_e_solido_vazio() {
        let r = analyze(&caixa(2.0), 1.2, 10);
        assert!(r.samples <= 10);
        let vazio = Solid {
            verts: vec![],
            tris: vec![],
            edges: vec![],
        };
        let r = analyze(&vazio, 1.2, 100);
        assert!(r.min.is_none() && r.samples == 0);
    }
}
