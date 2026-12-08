//! Testes: postes.

use super::*;
use crate::sketch::Sketches;
use crate::solid::{BuildOpts, build};

#[test]
fn postes_de_canto_acrescentam_volume() {
    let mut c = crate::mold::custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
    c.holes = vec![];
    let mut m = PlacedMold::new(c);
    m.pos = Vec3::new(0.0, 5.0, 0.0);
    let ms = vec![m];
    let vol = |p: &EncParams| {
        let g = generate(&ms, p, Part::Base, 0).unwrap();
        let mut sk = Sketches::default();
        for (v, s) in g.shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap().volume()
    };
    let sem = vol(&EncParams {
        corner_posts: false,
        standoffs: false,
        ..EncParams::default()
    });
    let com = vol(&EncParams {
        corner_posts: true,
        standoffs: false,
        ..EncParams::default()
    });
    let p = EncParams::default();
    let l = layout(&ms, &p).unwrap();
    let pilot = hole_diameter(p.screw_mode, p.screw_d);
    let post_d = pilot.max(p.screw_d) + 2.0 * p.post_wall;
    let h = l.cav_max.y - l.cav_min.y;
    // 4 postes cheios menos o furo piloto, descontando o que já é parede/canto arredondado
    let esperado = 4.0
        * (std::f32::consts::PI * (post_d / 2.0).powi(2) * h
            - std::f32::consts::PI * (pilot / 2.0).powi(2) * p.pilot_depth);
    eprintln!("sem {sem} com {com} esperado≈{esperado} (post_d {post_d}, h {h})");
    assert!(
        com - sem > 0.5 * esperado,
        "postes não aparecem: +{}",
        com - sem
    );
}

#[test]
fn suportes_da_placa_acrescentam_volume() {
    use crate::mold::MountHole;
    let mut c = crate::mold::custom_component("Placa", Vec3::new(50.0, 1.6, 30.0));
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
    let mut m = PlacedMold::new(c);
    m.pos = Vec3::new(0.0, 5.0, 0.0);
    let ms = vec![m];
    let vol = |standoffs| {
        let p = EncParams {
            corner_posts: false,
            standoffs,
            ..EncParams::default()
        };
        let g = generate(&ms, &p, Part::Base, 0).unwrap();
        let mut sk = Sketches::default();
        for (v, s) in g.shapes {
            sk.view_mut(v).push(s);
        }
        build(&sk, BuildOpts::default()).unwrap().volume()
    };
    let (sem, com) = (vol(false), vol(true));
    // 4 suportes: Ø = 2,4 piloto + 2×1,6 = 5,6 (mín. 5), altura 3 mm até a placa, furo piloto de 3 mm
    let esperado = 4.0
        * (std::f32::consts::PI * (5.6f32 / 2.0).powi(2) * 3.0
            - std::f32::consts::PI * (2.4f32 / 2.0).powi(2) * 3.0);
    assert!(
        (com - sem - esperado).abs() < 0.25 * esperado,
        "+{} esperado≈{esperado}",
        com - sem
    );
}

#[test]
fn montagem_sem_interferencia_e_malhas_fechadas() {
    use manifold3d::Manifold;
    let c = crate::mold::custom_component("Placa", Vec3::new(50.0, 12.0, 30.0));
    let molds = vec![PlacedMold::new(c)];
    for snap in [SnapKind::None, SnapKind::Bump, SnapKind::Hook] {
        let p = EncParams {
            snap,
            ..Default::default()
        };
        let make = |part| {
            let generated = generate(&molds, &p, part, 0).unwrap();
            let mut sk = Sketches::default();
            for (v, s) in generated.shapes {
                sk.view_mut(v).push(s);
            }
            let solid = build(&sk, BuildOpts::default()).unwrap();
            let vertices: Vec<f32> = solid.verts.iter().flat_map(|v| v.to_array()).collect();
            let indices: Vec<u32> = solid.tris.iter().flatten().copied().collect();
            // O importador Manifold rejeita malhas abertas e orientações inconsistentes.
            Manifold::from_mesh_f32(&vertices, 3, &indices).unwrap()
        };
        let base = make(Part::Base);
        let lid = make(Part::Lid);
        assert!(
            base.intersection(&lid).volume().abs() < 0.01,
            "Interferência na tampa: {snap:?}"
        );
        let board = Manifold::cube(50.0, 12.0, 30.0, false);
        assert!(
            base.intersection(&board).volume().abs() < 0.01,
            "Postes invadem a placa: {snap:?}"
        );
        assert!(
            lid.intersection(&board).volume().abs() < 0.01,
            "Tampa invade a placa: {snap:?}"
        );
    }
}
