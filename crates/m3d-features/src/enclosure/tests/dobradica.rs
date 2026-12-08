//! Testes: dobradica.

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
