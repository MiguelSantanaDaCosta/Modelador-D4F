//! Testes: suportes livres de componentes.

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
