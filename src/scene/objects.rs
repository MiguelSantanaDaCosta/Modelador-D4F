//! Objetos 3D importados (STL e OBJ): malha real com posição, rotação e escala,
//! selecionável em grupo. Diferente dos moldes, que são só referência.

use crate::mold::MeshData;
use crate::solid::Solid;
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Vértices a menos de 0,0001 mm contam como o mesmo ponto.
const WELD_STEP: f32 = 1e-4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object3D {
    /// Identificador estável (não muda ao reordenar a lista).
    pub id: u32,
    pub name: String,
    /// Arquivo de origem, recarregado ao abrir o projeto.
    pub source: String,
    /// Malha editada (original + operações); é a que aparece e exporta.
    #[serde(skip)]
    pub mesh: Option<Arc<MeshData>>,
    /// Malha como veio do arquivo.
    #[serde(skip)]
    pub original: Option<Arc<MeshData>>,
    /// Edições não destrutivas, em ordem.
    #[serde(default)]
    pub ops: Vec<crate::objedit::ObjOp>,
    /// Posição do pivô (centro da base do objeto) no mundo, em mm.
    pub pos: Vec3,
    /// Rotação em graus (ordem Y, X, Z).
    pub rot: Vec3,
    pub scale: Vec3,
    pub visible: bool,
    /// O que acontece onde o objeto e a caixa se sobrepõem.
    #[serde(default)]
    pub box_mode: crate::combine::BoxMode,
    /// Se veio de um .FCStd: nome do objeto no documento e a tolerância (mm)
    /// com que a malha foi feita, para relê-la ao abrir o projeto.
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub tess_tol: f32,
}

impl Object3D {
    pub fn new(id: u32, name: &str, source: &str, mesh: MeshData) -> Self {
        Object3D {
            id,
            name: name.into(),
            source: source.into(),
            original: Some(Arc::new(mesh.clone())),
            mesh: Some(Arc::new(mesh)),
            ops: vec![],
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
            visible: true,
            box_mode: Default::default(),
            part: None,
            tess_tol: 0.0,
        }
    }

    /// Refaz a malha editada a partir da original e das operações. Se falhar,
    /// a malha atual é mantida e o erro volta para quem chamou.
    pub fn rebuild(&mut self) -> Result<(), String> {
        let base = self.original.as_ref().ok_or("objeto sem malha")?;
        let m = crate::objedit::apply(base, &self.ops)?;
        self.mesh = Some(Arc::new(m));
        Ok(())
    }

    pub fn quat(&self) -> Quat {
        Quat::from_euler(
            EulerRot::YXZ,
            self.rot.y.to_radians(),
            self.rot.x.to_radians(),
            self.rot.z.to_radians(),
        )
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quat(), self.pos)
    }

    /// Vértices no mundo.
    pub fn world_verts(&self) -> Vec<Vec3> {
        let Some(m) = &self.mesh else { return vec![] };
        let t = self.matrix();
        m.verts.iter().map(|v| t.transform_point3(*v)).collect()
    }

    /// Caixa envolvente no mundo.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let v = self.world_verts();
        if v.is_empty() {
            return None;
        }
        let lo = v.iter().fold(Vec3::splat(f32::MAX), |a, b| a.min(*b));
        let hi = v.iter().fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
        Some((lo, hi))
    }

    /// Sólido no mundo (para picking e verificações).
    pub fn to_solid(&self) -> Option<Solid> {
        let m = self.mesh.as_ref()?;
        Some(Solid {
            verts: self.world_verts(),
            tris: m.tris.clone(),
            edges: vec![],
        })
    }

    pub fn set_rot_from(&mut self, q: Quat) {
        let (y, x, z) = q.to_euler(EulerRot::YXZ);
        self.rot = Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees());
    }
}

/// Funde vértices coincidentes e descarta triângulos degenerados.
pub fn weld(verts: &[Vec3], tris: &[[u32; 3]]) -> MeshData {
    let mut map: std::collections::HashMap<(i64, i64, i64), u32> = std::collections::HashMap::new();
    let mut out_v: Vec<Vec3> = vec![];
    let key = |v: Vec3| {
        (
            (v.x / WELD_STEP).round() as i64,
            (v.y / WELD_STEP).round() as i64,
            (v.z / WELD_STEP).round() as i64,
        )
    };
    let mut remap = vec![0u32; verts.len()];
    for (i, v) in verts.iter().enumerate() {
        let k = key(*v);
        let id = *map.entry(k).or_insert_with(|| {
            out_v.push(*v);
            out_v.len() as u32 - 1
        });
        remap[i] = id;
    }
    let tris = tris
        .iter()
        .map(|t| t.map(|i| remap[i as usize]))
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .collect();
    MeshData { verts: out_v, tris }
}

/// Volume com sinal da malha (positivo quando as faces apontam para fora).
pub fn signed_volume(mesh: &MeshData) -> f32 {
    mesh.tris
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.verts[i as usize]);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// Se a malha veio com as faces viradas para dentro, inverte todas.
pub fn orient_outward(mesh: &mut MeshData) -> bool {
    if signed_volume(mesh) < 0.0 {
        mesh.tris.iter_mut().for_each(|t| t.swap(1, 2));
        true
    } else {
        false
    }
}

/// Põe o pivô no centro da base: centro em X e Z, mínimo de Y em zero.
pub fn recenter(mesh: &mut MeshData) -> Vec3 {
    if mesh.verts.is_empty() {
        return Vec3::ZERO;
    }
    let lo = mesh
        .verts
        .iter()
        .fold(Vec3::splat(f32::MAX), |a, b| a.min(*b));
    let hi = mesh
        .verts
        .iter()
        .fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
    let shift = Vec3::new((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0);
    mesh.verts.iter_mut().for_each(|v| *v -= shift);
    shift
}

/// Converte do FreeCAD (Z para cima) para o modelo (Y para cima): uma
/// rotação de 90° em X, então a orientação das faces não muda.
pub fn fc_to_model(mesh: &mut MeshData) {
    mesh.verts
        .iter_mut()
        .for_each(|v| *v = Vec3::new(v.x, v.z, -v.y));
}

/// Lê um OBJ (v, f; faces com mais de 3 vértices são triangularizadas em
/// leque; índices negativos valem). Y já é para cima no OBJ.
pub fn parse_obj(text: &str) -> Result<MeshData, String> {
    let mut verts: Vec<Vec3> = vec![];
    let mut tris: Vec<[u32; 3]> = vec![];
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("v ") {
            let c: Vec<f32> = rest
                .split_whitespace()
                .take(3)
                .filter_map(|x| x.parse().ok())
                .collect();
            if c.len() == 3 {
                // "nan" e "inf" são aceitos por f32::parse e envenenam as
                // contas e a combinação (Manifold); recusar na entrada.
                if !c.iter().all(|x| x.is_finite() && x.abs() < 1e9) {
                    return Err("OBJ com coordenada inválida (NaN, infinito ou absurda)".into());
                }
                verts.push(Vec3::new(c[0], c[1], c[2]));
            }
        } else if let Some(rest) = line.strip_prefix("f ") {
            let idx: Vec<u32> = rest
                .split_whitespace()
                .filter_map(|tok| {
                    let first = tok.split('/').next()?;
                    let n: i64 = first.parse().ok()?;
                    let i = if n < 0 { verts.len() as i64 + n } else { n - 1 };
                    (0..verts.len() as i64).contains(&i).then_some(i as u32)
                })
                .collect();
            for k in 1..idx.len().saturating_sub(1) {
                tris.push([idx[0], idx[k], idx[k + 1]]);
            }
        }
    }
    if verts.len() < 3 || tris.is_empty() {
        return Err("OBJ inválido ou vazio".into());
    }
    let mut m = weld(&verts, &tris);
    orient_outward(&mut m);
    Ok(m)
}

/// Importa um arquivo STL ou OBJ pela extensão. O resultado já vem soldado e
/// com o pivô no centro da base. STL converte Z-para-cima em Y-para-cima.
pub fn load_model(path: &str) -> Result<MeshData, String> {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut mesh = match ext.as_str() {
        "stl" => {
            let (_, m) = crate::mold::load_stl(path)?;
            let mut m = weld(&m.verts, &m.tris);
            orient_outward(&mut m);
            m
        }
        "obj" => parse_obj(&crate::safeio::ler_texto(path, crate::safeio::MAX_MODELO)?)?,
        other => {
            return Err(format!(
                "Formato .{other} não suportado (use STL, OBJ ou FCStd)"
            ));
        }
    };
    recenter(&mut mesh);
    Ok(mesh)
}

/// Extensões aceitas na importação.
#[cfg(test)]
pub fn is_model_file(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.ends_with(".stl") || p.ends_with(".obj") || p.ends_with(".fcstd")
}

/// Centro da seleção (centro da caixa envolvente conjunta).
pub fn group_center(objs: &[&Object3D]) -> Option<Vec3> {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut any = false;
    for o in objs {
        if let Some((a, b)) = o.bounds() {
            lo = lo.min(a);
            hi = hi.max(b);
            any = true;
        }
    }
    any.then(|| (lo + hi) / 2.0)
}

/// Gira o objeto `deg` graus em torno do eixo do mundo `axis` passando por `pivot`.
pub fn rotate_about(o: &mut Object3D, pivot: Vec3, axis: Vec3, deg: f32) {
    let q = Quat::from_axis_angle(axis.normalize(), deg.to_radians());
    o.pos = pivot + q * (o.pos - pivot);
    o.set_rot_from(q * o.quat());
}

/// Escala o objeto por `f` em torno de `pivot`.
pub fn scale_about(o: &mut Object3D, pivot: Vec3, f: f32) {
    o.pos = pivot + (o.pos - pivot) * f;
    o.scale *= f;
}

/// Apoia o conjunto no plano Y = 0 (o ponto mais baixo vai a zero).
pub fn drop_to_floor(objs: &mut [&mut Object3D]) {
    let low = objs
        .iter()
        .filter_map(|o| o.bounds())
        .map(|b| b.0.y)
        .fold(f32::MAX, f32::min);
    if low.is_finite() && low != f32::MAX {
        objs.iter_mut().for_each(|o| o.pos.y -= low);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBO_OBJ: &str = "# cubo 10 mm com faces quadradas\n\
        v 0 0 0\nv 10 0 0\nv 10 0 10\nv 0 0 10\n\
        v 0 10 0\nv 10 10 0\nv 10 10 10\nv 0 10 10\n\
        f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n";

    fn cubo() -> Object3D {
        let mut m = parse_obj(CUBO_OBJ).unwrap();
        recenter(&mut m);
        Object3D::new(1, "cubo", "cubo.obj", m)
    }

    fn volume(o: &Object3D) -> f32 {
        o.to_solid().unwrap().volume()
    }

    #[test]
    fn obj_com_nan_ou_infinito_e_recusado() {
        for ruim in ["nan", "inf", "-inf", "1e30"] {
            let t = format!("v {ruim} 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
            assert!(parse_obj(&t).is_err(), "{ruim}");
        }
    }

    #[test]
    fn obj_com_quadrados_vira_triangulos_e_tem_o_volume_certo() {
        let o = cubo();
        assert_eq!(o.mesh.as_ref().unwrap().tris.len(), 12);
        assert_eq!(o.mesh.as_ref().unwrap().verts.len(), 8);
        assert!((volume(&o).abs() - 1000.0).abs() < 0.5, "{}", volume(&o));
    }

    #[test]
    fn malha_com_faces_para_dentro_e_virada_na_importacao() {
        // o cubo de teste tem as faces voltadas para dentro
        let m = parse_obj(CUBO_OBJ).unwrap();
        assert!(
            (signed_volume(&m) - 1000.0).abs() < 0.5,
            "{}",
            signed_volume(&m)
        );
        let mut de_novo = m.clone();
        assert!(!orient_outward(&mut de_novo), "já estava para fora");
        let mut invertida = m;
        invertida.tris.iter_mut().for_each(|t| t.swap(1, 2));
        assert!(orient_outward(&mut invertida));
        assert!(signed_volume(&invertida) > 999.0);
    }

    #[test]
    fn obj_aceita_indices_negativos_e_barras_e_rejeita_vazio() {
        let t = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3/1/1 -2/2/2 -1/3/3\n";
        let m = parse_obj(t).unwrap();
        assert_eq!(m.tris, vec![[0, 1, 2]]);
        assert!(parse_obj("# nada\n").is_err());
        assert!(parse_obj("v 0 0 0\nf 1 2 3\n").is_err());
    }

    #[test]
    fn soldar_une_vertices_iguais_e_remove_triangulos_degenerados() {
        let v = vec![
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::X, // repetido
            Vec3::Y, // repetido
            Vec3::new(1.0, 1.0, 0.0),
        ];
        let tris = vec![[0, 1, 2], [3, 4, 5], [0, 1, 3]]; // o último é degenerado
        let m = weld(&v, &tris);
        assert_eq!(m.verts.len(), 4);
        assert_eq!(m.tris.len(), 2);
    }

    #[test]
    fn pivo_no_centro_da_base() {
        let o = cubo();
        let (lo, hi) = o.bounds().unwrap();
        assert!((lo - Vec3::new(-5.0, 0.0, -5.0)).length() < 1e-4, "{lo:?}");
        assert!((hi - Vec3::new(5.0, 10.0, 5.0)).length() < 1e-4, "{hi:?}");
    }

    #[test]
    fn posicao_rotacao_e_escala_viram_matriz() {
        let mut o = cubo();
        o.pos = Vec3::new(20.0, 3.0, -4.0);
        o.scale = Vec3::new(2.0, 1.0, 1.0);
        let (lo, hi) = o.bounds().unwrap();
        assert!((hi - lo - Vec3::new(20.0, 10.0, 10.0)).length() < 1e-3);
        assert!((lo.y - 3.0).abs() < 1e-4);
        // girar 90° em Y troca X por Z
        o.rot = Vec3::new(0.0, 90.0, 0.0);
        let (lo, hi) = o.bounds().unwrap();
        assert!(
            (hi - lo - Vec3::new(10.0, 10.0, 20.0)).length() < 1e-3,
            "{:?}",
            hi - lo
        );
        // o volume vale escala × volume
        assert!((volume(&o).abs() - 2000.0).abs() < 1.0);
    }

    #[test]
    fn girar_em_grupo_em_torno_do_centro_mantem_a_distancia() {
        let mut a = cubo();
        let mut b = cubo();
        b.id = 2;
        b.pos = Vec3::new(30.0, 0.0, 0.0);
        let pivot = group_center(&[&a, &b]).unwrap();
        assert!(
            (pivot - Vec3::new(15.0, 5.0, 0.0)).length() < 1e-3,
            "{pivot:?}"
        );
        let antes = a.pos.distance(b.pos);
        for o in [&mut a, &mut b] {
            rotate_about(o, pivot, Vec3::Y, 90.0);
        }
        assert!(
            (a.pos.distance(b.pos) - antes).abs() < 1e-3,
            "o conjunto gira rígido"
        );
        // o centro do conjunto não se mexeu
        let c = group_center(&[&a, &b]).unwrap();
        assert!((c - pivot).length() < 1e-3, "{c:?}");
        // cada cubo girou 90° em Y: continua com 10 mm de lado
        let (lo, hi) = a.bounds().unwrap();
        assert!((hi - lo - Vec3::splat(10.0)).length() < 1e-3);
        // e a nova disposição ficou ao longo do eixo Z
        assert!((a.pos.x - b.pos.x).abs() < 1e-3 && (a.pos.z - b.pos.z).abs() > 25.0);
    }

    #[test]
    fn escalar_em_grupo_afasta_os_objetos_proporcionalmente() {
        let mut a = cubo();
        let mut b = cubo();
        b.pos = Vec3::new(30.0, 0.0, 0.0);
        let pivot = Vec3::new(15.0, 0.0, 0.0);
        for o in [&mut a, &mut b] {
            scale_about(o, pivot, 2.0);
        }
        assert!((b.pos.x - a.pos.x - 60.0).abs() < 1e-3);
        assert!((a.scale - Vec3::splat(2.0)).length() < 1e-5);
        let (lo, hi) = a.bounds().unwrap();
        assert!((hi - lo - Vec3::splat(20.0)).length() < 1e-3);
    }

    #[test]
    fn assentar_no_plano_leva_o_ponto_mais_baixo_a_zero() {
        let mut a = cubo();
        let mut b = cubo();
        a.pos.y = 7.0;
        b.pos.y = 12.0;
        drop_to_floor(&mut [&mut a, &mut b]);
        assert!(
            (a.bounds().unwrap().0.y).abs() < 1e-4,
            "o mais baixo toca o plano"
        );
        assert!(
            (b.bounds().unwrap().0.y - 5.0).abs() < 1e-4,
            "mantém a diferença de altura"
        );
    }

    #[test]
    fn serializa_sem_a_malha_e_reconhece_extensoes() {
        let mut o = cubo();
        o.rot = Vec3::new(10.0, 20.0, 30.0);
        let json = serde_json::to_string(&o).unwrap();
        assert!(
            !json.contains("tris") && !json.contains("verts"),
            "malha fica no arquivo de origem"
        );
        let back: Object3D = serde_json::from_str(&json).unwrap();
        assert!(back.mesh.is_none());
        assert_eq!(back.source, "cubo.obj");
        assert!((back.rot - o.rot).length() < 1e-5);
        assert!(is_model_file("a.STL") && is_model_file("b.obj"));
        assert!(!is_model_file("c.fzz"));
        assert!(load_model("/nao/existe.stl").is_err());
        assert!(load_model("x.fbx").unwrap_err().contains("não suportado"));
    }

    #[test]
    fn girar_por_quaternion_guarda_angulos_coerentes() {
        let mut o = cubo();
        rotate_about(&mut o, Vec3::ZERO, Vec3::X, 90.0);
        rotate_about(&mut o, Vec3::ZERO, Vec3::Y, 90.0);
        // duas rotações de 90° em eixos diferentes ainda dão um cubo alinhado
        let (lo, hi) = o.bounds().unwrap();
        assert!(
            (hi - lo - Vec3::splat(10.0)).length() < 1e-3,
            "{:?}",
            hi - lo
        );
    }
}
