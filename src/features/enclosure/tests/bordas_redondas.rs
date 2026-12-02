//! Testes: bordas redondas.

use super::*;
use crate::sketch::Sketches;
use crate::solid::{BuildOpts, Solid, build};

fn placa() -> Vec<PlacedMold> {
    vec![PlacedMold::new(crate::mold::custom_component(
        "Placa",
        Vec3::new(60.0, 12.0, 40.0),
    ))]
}

fn solido(p: &EncParams, part: Part) -> Solid {
    let mut sk = Sketches::default();
    for (v, s) in generate(&placa(), p, part, 0).unwrap().shapes {
        sk.view_mut(v).push(s);
    }
    build(&sk, BuildOpts::default()).unwrap()
}

/// Caixa simples, sem recursos internos que criariam paredes finas próprias.
fn lisa(edge: f32, wall: f32) -> EncParams {
    EncParams {
        wall,
        floor: wall,
        corner_r: 6.0,
        corner_posts: false,
        standoffs: false,
        cutouts: false,
        edge_r: edge,
        ..EncParams::default()
    }
}

#[test]
fn limite_do_fundo_cresce_com_a_espessura() {
    let a = bottom_edge_limit(2.0, 2.0);
    assert!((a - 3.93).abs() < 0.05, "{a}");
    assert!(bottom_edge_limit(3.0, 3.0) > a + 1.5);
    // raio pequeno nunca é limitado
    assert!(bottom_edge_limit(2.0, 2.0) >= 2.0);
}

#[test]
fn raios_efetivos_respeitam_os_limites() {
    let ms = placa();
    let p = lisa(10.0, 2.0);
    let l = layout(&ms, &p).unwrap();
    let (rb, rt) = edge_radii(&p, &l);
    assert!(
        (rb - bottom_edge_limit(2.0, 2.0)).abs() < 1e-3,
        "fundo {rb}"
    );
    assert!((rt - (p.lid - 0.8)).abs() < 1e-3, "topo {rt}");
    assert_eq!(edge_radii(&lisa(0.0, 2.0), &l), (0.0, 0.0));
}

#[test]
fn raio_grande_no_fundo_mantem_a_parede_acima_do_minimo() {
    // a análise de espessura mede a parede em todo o contorno, inclusive no canto
    for (edge, wall) in [(3.9, 2.0), (6.0, 3.0)] {
        let p = lisa(edge, wall);
        let s = solido(&p, Part::Base);
        let r = crate::thickness::analyze(&s, 1.0, 4000);
        let min = r.min.unwrap();
        assert!(
            min >= MIN_EDGE_WALL * 0.85,
            "raio {edge}, parede {wall}: espessura mínima {min}"
        );
    }
}

#[test]
fn mais_arredondado_tira_mais_material_e_mantem_as_medidas() {
    let reta = solido(&lisa(0.0, 2.0), Part::Base);
    let suave = solido(&lisa(2.0, 2.0), Part::Base);
    let redonda = solido(&lisa(3.9, 2.0), Part::Base);
    assert!(redonda.volume() < suave.volume() - 5.0);
    assert!(suave.volume() < reta.volume() - 5.0);
    let (l0, h0) = reta.bounds();
    let (l1, h1) = redonda.bounds();
    assert!((l0 - l1).length() < 0.01 && (h0 - h1).length() < 0.01);
}

#[test]
fn emenda_entre_caixa_e_tampa_fica_reta() {
    let p = lisa(3.0, 2.0);
    let sem = lisa(0.0, 2.0);
    // a borda de cima da caixa e a de baixo da tampa não perdem material
    // nas extremidades: as alturas e larguras externas continuam iguais
    for part in [Part::Base, Part::Lid] {
        let (a0, a1) = solido(&sem, part).bounds();
        let (b0, b1) = solido(&p, part).bounds();
        assert!(
            (a0 - b0).length() < 0.01 && (a1 - b1).length() < 0.01,
            "{part:?}"
        );
    }
    // e a tampa arredondada em cima perde volume
    assert!(solido(&p, Part::Lid).volume() < solido(&sem, Part::Lid).volume() - 0.5);
}

#[test]
fn chanfro_tambem_funciona_no_fundo() {
    let mut p = lisa(3.0, 2.0);
    let arred = solido(&p, Part::Base).volume();
    p.edge_chamfer = true;
    let cham = solido(&p, Part::Base).volume();
    let reta = solido(&lisa(0.0, 2.0), Part::Base).volume();
    assert!(cham < reta - 1.0 && (cham - arred).abs() > 0.1);
}
