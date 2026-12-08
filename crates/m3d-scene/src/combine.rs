//! Caixa × objetos importados: sobreposição (volume, área e perímetro) e a
//! combinação escolhida por objeto — manter, cortar um com o outro ou fundir.

use crate::solid::{Solid, solid_from_manifold};
use glam::Vec3;
use manifold3d::Manifold;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Sobreposição abaixo disto (mm³) conta como "só encostando".
const TOUCH_VOLUME: f32 = 0.01;

/// O que fazer quando o objeto e a caixa se sobrepõem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoxMode {
    /// Cada um segue com sua forma.
    #[default]
    Keep,
    /// A caixa fura o objeto (o objeto perde a parte que está dentro da caixa).
    CutObject,
    /// O objeto fura a caixa (a caixa perde a parte onde o objeto está).
    CutBox,
    /// Os dois viram uma peça só.
    Fuse,
}

impl BoxMode {
    pub const ALL: [BoxMode; 4] = [
        BoxMode::Keep,
        BoxMode::CutObject,
        BoxMode::CutBox,
        BoxMode::Fuse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BoxMode::Keep => "Manter separados",
            BoxMode::CutObject => "Caixa fura o objeto",
            BoxMode::CutBox => "Objeto fura a caixa",
            BoxMode::Fuse => "Fundir",
        }
    }
}

/// Região em que objeto e caixa ocupam o mesmo lugar.
#[derive(Clone, Copy, Debug)]
pub struct Overlap {
    /// Volume comum (mm³).
    pub volume: f32,
    /// Área da sombra da região vista de cima (mm²).
    pub area: f32,
    /// Perímetro dessa sombra (mm).
    pub perimeter: f32,
    /// Medidas da região (X, Y, Z).
    pub size: Vec3,
}

#[derive(Default)]
pub struct Combined {
    /// Caixa como deve aparecer (deslocada e/ou combinada); `None` = a original.
    pub box_shown: Option<Solid>,
    /// Objetos cortados pela caixa, já no mundo.
    pub cut_objects: HashMap<u32, Solid>,
    /// Objetos fundidos à caixa (não aparecem à parte).
    pub merged: HashSet<u32>,
    pub overlaps: HashMap<u32, Overlap>,
}

pub fn to_manifold(s: &Solid) -> Option<Manifold> {
    let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
    let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
    Manifold::from_mesh_f32(&v, 3, &i).ok()
}

/// Área e perímetro da sombra (vista de cima) de um sólido.
fn footprint(m: &Manifold) -> (f32, f32) {
    // gira Y para Z: a projeção do Manifold é sobre o plano XY
    let polys = m.rotate(90.0, 0.0, 0.0).project();
    let (mut area, mut per) = (0.0f64, 0.0f64);
    for p in &polys {
        let n = p.len();
        for k in 0..n {
            let (a, b) = (p[k], p[(k + 1) % n]);
            area += a[0] * b[1] - b[0] * a[1];
            per += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        }
    }
    ((area.abs() / 2.0) as f32, per as f32)
}

fn overlap(a: &Manifold, b: &Manifold) -> Option<Overlap> {
    let i = a.intersection(b);
    let volume = i.volume().abs() as f32;
    if volume < TOUCH_VOLUME {
        return None;
    }
    let bb = i.bounding_box()?;
    let (lo, hi) = (bb.min(), bb.max());
    let (area, perimeter) = footprint(&i);
    Some(Overlap {
        volume,
        area,
        perimeter,
        size: Vec3::new(
            (hi[0] - lo[0]) as f32,
            (hi[1] - lo[1]) as f32,
            (hi[2] - lo[2]) as f32,
        ),
    })
}

/// Calcula sobreposições e a combinação de cada objeto com a caixa deslocada
/// por `offset`. `objects` traz (id, modo, sólido no mundo).
pub fn combine(box_solid: &Solid, offset: Vec3, objects: &[(u32, BoxMode, Solid)]) -> Combined {
    let mut out = Combined::default();
    let Some(base) = to_manifold(box_solid) else {
        return out;
    };
    let base = base.translate(offset.x as f64, offset.y as f64, offset.z as f64);
    let mut shown = base.clone();
    let mut changed = offset != Vec3::ZERO;
    for (id, mode, solid) in objects {
        let Some(obj) = to_manifold(solid) else {
            continue;
        };
        let Some(ov) = overlap(&base, &obj) else {
            // sem sobreposição: fundir ainda junta as peças; os demais modos nada fazem
            if *mode == BoxMode::Fuse {
                shown = shown.union(&obj);
                out.merged.insert(*id);
                changed = true;
            }
            continue;
        };
        out.overlaps.insert(*id, ov);
        match mode {
            BoxMode::Keep => {}
            BoxMode::CutObject => {
                if let Some(s) = solid_from_manifold(&obj.difference(&base)) {
                    out.cut_objects.insert(*id, s);
                }
            }
            BoxMode::CutBox => {
                shown = shown.difference(&obj);
                changed = true;
            }
            BoxMode::Fuse => {
                shown = shown.union(&obj);
                out.merged.insert(*id);
                changed = true;
            }
        }
    }
    if changed {
        out.box_shown = solid_from_manifold(&shown);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{Object3D, parse_obj, recenter};

    fn cubo(lado: f32, pos: Vec3) -> Solid {
        let l = lado;
        let t = format!(
            "v 0 0 0\nv {l} 0 0\nv {l} 0 {l}\nv 0 0 {l}\nv 0 {l} 0\nv {l} {l} 0\nv {l} {l} {l}\nv 0 {l} {l}\n\
             f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n"
        );
        let mut m = parse_obj(&t).unwrap();
        recenter(&mut m);
        let mut o = Object3D::new(1, "c", "c.obj", m);
        o.pos = pos;
        o.to_solid().unwrap()
    }

    fn vol(s: &Solid) -> f32 {
        s.volume().abs()
    }

    // caixa 20 mm com a base em y=0, centrada em X e Z
    fn caixa() -> Solid {
        cubo(20.0, Vec3::ZERO)
    }

    #[test]
    fn sobreposicao_tem_volume_area_e_perimetro() {
        // cubo de 10 mm metade dentro da caixa em X: região 5 × 10 × 10
        let obj = cubo(10.0, Vec3::new(10.0, 0.0, 0.0));
        let c = combine(&caixa(), Vec3::ZERO, &[(7, BoxMode::Keep, obj)]);
        let o = c.overlaps[&7];
        assert!((o.volume - 500.0).abs() < 0.5, "{o:?}");
        assert!((o.area - 50.0).abs() < 0.5, "{o:?}");
        assert!((o.perimeter - 30.0).abs() < 0.5, "{o:?}");
        assert!(
            (o.size - Vec3::new(5.0, 10.0, 10.0)).length() < 0.01,
            "{o:?}"
        );
        assert!(
            c.box_shown.is_none() && c.cut_objects.is_empty(),
            "manter não muda nada"
        );
    }

    #[test]
    fn so_encostar_ou_ficar_longe_nao_conta() {
        let longe = cubo(10.0, Vec3::new(40.0, 0.0, 0.0));
        let encosta = cubo(10.0, Vec3::new(15.0, 0.0, 0.0)); // face em x = 10
        let c = combine(
            &caixa(),
            Vec3::ZERO,
            &[(1, BoxMode::CutBox, longe), (2, BoxMode::CutBox, encosta)],
        );
        assert!(c.overlaps.is_empty());
        assert!(c.box_shown.is_none());
    }

    #[test]
    fn objeto_fura_a_caixa() {
        let obj = cubo(10.0, Vec3::new(10.0, 0.0, 0.0));
        let c = combine(&caixa(), Vec3::ZERO, &[(1, BoxMode::CutBox, obj)]);
        assert!((vol(c.box_shown.as_ref().unwrap()) - 7500.0).abs() < 1.0);
        assert!(c.cut_objects.is_empty());
    }

    #[test]
    fn caixa_fura_o_objeto() {
        let obj = cubo(10.0, Vec3::new(10.0, 0.0, 0.0));
        let c = combine(&caixa(), Vec3::ZERO, &[(1, BoxMode::CutObject, obj)]);
        assert!((vol(&c.cut_objects[&1]) - 500.0).abs() < 0.5);
        assert!(c.box_shown.is_none(), "a caixa fica como está");
    }

    #[test]
    fn fundir_une_e_esconde_o_objeto() {
        let obj = cubo(10.0, Vec3::new(10.0, 0.0, 0.0));
        let c = combine(&caixa(), Vec3::ZERO, &[(1, BoxMode::Fuse, obj)]);
        assert!((vol(c.box_shown.as_ref().unwrap()) - 8500.0).abs() < 1.0);
        assert!(c.merged.contains(&1));
    }

    #[test]
    fn caixa_deslocada_passa_a_sobrepor() {
        let obj = cubo(10.0, Vec3::new(40.0, 0.0, 0.0));
        let objs = [(1, BoxMode::CutBox, obj)];
        assert!(combine(&caixa(), Vec3::ZERO, &objs).overlaps.is_empty());
        // arrastar a caixa 30 mm em X: ela passa a ocupar 20..40 e invade o cubo (35..45)
        let c = combine(&caixa(), Vec3::new(30.0, 0.0, 0.0), &objs);
        let o = c.overlaps[&1];
        assert!((o.volume - 500.0).abs() < 0.5, "{o:?}");
        let shown = c.box_shown.unwrap();
        assert!((vol(&shown) - 7500.0).abs() < 1.0);
        assert!((shown.bounds().0.x - 20.0).abs() < 1e-3, "caixa deslocada");
    }
}
