//! Edição não destrutiva de objetos 3D: a malha original fica guardada e uma
//! lista de operações (furos pela face, cortes por plano) é reaplicada com o
//! Manifold. As operações vivem no espaço local do objeto, então acompanham
//! os movimentos, giros e a escala dele.

use crate::mold::MeshData;
use crate::sketch::{Geometry, Op, Shape};
use glam::{Vec2, Vec3};
use manifold3d::{CrossSection, Manifold};
use serde::{Deserialize, Serialize};

/// Profundidade usada para furos passantes (mm).
const THROUGH: f32 = 5000.0;
/// Quanto a ferramenta sobra para fora da face, para o corte ser limpo (mm).
const MARGIN: f32 = 1.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ObjOp {
    /// Furo, fenda ou saída de porta: perfil 2D extrudado para dentro da face.
    Hole {
        name: String,
        /// Perfil centrado na origem, em mm do mundo.
        geom: Geometry,
        /// Ponto da face (espaço local) e normal externa (espaço local).
        origin: Vec3,
        normal: Vec3,
        /// Mm do mundo por unidade local (compensa a escala do objeto).
        k: f32,
        /// Profundidade em mm; zero ou menos = passante.
        depth: f32,
        /// Deslocamento do perfil sobre a face (mm do mundo).
        shift: Vec2,
    },
    /// Remove o lado do plano para o qual a normal aponta.
    Plane {
        name: String,
        origin: Vec3,
        normal: Vec3,
    },
}

impl ObjOp {
    pub fn name(&self) -> &str {
        match self {
            ObjOp::Hole { name, .. } | ObjOp::Plane { name, .. } => name,
        }
    }
}

/// Base ortonormal (u, v, n) com u × v = n, sem espelhar. Para faces
/// verticais u é horizontal; nas faces de cima/baixo u é o eixo X.
pub fn frame(normal: Vec3) -> (Vec3, Vec3, Vec3) {
    let n = normal.normalize_or_zero();
    let up = if n.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let u = up.cross(n).normalize_or_zero();
    let u = if n.y.abs() > 0.99 {
        Vec3::X * n.y.signum()
    } else {
        u
    };
    let v = n.cross(u);
    (u, v, n)
}

fn to_manifold(m: &MeshData) -> Result<Manifold, String> {
    let v: Vec<f32> = m.verts.iter().flat_map(|v| v.to_array()).collect();
    let i: Vec<u32> = m.tris.iter().flatten().copied().collect();
    Manifold::from_mesh_f32(&v, 3, &i)
        .map_err(|_| "a malha não é um sólido fechado; não dá para editar".to_string())
}

fn hole_tool(
    geom: &Geometry,
    origin: Vec3,
    normal: Vec3,
    k: f32,
    depth: f32,
    shift: Vec2,
) -> Option<Manifold> {
    let pts: Vec<[f64; 2]> = Shape::new(geom.clone(), Op::Cut)
        .outline()
        .iter()
        .map(|p| [p.x as f64, p.y as f64])
        .collect();
    if pts.len() < 3 {
        return None;
    }
    let d = if depth <= 0.0 { THROUGH } else { depth };
    let tool = CrossSection::from_polygons(&[pts])
        .extrude((d + MARGIN) as f64)
        .translate(0.0, 0.0, -d as f64);
    let (u, v, n) = frame(normal);
    let o = origin + (u * shift.x + v * shift.y) * k;
    let (u, v, n) = (u * k, v * k, n * k);
    let m = [u.x, u.y, u.z, v.x, v.y, v.z, n.x, n.y, n.z, o.x, o.y, o.z].map(|x| x as f64);
    Some(tool.transform(&m))
}

/// Aplica as operações, em ordem, à malha original.
pub fn apply(base: &MeshData, ops: &[ObjOp]) -> Result<MeshData, String> {
    if ops.is_empty() {
        return Ok(base.clone());
    }
    let mut m = to_manifold(base)?;
    for op in ops {
        m = match op {
            ObjOp::Hole {
                geom,
                origin,
                normal,
                k,
                depth,
                shift,
                ..
            } => match hole_tool(geom, *origin, *normal, *k, *depth, *shift) {
                Some(t) => m.difference(&t),
                None => m,
            },
            ObjOp::Plane { origin, normal, .. } => {
                let n = normal.normalize_or_zero();
                m.trim_by_plane((-n).to_array().map(|x| x as f64), -(n.dot(*origin)) as f64)
            }
        };
    }
    if m.is_empty() {
        return Err("a operação removeria o objeto inteiro".into());
    }
    let (props, n_props, idx) = m.to_mesh_f32();
    Ok(MeshData {
        verts: props
            .chunks(n_props)
            .map(|c| Vec3::new(c[0], c[1], c[2]))
            .collect(),
        tris: idx.chunks(3).map(|t| [t[0], t[1], t[2]]).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{Object3D, parse_obj, recenter};

    const CUBO: &str = "v 0 0 0\nv 10 0 0\nv 10 0 10\nv 0 0 10\nv 0 10 0\nv 10 10 0\nv 10 10 10\nv 0 10 10\n\
        f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n";

    fn cubo() -> Object3D {
        let mut m = parse_obj(CUBO).unwrap();
        recenter(&mut m);
        Object3D::new(1, "cubo", "cubo.obj", m)
    }

    fn furo(origin: Vec3, normal: Vec3, d: f32, depth: f32, k: f32) -> ObjOp {
        ObjOp::Hole {
            name: "furo".into(),
            geom: Geometry::Circle {
                center: Vec2::ZERO,
                radius: d / 2.0,
            },
            origin,
            normal,
            k,
            depth,
            shift: Vec2::ZERO,
        }
    }

    fn vol(o: &Object3D) -> f32 {
        o.to_solid().unwrap().volume().abs()
    }

    #[test]
    fn base_ortonormal_sem_espelhar() {
        for n in [
            Vec3::X,
            -Vec3::X,
            Vec3::Y,
            -Vec3::Y,
            Vec3::Z,
            -Vec3::Z,
            Vec3::new(1.0, 2.0, -3.0),
        ] {
            let (u, v, w) = frame(n);
            assert!(u.dot(v).abs() < 1e-5 && u.dot(w).abs() < 1e-5 && v.dot(w).abs() < 1e-5);
            assert!((u.length() - 1.0).abs() < 1e-5 && (v.length() - 1.0).abs() < 1e-5);
            assert!(u.cross(v).dot(w) > 0.99, "{n:?}");
        }
    }

    #[test]
    fn furo_passante_tira_o_volume_do_cilindro() {
        let mut o = cubo();
        o.ops
            .push(furo(Vec3::new(0.0, 10.0, 0.0), Vec3::Y, 4.0, 0.0, 1.0));
        o.rebuild().unwrap();
        let esperado = 1000.0 - std::f32::consts::PI * 4.0 * 10.0;
        assert!(
            (vol(&o) - esperado).abs() < 2.0,
            "{} vs {esperado}",
            vol(&o)
        );
    }

    #[test]
    fn furo_cego_respeita_a_profundidade_e_a_lateral() {
        let mut o = cubo();
        o.ops
            .push(furo(Vec3::new(5.0, 5.0, 0.0), Vec3::X, 4.0, 3.0, 1.0));
        o.rebuild().unwrap();
        let esperado = 1000.0 - std::f32::consts::PI * 4.0 * 3.0;
        assert!(
            (vol(&o) - esperado).abs() < 1.5,
            "{} vs {esperado}",
            vol(&o)
        );
    }

    #[test]
    fn corte_por_plano_remove_o_lado_da_normal() {
        let mut o = cubo();
        o.ops.push(ObjOp::Plane {
            name: "p".into(),
            origin: Vec3::new(0.0, 4.0, 0.0),
            normal: Vec3::Y,
        });
        o.rebuild().unwrap();
        assert!((vol(&o) - 400.0).abs() < 0.5, "{}", vol(&o));
        let (lo, hi) = o.bounds().unwrap();
        assert!((hi.y - 4.0).abs() < 1e-3 && lo.y.abs() < 1e-3);
    }

    #[test]
    fn escala_do_objeto_nao_muda_o_tamanho_do_furo_no_mundo() {
        let mut o = cubo();
        o.scale = Vec3::splat(2.0); // cubo de 20 mm
        // origem local no topo (y=10); k = 1/2 mm local por mm do mundo
        o.ops
            .push(furo(Vec3::new(0.0, 10.0, 0.0), Vec3::Y, 4.0, 0.0, 0.5));
        o.rebuild().unwrap();
        let esperado = 8000.0 - std::f32::consts::PI * 4.0 * 20.0;
        assert!(
            (vol(&o) - esperado).abs() < 6.0,
            "{} vs {esperado}",
            vol(&o)
        );
    }

    #[test]
    fn operacoes_na_ordem_e_remover_volta_ao_original() {
        let mut o = cubo();
        o.ops
            .push(furo(Vec3::new(0.0, 10.0, 0.0), Vec3::Y, 4.0, 0.0, 1.0));
        o.ops.push(ObjOp::Plane {
            name: "p".into(),
            origin: Vec3::new(0.0, 5.0, 0.0),
            normal: Vec3::Y,
        });
        o.rebuild().unwrap();
        let esperado = 500.0 - std::f32::consts::PI * 4.0 * 5.0;
        assert!(
            (vol(&o) - esperado).abs() < 1.5,
            "{} vs {esperado}",
            vol(&o)
        );
        o.ops.clear();
        o.rebuild().unwrap();
        assert!((vol(&o) - 1000.0).abs() < 0.5);
    }

    #[test]
    fn corte_que_apaga_tudo_falha_e_mantem_a_malha() {
        let mut o = cubo();
        o.ops.push(ObjOp::Plane {
            name: "p".into(),
            origin: Vec3::new(0.0, -1.0, 0.0),
            normal: Vec3::Y,
        });
        let antes = o.mesh.as_ref().unwrap().tris.len();
        assert!(o.rebuild().is_err());
        assert_eq!(o.mesh.as_ref().unwrap().tris.len(), antes);
    }

    #[test]
    fn malha_aberta_nao_e_editavel() {
        let aberta = MeshData {
            verts: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            tris: vec![[0, 1, 2]],
        };
        let r = apply(
            &aberta,
            &[ObjOp::Plane {
                name: "p".into(),
                origin: Vec3::ZERO,
                normal: Vec3::Y,
            }],
        );
        assert!(r.unwrap_err().contains("fechado"));
    }
}
