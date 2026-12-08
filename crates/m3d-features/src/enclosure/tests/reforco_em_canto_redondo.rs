//! Testes: reforco em canto redondo.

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
