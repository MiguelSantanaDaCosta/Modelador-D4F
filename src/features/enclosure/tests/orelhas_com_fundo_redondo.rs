//! Testes: orelhas com fundo redondo.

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
