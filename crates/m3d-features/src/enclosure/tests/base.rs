//! Testes: base.

use super::*;
use crate::mold::{MountHole, custom_component};
use crate::sketch::Sketches;
use crate::solid::{BuildOpts, build};

fn molds() -> Vec<PlacedMold> {
    // placa 50×1.6×30 com 4 furos, a 10 mm do canto, e um conector USB voltado para -X
    let mut c = custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
    c.holes = vec![
        MountHole {
            mark: true,
            x: 3.0,
            z: 3.0,
            diameter: 3.2,
        },
        MountHole {
            mark: true,
            x: 47.0,
            z: 3.0,
            diameter: 3.2,
        },
        MountHole {
            mark: true,
            x: 3.0,
            z: 27.0,
            diameter: 3.2,
        },
        MountHole {
            mark: true,
            x: 47.0,
            z: 27.0,
            diameter: 3.2,
        },
    ];
    c.connectors.push(crate::mold::Connector {
        mark: true,
        name: "USB".into(),
        kind: crate::ports::PortKind::Auto,
        face: crate::mold::Face::NegX,
        min: Vec3::new(-1.0, 1.6, 10.0),
        max: Vec3::new(5.0, 4.6, 18.0),
    });
    let mut m = PlacedMold::new(c);
    m.pos = Vec3::new(10.0, 5.0, 10.0);
    vec![m]
}

fn apply(g: Gen) -> Sketches {
    let mut sk = Sketches::default();
    for (v, s) in g.shapes {
        sk.view_mut(v).push(s);
    }
    sk
}

#[test]
fn caixa_envolve_os_componentes() {
    let ms = molds();
    let p = EncParams::default();
    let l = layout(&ms, &p).unwrap();
    let sk = apply(generate(&ms, &p, Part::Base, 0).unwrap());
    let s = build(&sk, BuildOpts::default()).expect("sólido");
    let (lo, hi) = s.bounds();
    assert!(
        (lo.x - l.out_min.x).abs() < 0.01 && (hi.x - l.out_max.x).abs() < 0.01,
        "{lo:?} {hi:?}"
    );
    assert!(
        (lo.y - l.out_min.y).abs() < 0.01 && (hi.y - l.out_max.y).abs() < 0.01,
        "{lo:?} {hi:?}"
    );
    assert!((lo.z - l.out_min.z).abs() < 0.01 && (hi.z - l.out_max.z).abs() < 0.01);
    // oco: bem menos volume que o bloco cheio
    let cheio = (hi.x - lo.x) * (hi.y - lo.y) * (hi.z - lo.z);
    assert!(s.volume() < 0.45 * cheio, "{} vs {cheio}", s.volume());
    // a placa (molde) cabe dentro da cavidade
    let (blo, bhi) = ms[0].body_box();
    assert!(
        blo.x > l.cav_min.x && bhi.x < l.cav_max.x && blo.y > l.cav_min.y && bhi.y < l.cav_max.y
    );
}

#[test]
fn parede_tem_o_recorte_do_conector() {
    let ms = molds();
    let mut p = EncParams::default();
    let com = build(
        &apply(generate(&ms, &p, Part::Base, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .volume();
    p.cutouts = false;
    let sem = build(
        &apply(generate(&ms, &p, Part::Base, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .volume();
    // o recorte remove material da parede de -X (≈ 8,4 × 3,4 × 2 mm)
    assert!(
        sem - com > 30.0 && sem - com < 80.0,
        "diferença {}",
        sem - com
    );
}

fn volume_base(ms: &[PlacedMold], p: &EncParams) -> f32 {
    build(
        &apply(generate(ms, p, Part::Base, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .volume()
}

fn volume_lid(ms: &[PlacedMold], p: &EncParams) -> f32 {
    build(
        &apply(generate(ms, p, Part::Lid, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .volume()
}

#[test]
fn arestas_arredondadas_ou_chanfradas_tiram_volume_e_mantem_as_medidas() {
    let ms = molds();
    let reta = EncParams::default();
    let v0 = volume_base(&ms, &reta);
    let (lo0, hi0) = build(
        &apply(generate(&ms, &reta, Part::Base, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .bounds();
    let mut arred = reta.clone();
    arred.edge_r = 1.5;
    let v1 = volume_base(&ms, &arred);
    let mut cham = arred.clone();
    cham.edge_chamfer = true;
    let v2 = volume_base(&ms, &cham);
    assert!(v1 < v0 - 1.0, "arredondado {v1} < reto {v0}");
    assert!(v2 < v0 - 1.0, "chanfrado {v2} < reto {v0}");
    assert!((v1 - v2).abs() > 0.05, "chanfro difere do arredondado");
    let (lo1, hi1) = build(
        &apply(generate(&ms, &arred, Part::Base, 0).unwrap()),
        BuildOpts::default(),
    )
    .unwrap()
    .bounds();
    assert!((lo0 - lo1).length() < 0.01 && (hi0 - hi1).length() < 0.01);
    assert!(volume_lid(&ms, &arred) < volume_lid(&ms, &reta) - 0.5);
}

#[test]
fn raio_de_aresta_maior_que_a_parede_e_limitado() {
    let ms = molds();
    let mut p = EncParams {
        edge_r: 50.0,
        ..Default::default()
    };
    let l = layout(&ms, &p).unwrap();
    let (rb, rt) = edge_radii(&p, &l);
    assert!(
        rb <= bottom_edge_limit(p.wall, p.floor) + 1e-4,
        "fundo {rb}"
    );
    assert!(rt <= p.lid - 0.8 + 1e-4, "topo da tampa {rt}");
    assert!(volume_base(&ms, &p) > 1000.0, "ainda gera uma caixa");
    p.edge_r = 0.0;
    assert_eq!(edge_radii(&p, &l), (0.0, 0.0));
}

#[test]
fn conector_desmarcado_nao_gera_recorte() {
    let mut ms = molds();
    let p = EncParams::default();
    let marcado = volume_base(&ms, &p);
    ms[0].comp.set_marks(crate::mold::MarkGroup::Ports, false);
    assert_eq!(ms[0].comp.mark_count(crate::mold::MarkGroup::Ports), (0, 1));
    let desmarcado = volume_base(&ms, &p);
    assert!(
        desmarcado - marcado > 30.0,
        "sem a marca a parede fica inteira: {marcado} vs {desmarcado}"
    );
    ms[0].comp.set_marks(crate::mold::MarkGroup::Ports, true);
    assert!((volume_base(&ms, &p) - marcado).abs() < 1e-3);
}

#[test]
fn parafusos_desmarcados_trocam_suportes_por_nervuras() {
    let mut ms = molds();
    let p = EncParams::default();
    let marcado = volume_base(&ms, &p);
    ms[0].comp.set_marks(crate::mold::MarkGroup::Screws, false);
    let desmarcado = volume_base(&ms, &p);
    assert!(
        (marcado - desmarcado).abs() > 1.0,
        "mudou de suportes para nervuras: {marcado} vs {desmarcado}"
    );
}

#[test]
fn placa_no_fundo_ganha_furos_piloto_no_piso() {
    let mut ms = molds();
    let p = EncParams {
        standoff_h: 0.0, // placa encostada no fundo
        ..EncParams::default()
    };
    let l = layout(&ms, &p).unwrap();
    assert!(ms[0].body_box().0.y - l.cav_min.y < 0.6);
    let marcado = volume_base(&ms, &p);
    ms[0].comp.set_marks(crate::mold::MarkGroup::Screws, false);
    let desmarcado = volume_base(&ms, &p);
    assert!(
        desmarcado - marcado > 1.0,
        "quatro furos piloto removem material: {marcado} vs {desmarcado}"
    );
}

#[test]
fn recorte_automatico_usa_a_medida_real_e_o_perfil_do_conector() {
    let mut ms = molds();
    // micro-USB de 12 mm de largura real (nominal seria 7 mm)
    ms[0].comp.connectors[0].name = "micro-USB".into();
    ms[0].comp.connectors[0].max = Vec3::new(5.0, 4.6, 22.0);
    let p = EncParams::default();
    let g = generate(&ms, &p, Part::Base, 0).unwrap();
    let (view, cut) = g
        .shapes
        .iter()
        .find(|(v, s)| *v == ViewKind::Right && s.op == Op::Cut)
        .expect("recorte na parede -X");
    assert_eq!(*view, ViewKind::Right);
    assert!(
        matches!(cut.geom, Geometry::Poly { .. }),
        "micro-USB deveria usar o perfil trapezoidal"
    );
    let pts = Shape::new(cut.geom.clone(), Op::Cut).outline();
    let lo = pts.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p));
    let hi = pts.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p));
    assert!(
        ((hi.x - lo.x) - (12.0 + 2.0 * p.cutout_margin)).abs() < 1e-3,
        "largura real com margem: {}",
        hi.x - lo.x
    );
}

#[test]
fn tela_voltada_para_cima_abre_janela_na_tampa() {
    let mut c = custom_component("OLED", Vec3::new(30.0, 8.0, 20.0));
    c.connectors.push(crate::mold::Connector {
        mark: true,
        name: "Janela do display".into(),
        kind: crate::ports::PortKind::Auto,
        face: crate::mold::Face::PosY,
        min: Vec3::new(5.0, 7.0, 4.0),
        max: Vec3::new(25.0, 9.0, 16.0),
    });
    let mut m = PlacedMold::new(c);
    m.pos = Vec3::new(10.0, 3.0, 10.0);
    let ms = vec![m];
    let p = EncParams::default();
    let l = layout(&ms, &p).unwrap();

    let lid = generate(&ms, &p, Part::Lid, 0).unwrap();
    let janela = lid
        .shapes
        .iter()
        .find(|(v, s)| {
            *v == ViewKind::Top
                && s.op == Op::Cut
                && matches!(&s.geom, Geometry::Rect { corner, .. } if corner.size >= 0.8)
                && s.span.is_some_and(|(a, _)| a > l.cav_max.y - 1.0)
        })
        .expect("janela na face de cima da tampa");
    let (clo, chi) = ms[0].world_box(ms[0].comp.connectors[0].min, ms[0].comp.connectors[0].max);
    let (a, b) = view_rect(ViewKind::Top, clo, chi);
    let center = (a + b) / 2.0;
    let janela_center = match &janela.1.geom {
        Geometry::Rect { min, max, .. } => (*min + *max) / 2.0,
        _ => panic!("janela deveria ser retângulo arredondado"),
    };
    assert!(
        (janela_center.x - center.x).abs() < 1e-3 && (janela_center.y - center.y).abs() < 1e-3,
        "janela {janela_center:?} x conector {center:?}"
    );

    // a caixa não recebe esse corte: a janela é só na tampa
    let base = generate(&ms, &p, Part::Base, 0).unwrap();
    assert!(
        !base.shapes.iter().any(|(v, s)| {
            *v == ViewKind::Top
                && s.op == Op::Cut
                && matches!(&s.geom, Geometry::Rect { corner, .. } if corner.size >= 0.8)
                && s.span.is_some_and(|(a, _)| a > l.cav_max.y - 1.0)
        }),
        "a tampa é a única peça que deve abrir a janela"
    );
}

#[test]
fn suportes_e_postes_aparecem_como_uniao() {
    let ms = molds();
    let p = EncParams::default();
    let g = generate(&ms, &p, Part::Base, 0).unwrap();
    let joins = g.shapes.iter().filter(|(_, s)| s.op == Op::Join).count();
    assert_eq!(joins, 4 + 4, "4 postes de canto + 4 suportes da placa");
    assert!(g.shapes.iter().all(|(_, s)| s.auto));
}

#[test]
fn tampa_tem_borda_e_furos() {
    let ms = molds();
    let p = EncParams::default();
    let l = layout(&ms, &p).unwrap();
    let sk = apply(generate(&ms, &p, Part::Lid, 0).unwrap());
    let s = build(&sk, BuildOpts::default()).expect("sólido da tampa");
    let (lo, hi) = s.bounds();
    assert!((hi.y - (l.cav_max.y + p.lid)).abs() < 0.01, "topo {}", hi.y);
    assert!(
        (lo.y - (l.cav_max.y - p.lip_h)).abs() < 0.01,
        "base da borda {}",
        lo.y
    );
    assert!(s.volume() > 0.0);
}

#[test]
fn encaixes_geram_formas_nas_duas_pecas() {
    let ms = molds();
    for kind in [SnapKind::Bump, SnapKind::Hook] {
        let p = EncParams {
            snap: kind,
            snap_per_side: 2,
            ..EncParams::default()
        };
        let base = generate(&ms, &p, Part::Base, 0).unwrap();
        let lid = generate(&ms, &p, Part::Lid, 0).unwrap();
        let sem = EncParams::default();
        let base0 = generate(&ms, &sem, Part::Base, 0).unwrap();
        let lid0 = generate(&ms, &sem, Part::Lid, 0).unwrap();
        assert_eq!(base.shapes.len() - base0.shapes.len(), 4, "rebaixos");
        let extra = lid.shapes.len() - lid0.shapes.len();
        assert_eq!(extra, if kind == SnapKind::Hook { 4 * 3 } else { 4 });
        assert!(build(&apply(lid), BuildOpts::default()).is_some());
        assert!(build(&apply(base), BuildOpts::default()).is_some());
    }
}

#[test]
fn ressalto_adiciona_na_tampa_e_rebaixo_remove_na_caixa() {
    let ms = molds();
    let sem = EncParams::default();
    let com = EncParams {
        snap: SnapKind::Bump,
        ..EncParams::default()
    };
    let vol = |p: &EncParams, part| {
        build(
            &apply(generate(&ms, p, part, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume()
    };
    // 2 ressaltos de 8 × 1,4 mm saindo 0,5 mm da borda (0,3 mm embutido na borda)
    let d_lid = vol(&com, Part::Lid) - vol(&sem, Part::Lid);
    assert!(
        (d_lid - 2.0 * 8.0 * 1.4 * 0.5).abs() < 0.8,
        "tampa +{d_lid}"
    );
    // 2 rebaixos de 8,6 × 2,2 mm, 0,9 mm fundo na parede
    let d_base = vol(&sem, Part::Base) - vol(&com, Part::Base);
    assert!(
        (d_base - 2.0 * 8.6 * 2.2 * 0.9).abs() < 2.0,
        "caixa -{d_base}"
    );
}

#[test]
fn gancho_corta_fendas_que_removem_material_da_borda() {
    let ms = molds();
    let bump = EncParams {
        snap: SnapKind::Bump,
        ..EncParams::default()
    };
    let hook = EncParams {
        snap: SnapKind::Hook,
        ..EncParams::default()
    };
    let vol = |p: &EncParams| {
        build(
            &apply(generate(&ms, p, Part::Lid, 0).unwrap()),
            BuildOpts::default(),
        )
        .unwrap()
        .volume()
    };
    // as fendas (2 por gancho, 0,8 mm de largura) tiram material da borda
    assert!(
        vol(&hook) < vol(&bump) - 3.0,
        "gancho {} vs ressalto {}",
        vol(&hook),
        vol(&bump)
    );
}

#[test]
fn sem_componentes_da_erro() {
    assert!(generate(&[], &EncParams::default(), Part::Base, 0).is_err());
}

#[test]
fn diametros_de_furo_por_modo() {
    assert_eq!(hole_diameter(ScrewMode::SelfTap, 3.0), 2.4);
    assert_eq!(hole_diameter(ScrewMode::Clearance, 3.0), 3.4);
    assert_eq!(hole_diameter(ScrewMode::Insert, 3.0), 4.0);
}

#[test]
fn recursos_avulsos() {
    let fp = FeatureParams {
        screw_d: 3.0,
        mode: ScrewMode::SelfTap,
        post_wall: 1.6,
        post_h: 6.0,
        pilot_depth: 5.0,
        base_y: 0.0,
        near: 10.0,
    };
    let post = place_feature(
        ViewKind::Top,
        Vec2::new(5.0, -5.0),
        Feature::ScrewPost,
        &fp,
        7,
    )
    .unwrap();
    assert_eq!(post.len(), 2);
    assert!(post.iter().all(|s| s.group == 7));
    assert!(place_feature(ViewKind::Front, Vec2::ZERO, Feature::ScrewPost, &fp, 1).is_ok());
    let cb = place_feature(
        ViewKind::Front,
        Vec2::ZERO,
        Feature::ScrewHoleCounterbore,
        &fp,
        1,
    )
    .unwrap();
    assert_eq!(cb.len(), 2);
}
