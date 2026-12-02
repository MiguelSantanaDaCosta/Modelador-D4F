//! Testes: orelhas.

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
