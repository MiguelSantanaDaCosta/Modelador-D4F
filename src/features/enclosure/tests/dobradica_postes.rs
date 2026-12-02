//! Testes: dobradica postes.

use super::*;

#[test]
fn com_dobradica_os_postes_de_tras_saem_e_os_da_frente_ficam() {
    let ms = vec![PlacedMold::new(crate::mold::custom_component(
        "Placa",
        Vec3::new(60.0, 12.0, 45.0),
    ))];
    // folga grande: sobra espaço livre atrás da placa para o parafuso livre
    let mut p = EncParams {
        gap: 20.0,
        ..EncParams::default()
    };
    let l = layout(&ms, &p).unwrap();
    let post_d = post_diameter(&p);
    assert_eq!(screw_points(&ms, &l, &p, post_d).len(), 4);
    p.hinge.on = true;
    let pts = screw_points(&ms, &l, &p, post_d);
    assert_eq!(pts.len(), 2, "só os dois da frente");
    assert!(
        pts.iter()
            .all(|(_, z)| *z < (l.cav_min.z + l.cav_max.z) / 2.0)
    );
    // um parafuso livre perto da parede de trás também é dispensado
    p.lid_screws = vec![[30.0, l.cav_max.z - 3.0], [30.0, l.cav_max.z - 15.0]];
    let pts = screw_points(&ms, &l, &p, post_d);
    assert_eq!(pts.len(), 3, "o livre a 15 mm de trás fica, o a 3 mm sai");
}
