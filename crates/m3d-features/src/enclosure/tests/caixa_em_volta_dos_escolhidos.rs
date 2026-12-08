//! Testes: caixa em volta dos escolhidos.

use super::*;
use crate::mold::MountHole;
use crate::sketch::Sketches;
use crate::solid::{BuildOpts, build};

fn placa(nome: &str, pos: Vec3) -> PlacedMold {
    let mut c = crate::mold::custom_component(nome, Vec3::new(40.0, 10.0, 25.0));
    c.holes = vec![MountHole {
        mark: true,
        x: 4.0,
        z: 4.0,
        diameter: 3.2,
    }];
    c.connectors.push(crate::mold::Connector {
        mark: true,
        name: "USB".into(),
        kind: crate::ports::PortKind::Auto,
        face: crate::mold::Face::NegX,
        min: Vec3::new(-1.0, 1.0, 8.0),
        max: Vec3::new(5.0, 4.0, 16.0),
    });
    let mut m = PlacedMold::new(c);
    m.pos = pos;
    m
}

fn base(ms: &[PlacedMold]) -> crate::solid::Solid {
    let mut sk = Sketches::default();
    for (v, s) in generate(ms, &EncParams::default(), Part::Base, 0)
        .unwrap()
        .shapes
    {
        sk.view_mut(v).push(s);
    }
    build(&sk, BuildOpts::default()).unwrap()
}

#[test]
fn a_caixa_so_envolve_os_componentes_marcados() {
    let a = placa("A", Vec3::new(0.0, 5.0, 0.0));
    let mut b = placa("B", Vec3::new(200.0, 5.0, 0.0)); // longe
    let ms = vec![a.clone(), b.clone()];
    let l2 = layout(&ms, &EncParams::default()).unwrap();
    assert!(
        l2.out_max.x - l2.out_min.x > 200.0,
        "com os dois a caixa é enorme"
    );
    b.in_box = false;
    let ms = vec![a.clone(), b];
    let l1 = layout(&ms, &EncParams::default()).unwrap();
    let so_a = layout(&[a], &EncParams::default()).unwrap();
    assert!((l1.out_min - so_a.out_min).length() < 1e-4);
    assert!((l1.out_max - so_a.out_max).length() < 1e-4);
}

#[test]
fn componente_de_fora_nao_gera_recortes_nem_suportes() {
    let a = placa("A", Vec3::new(0.0, 5.0, 0.0));
    let mut b = placa("B", Vec3::new(0.0, 5.0, 0.0));
    b.in_box = false; // mesmo lugar: só os recortes/suportes de A contam
    let com_b_fora = base(&[a.clone(), b]);
    let so_a = base(&[a]);
    assert!(
        (com_b_fora.volume() - so_a.volume()).abs() < 0.01,
        "{} vs {}",
        com_b_fora.volume(),
        so_a.volume()
    );
}

#[test]
fn sem_nenhum_componente_marcado_avisa() {
    let mut a = placa("A", Vec3::ZERO);
    a.in_box = false;
    let e = generate(&[a], &EncParams::default(), Part::Base, 0)
        .err()
        .unwrap();
    assert!(e.contains("Na caixa"), "{e}");
    let vazio: Vec<PlacedMold> = vec![];
    let e = generate(&vazio, &EncParams::default(), Part::Base, 0)
        .err()
        .unwrap();
    assert!(e.contains("Adicione componentes"), "{e}");
}

#[test]
fn projetos_antigos_sem_in_box_abrem_com_tudo_na_caixa() {
    let m = placa("A", Vec3::ZERO);
    let mut v = serde_json::to_value(&m).unwrap();
    v.as_object_mut().unwrap().remove("in_box");
    let back: PlacedMold = serde_json::from_value(v).unwrap();
    assert!(back.in_box && back.boxed());
}
