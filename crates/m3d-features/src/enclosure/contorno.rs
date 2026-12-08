//! Contorno da placa: a caixa acompanha a forma real em vez do retângulo.

use super::*;
use crate::solid;

/// Contorno (visto de cima) do maior componente "na caixa" que tenha um.
pub fn contorno_da_caixa(molds: &[PlacedMold]) -> Option<Vec<Vec2>> {
    molds
        .iter()
        .filter(|m| m.boxed())
        .filter_map(|m| m.outline_top())
        .max_by(|a, b| area(a).total_cmp(&area(b)))
}

/// Índice do componente cujo contorno é usado pela caixa.
pub(super) fn indice_do_contorno(molds: &[PlacedMold]) -> Option<usize> {
    molds
        .iter()
        .enumerate()
        .filter(|(_, m)| m.boxed())
        .filter_map(|(i, m)| m.outline_top().map(|o| (i, area(&o))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

pub(super) fn distancia_a_borda(poly: &[Vec2], p: Vec2) -> f32 {
    mais_perto_da_borda(poly, p).distance(p)
}

pub(super) fn esta_dentro(poly: &[Vec2], p: Vec2) -> bool {
    dentro(poly, p)
}

pub(crate) fn area(p: &[Vec2]) -> f32 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f32>()
        .abs()
        / 2.0
}

/// Forma da vista Superior: o contorno deslocado `delta` mm (ou o retângulo
/// `lo`–`hi` quando não há contorno ou o deslocamento faz a forma sumir).
pub(super) fn forma_superior(
    contorno: &Option<Vec<Vec2>>,
    delta: f32,
    lo: Vec3,
    hi: Vec3,
    r: f32,
    chamfer: bool,
) -> Geometry {
    if let Some(c) = contorno
        && let Some(pts) = solid::offset_polygon_com(c, delta, r > 0.0 && !chamfer)
        && pts.len() >= 3
    {
        let n = pts.len();
        return Geometry::Poly {
            pts,
            corners: vec![Corner::default(); n],
        };
    }
    super::generate::rect_top(lo, hi, r, chamfer)
}

/// Ponto de `poly` mais perto de `p` (sobre a borda).
fn mais_perto_da_borda(poly: &[Vec2], p: Vec2) -> Vec2 {
    let mut melhor = (f32::MAX, p);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let q = a + ab * t;
        if q.distance(p) < melhor.0 {
            melhor = (q.distance(p), q);
        }
    }
    melhor.1
}

fn dentro(poly: &[Vec2], p: Vec2) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

/// O retângulo `rmin`–`rmax` (visto de cima) encosta no polígono?
pub(super) fn retangulo_toca_poligono(poly: &[Vec2], rmin: Vec2, rmax: Vec2) -> bool {
    let em_ret = |p: Vec2| p.x >= rmin.x && p.x <= rmax.x && p.y >= rmin.y && p.y <= rmax.y;
    if poly.iter().any(|p| em_ret(*p)) {
        return true;
    }
    let cantos = [
        rmin,
        Vec2::new(rmax.x, rmin.y),
        rmax,
        Vec2::new(rmin.x, rmax.y),
    ];
    if cantos.iter().any(|c| dentro(poly, *c)) {
        return true;
    }
    // arestas se cruzando
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        for j in 0..4 {
            let (c, d) = (cantos[j], cantos[(j + 1) % 4]);
            let (r, s) = (b - a, d - c);
            let den = r.perp_dot(s);
            if den.abs() < 1e-9 {
                continue;
            }
            let q = c - a;
            let t = q.perp_dot(s) / den;
            let u = q.perp_dot(r) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                return true;
            }
        }
    }
    false
}

/// Leva o ponto (x, z) do modelo para dentro de `poly` (visto de cima, y = -z).
pub(super) fn puxar_para_dentro(poly: &[Vec2], x: f32, z: f32) -> (f32, f32) {
    let p = Vec2::new(x, -z);
    if dentro(poly, p) {
        return (x, z);
    }
    let q = mais_perto_da_borda(poly, p);
    (q.x, -q.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mold::custom_component;

    pub(crate) fn placa_em_l() -> PlacedMold {
        let mut m = PlacedMold::new(custom_component("PCB em L", Vec3::new(60.0, 10.0, 40.0)));
        m.comp.outline = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(60.0, 0.0),
            Vec2::new(60.0, 15.0),
            Vec2::new(25.0, 15.0),
            Vec2::new(25.0, 40.0),
            Vec2::new(0.0, 40.0),
        ];
        m
    }

    #[test]
    fn contorno_vem_do_componente_e_acompanha_a_posicao() {
        let mut m = placa_em_l();
        m.pos = Vec3::new(100.0, 0.0, 50.0);
        let c = m.outline_top().unwrap();
        assert_eq!(c.len(), 6);
        let (lo, hi) = c
            .iter()
            .fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        assert!((hi.x - lo.x - 60.0).abs() < 1e-3 && (hi.y - lo.y - 40.0).abs() < 1e-3);
        assert!(lo.x >= 99.9 - 1e-3, "{lo:?}");
        // ida e volta: definir a partir de cima devolve o mesmo contorno local
        let mut n = PlacedMold::new(custom_component("x", Vec3::new(60.0, 10.0, 40.0)));
        n.pos = m.pos;
        n.set_outline_from_top(&c);
        assert_eq!(n.comp.outline.len(), m.comp.outline.len());
        for b in &m.comp.outline {
            assert!(
                n.comp.outline.iter().any(|a| a.distance(*b) < 1e-3),
                "falta {b:?}"
            );
        }
    }

    #[test]
    fn caixa_acompanha_placa_em_l() {
        let l = placa_em_l();
        let r = PlacedMold::new(custom_component(
            "PCB retangular",
            Vec3::new(60.0, 10.0, 40.0),
        ));
        let p = EncParams::default();
        let area_de = |m: &PlacedMold| {
            let g = generate(std::slice::from_ref(m), &p, Part::Base, 1).unwrap();
            let top = g
                .shapes
                .iter()
                .find(|(v, s)| *v == ViewKind::Top && s.op == Op::Add && s.auto)
                .unwrap();
            area(&top.1.outline())
        };
        let (al, ar) = (area_de(&l), area_de(&r));
        assert!(ar > 3000.0, "retângulo: {ar}");
        // o L não é um retângulo: a área é bem menor que a da sua caixa envolvente
        let externo = generate(std::slice::from_ref(&l), &p, Part::Base, 1)
            .unwrap()
            .shapes
            .into_iter()
            .find(|(v, s)| *v == ViewKind::Top && s.op == Op::Add && s.auto)
            .unwrap()
            .1
            .outline();
        let (lo, hi) = externo
            .iter()
            .fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
        let envolvente = (hi.x - lo.x) * (hi.y - lo.y);
        assert!(al < envolvente * 0.85, "{al} x envolvente {envolvente}");
        assert!(externo.len() > 8, "contorno com recorte, não um retângulo");
        // a cavidade (corte) também é um polígono, menor que o contorno externo
        let g = generate(std::slice::from_ref(&l), &p, Part::Base, 1).unwrap();
        let cav = g
            .shapes
            .iter()
            .find(|(v, s)| *v == ViewKind::Top && s.op == Op::Cut && s.pre)
            .unwrap();
        assert!(matches!(cav.1.geom, Geometry::Poly { .. }));
        assert!(area(&cav.1.outline()) < al);
        // a tampa tem o mesmo contorno externo da caixa
        let t = generate(&[l], &p, Part::Lid, 1).unwrap();
        let topo = t
            .shapes
            .iter()
            .find(|(v, s)| *v == ViewKind::Top && s.op == Op::Add)
            .unwrap();
        assert!((area(&topo.1.outline()) - al).abs() < 1.0);
    }

    #[test]
    fn postes_ficam_dentro_do_contorno() {
        let l = placa_em_l();
        let p = EncParams::default();
        let g = generate(std::slice::from_ref(&l), &p, Part::Base, 1).unwrap();
        let lay = layout(std::slice::from_ref(&l), &p).unwrap();
        let (pts, _) = screw_points_report(std::slice::from_ref(&l), &lay, &p, 6.4);
        let c = contorno_da_caixa(&[l]).unwrap();
        let cav = g
            .shapes
            .iter()
            .find(|(v, s)| *v == ViewKind::Top && s.op == Op::Cut && s.pre)
            .unwrap()
            .1
            .outline();
        assert!(!pts.is_empty());
        for (x, z) in pts {
            assert!(
                dentro(&cav, Vec2::new(x, -z)),
                "poste ({x}, {z}) fora da cavidade; contorno {c:?}"
            );
        }
    }
}
