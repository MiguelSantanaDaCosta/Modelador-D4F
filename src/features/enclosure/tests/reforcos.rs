//! Testes: reforcos.

use super::*;
use crate::sketch::Sketches;
use crate::solid::{BuildOpts, Solid, build};
use manifold3d::Manifold;

fn placa(w: f32, d: f32) -> Vec<PlacedMold> {
    vec![PlacedMold::new(crate::mold::custom_component(
        "Placa",
        Vec3::new(w, 12.0, d),
    ))]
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

fn com_reforco() -> EncParams {
    let mut p = EncParams {
        gap: 10.0,
        corner_posts: false,
        ..EncParams::default()
    };
    p.braces.on = true;
    p
}

#[test]
fn reforcos_somam_quatro_triangulos() {
    let ms = placa(50.0, 30.0);
    let mut sem = com_reforco();
    sem.braces.on = false;
    let com = com_reforco();
    let ganho = solido(&ms, &com, Part::Base).volume() - solido(&ms, &sem, Part::Base).volume();
    let l = layout(&ms, &com).unwrap();
    let cantos = brace_corners(&ms, &l, &com);
    assert_eq!(cantos.len(), 4);
    let esperado: f32 = cantos.iter().map(|c| 0.5 * c.4 * c.4 * c.5).sum();
    assert!(
        (ganho - esperado).abs() < 0.12 * esperado,
        "{ganho} vs {esperado}"
    );
}

#[test]
fn tamanho_e_reduzido_para_nao_tocar_o_componente() {
    // folga pequena: o canto da placa fica a ~2 mm da parede
    let ms = placa(50.0, 30.0);
    let mut p = com_reforco();
    p.gap = 2.0;
    p.braces.size = 20.0;
    let l = layout(&ms, &p).unwrap();
    let cantos = brace_corners(&ms, &l, &p);
    for c in &cantos {
        assert!(c.4 < 20.0, "cateto {} deveria ser reduzido", c.4);
    }
    let base = manifold(&solido(&ms, &p, Part::Base));
    let board = Manifold::cube(50.0, 12.0, 30.0, false);
    assert!(
        base.intersection(&board).volume().abs() < 0.01,
        "reforço invade a placa"
    );
}

#[test]
fn altura_respeita_a_borda_da_tampa() {
    let ms = placa(50.0, 30.0);
    let mut p = com_reforco();
    p.braces.height = 500.0;
    let l = layout(&ms, &p).unwrap();
    for c in brace_corners(&ms, &l, &p) {
        let topo = l.cav_min.y + c.5;
        assert!(
            topo <= l.cav_max.y - p.lip_h,
            "topo {topo} bate no lábio da tampa"
        );
    }
    let base = manifold(&solido(&ms, &p, Part::Base));
    let lid = manifold(&solido(&ms, &p, Part::Lid));
    assert!(base.intersection(&lid).volume().abs() < 0.01);
}

#[test]
fn canto_tomado_pelo_componente_fica_sem_reforco() {
    // componente encostado num canto da cavidade
    let mut ms = placa(50.0, 30.0);
    let mut vizinho = PlacedMold::new(crate::mold::custom_component(
        "Vizinho",
        Vec3::new(10.0, 12.0, 10.0),
    ));
    vizinho.pos = Vec3::new(-6.0, 0.0, 0.0);
    ms.push(vizinho);
    let p = com_reforco();
    let l = layout(&ms, &p).unwrap();
    // um canto encostado deixa de receber reforço ou recebe cateto mínimo
    let cantos = brace_corners(&ms, &l, &p);
    assert!(cantos.len() <= 4);
    for c in &cantos {
        assert!(c.4 >= 2.0);
    }
    let base = manifold(&solido(&ms, &p, Part::Base));
    for m in &ms {
        let (lo, hi) = m.body_box();
        let cube = Manifold::cube(
            (hi.x - lo.x) as f64,
            (hi.y - lo.y) as f64,
            (hi.z - lo.z) as f64,
            false,
        )
        .translate(lo.x as f64, lo.y as f64, lo.z as f64);
        assert!(
            base.intersection(&cube).volume().abs() < 0.01,
            "{}",
            m.comp.name
        );
    }
}

#[test]
fn projetos_antigos_sem_reforcos_abrem() {
    let mut v = serde_json::to_value(EncParams::default()).unwrap();
    v.as_object_mut().unwrap().remove("braces");
    let p: EncParams = serde_json::from_value(v).unwrap();
    assert!(!p.braces.on);
}
