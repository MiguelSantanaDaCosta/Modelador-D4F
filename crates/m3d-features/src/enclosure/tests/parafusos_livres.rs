//! Testes: parafusos livres.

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
