//! Verificações de impressão sobre o sólido e o desenho: balanços sem apoio,
//! detalhes pequenos demais para o bico, interferência entre caixa e tampa e
//! a melhor face para apoiar na mesa. Tudo em geometria pura (sem egui).

use crate::sketch::{Op, Sketches, ViewKind};
use crate::solid::Solid;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Qual face do sólido fica apoiada na mesa.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PrintFace {
    /// Segue a opção "virar 180° ao exportar" (tampa).
    #[default]
    Auto,
    Bottom,
    Top,
    Front,
    Back,
    Left,
    Right,
}

impl PrintFace {
    pub const ALL: [PrintFace; 7] = [
        PrintFace::Auto,
        PrintFace::Bottom,
        PrintFace::Top,
        PrintFace::Front,
        PrintFace::Back,
        PrintFace::Left,
        PrintFace::Right,
    ];

    /// As seis faces concretas (sem o automático).
    pub const FACES: [PrintFace; 6] = [
        PrintFace::Bottom,
        PrintFace::Top,
        PrintFace::Front,
        PrintFace::Back,
        PrintFace::Left,
        PrintFace::Right,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PrintFace::Auto => "Automática (caixa em pé, tampa virada)",
            PrintFace::Bottom => "Fundo para baixo",
            PrintFace::Top => "Topo para baixo (virado)",
            PrintFace::Front => "Frente para baixo",
            PrintFace::Back => "Trás para baixo",
            PrintFace::Left => "Lado esquerdo para baixo",
            PrintFace::Right => "Lado direito para baixo",
        }
    }

    /// Normal externa da face que fica na mesa. `flip` é a opção antiga de
    /// virar a peça (usada no modo automático).
    pub fn down(self, flip: bool) -> Vec3 {
        match self {
            PrintFace::Auto => {
                if flip {
                    Vec3::Y
                } else {
                    -Vec3::Y
                }
            }
            PrintFace::Bottom => -Vec3::Y,
            PrintFace::Top => Vec3::Y,
            PrintFace::Front => Vec3::Z,
            PrintFace::Back => -Vec3::Z,
            PrintFace::Left => -Vec3::X,
            PrintFace::Right => Vec3::X,
        }
    }
}

/// Rotação de 90° que leva a face de normal `down` para baixo (-Y).
fn down_rotation(down: Vec3) -> impl Fn(Vec3) -> Vec3 {
    move |v: Vec3| {
        if down.y < -0.5 {
            v
        } else if down.y > 0.5 {
            Vec3::new(v.x, -v.y, -v.z) // 180° em X
        } else if down.z < -0.5 {
            Vec3::new(v.x, -v.z, v.y) // -90° em X
        } else if down.z > 0.5 {
            Vec3::new(v.x, v.z, -v.y) // +90° em X
        } else if down.x < -0.5 {
            Vec3::new(v.y, -v.x, v.z) // +90° em Z
        } else {
            Vec3::new(-v.y, v.x, v.z) // -90° em Z
        }
    }
}

/// Gira o sólido de modo que a face de normal `down` fique para baixo (-Y) e
/// apoia o resultado em Y = 0. Só rotações de 90°, então nada se deforma.
#[cfg(test)]
pub fn reorient(s: &Solid, down: Vec3) -> Solid {
    reorient_many(&[s], down).remove(0)
}

/// Como `reorient`, mas para várias peças que giram juntas e se apoiam no
/// mesmo plano (a posição de uma em relação à outra não muda).
pub fn reorient_many(parts: &[&Solid], down: Vec3) -> Vec<Solid> {
    let rot = down_rotation(down);
    let mut out: Vec<Solid> = parts
        .iter()
        .map(|s| Solid {
            verts: s.verts.iter().map(|v| rot(*v)).collect(),
            tris: s.tris.clone(),
            edges: s.edges.clone(),
        })
        .collect();
    let min_y = out
        .iter()
        .flat_map(|s| s.verts.iter())
        .map(|v| v.y)
        .fold(f32::MAX, f32::min);
    if min_y.is_finite() && min_y != f32::MAX {
        out.iter_mut()
            .flat_map(|s| s.verts.iter_mut())
            .for_each(|v| v.y -= min_y);
    }
    out
}

/// Região de superfície que precisa de atenção na impressão.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverhangKind {
    /// Face quase plana virada para a mesa (ponte).
    Bridge,
    /// Face inclinada além do ângulo limite.
    Slope,
}

#[derive(Clone, Copy, Debug)]
pub struct OverhangRegion {
    pub kind: OverhangKind,
    pub area: f32,
    pub center: Vec3,
    /// Maior dimensão da região no plano horizontal (vão da ponte).
    pub extent: f32,
    /// Ângulo mais severo, medido da vertical (90° = teto plano).
    pub worst_angle: f32,
    /// Precisa de apoio: inclinação além do limite, ou ponte mais longa que o vão.
    pub needs_support: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OverhangReport {
    pub regions: Vec<OverhangRegion>,
    /// Soma da área (mm²) das regiões que precisam de apoio.
    pub support_area: f32,
    /// Soma da área das pontes curtas (imprimem bem sem apoio).
    pub bridge_area: f32,
    /// Área (mm²) apoiada na mesa.
    pub bed_contact: f32,
    /// Altura do sólido nesta orientação.
    pub height: f32,
}

/// Regiões menores que isto (mm²) são ruído da triangulação de curvas.
const MIN_REGION_AREA: f32 = 2.0;

fn tri_area_normal(a: Vec3, b: Vec3, c: Vec3) -> (f32, Vec3) {
    let cross = (b - a).cross(c - a);
    let len = cross.length();
    (len / 2.0, if len > 1e-9 { cross / len } else { Vec3::ZERO })
}

/// Analisa balanços para a face `down` (normal externa da face na mesa).
/// `max_angle` é o ângulo máximo, da vertical, que imprime sem apoio (45° é o
/// padrão); pontes de até `bridge_limit` mm de vão também dispensam apoio.
pub fn overhangs(s: &Solid, down: Vec3, max_angle: f32, bridge_limit: f32) -> OverhangReport {
    let up = -down;
    let min_h = s.verts.iter().map(|v| v.dot(up)).fold(f32::MAX, f32::min);
    let max_h = s.verts.iter().map(|v| v.dot(up)).fold(f32::MIN, f32::max);
    let mut report = OverhangReport {
        height: if max_h >= min_h { max_h - min_h } else { 0.0 },
        ..OverhangReport::default()
    };
    let cos_limit = max_angle.to_radians().cos();
    // triângulos candidatos
    let mut cand: Vec<usize> = vec![];
    let mut info: Vec<(f32, Vec3, f32)> = vec![]; // (área, centroide, facing)
    for (i, t) in s.tris.iter().enumerate() {
        let [a, b, c] = t.map(|k| s.verts[k as usize]);
        let (area, n) = tri_area_normal(a, b, c);
        let facing = n.dot(down);
        let centroid = (a + b + c) / 3.0;
        let h = centroid.dot(up) - min_h;
        info.push((area, centroid, facing));
        if facing > 0.99 && h < 0.05 {
            report.bed_contact += area;
        } else if facing > cos_limit {
            cand.push(i);
        }
    }
    // regiões = componentes conexos (por aresta compartilhada) dos candidatos
    let mut parent: Vec<usize> = (0..s.tris.len()).collect();
    fn find(p: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let n = p[c];
            p[c] = r;
            c = n;
        }
        r
    }
    let mut edge_owner: std::collections::HashMap<(u32, u32), usize> =
        std::collections::HashMap::new();
    let is_cand: std::collections::HashSet<usize> = cand.iter().copied().collect();
    for &i in &cand {
        let t = s.tris[i];
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let key = (a.min(b), a.max(b));
            if let Some(&j) = edge_owner.get(&key) {
                if is_cand.contains(&j) {
                    let (ra, rb) = (find(&mut parent, i), find(&mut parent, j));
                    parent[ra] = rb;
                }
            } else {
                edge_owner.insert(key, i);
            }
        }
    }
    let mut groups: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for &i in &cand {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    // eixos do plano horizontal (perpendiculares a `down`)
    let (u, v) = if down.y.abs() > 0.5 {
        (Vec3::X, Vec3::Z)
    } else if down.x.abs() > 0.5 {
        (Vec3::Y, Vec3::Z)
    } else {
        (Vec3::X, Vec3::Y)
    };
    for (_, tris) in groups {
        let area: f32 = tris.iter().map(|&i| info[i].0).sum();
        if area < MIN_REGION_AREA {
            continue;
        }
        let center = tris
            .iter()
            .fold(Vec3::ZERO, |acc, &i| acc + info[i].1 * info[i].0)
            / area;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for &i in &tris {
            for k in s.tris[i] {
                let p = s.verts[k as usize];
                let q = Vec2::new(p.dot(u), p.dot(v));
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        let extent = (hi - lo).max_element();
        let mean_facing: f32 = tris.iter().map(|&i| info[i].2 * info[i].0).sum::<f32>() / area;
        let max_facing = tris.iter().map(|&i| info[i].2).fold(f32::MIN, f32::max);
        let worst = (90.0 - max_facing.clamp(-1.0, 1.0).acos().to_degrees()).clamp(0.0, 90.0);
        let kind = if mean_facing > 0.985 {
            OverhangKind::Bridge
        } else {
            OverhangKind::Slope
        };
        let needs_support = match kind {
            OverhangKind::Slope => true,
            OverhangKind::Bridge => extent > bridge_limit,
        };
        if needs_support {
            report.support_area += area;
        } else {
            report.bridge_area += area;
        }
        report.regions.push(OverhangRegion {
            kind,
            area,
            center,
            extent,
            worst_angle: worst,
            needs_support,
        });
    }
    report.regions.sort_by(|a, b| b.area.total_cmp(&a.area));
    report
}

/// Resultado de uma face candidata a ficar na mesa.
#[derive(Clone, Copy, Debug)]
pub struct FaceScore {
    pub face: PrintFace,
    pub support_area: f32,
    pub bed_contact: f32,
    pub height: f32,
}

/// Avalia as seis faces e devolve as pontuações, da melhor para a pior:
/// menos área que precisa de apoio, depois mais contato com a mesa, depois
/// menor altura.
pub fn rank_faces(s: &Solid, max_angle: f32, bridge_limit: f32) -> Vec<FaceScore> {
    let mut out: Vec<FaceScore> = PrintFace::FACES
        .into_iter()
        .map(|face| {
            let r = overhangs(s, face.down(false), max_angle, bridge_limit);
            FaceScore {
                face,
                support_area: r.support_area,
                bed_contact: r.bed_contact,
                height: r.height,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        // diferenças de apoio menores que 1 mm² contam como empate
        if (a.support_area - b.support_area).abs() > 1.0 {
            a.support_area.total_cmp(&b.support_area)
        } else if (a.bed_contact - b.bed_contact).abs() > 1.0 {
            b.bed_contact.total_cmp(&a.bed_contact)
        } else {
            a.height.total_cmp(&b.height)
        }
    });
    out
}

/// Detalhe do desenho pequeno demais para o bico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FeatureKind {
    Hole,
    Pin,
}

#[derive(Clone, Debug)]
pub struct SmallFeature {
    pub view: ViewKind,
    /// Nome do recurso (ex.: texto); vazio em formas desenhadas à mão.
    pub name: String,
    pub kind: FeatureKind,
    /// Menor dimensão (diâmetro do furo, largura do pino ou da fenda), mm.
    pub size: f32,
    pub center: Vec2,
}

/// Menor furo/pino confiável para um bico: ~2 larguras de linha, nunca menos
/// de 1 mm.
pub fn min_feature(nozzle: f32) -> f32 {
    (2.0 * nozzle).max(1.0)
}

/// Furos (cortes) e pinos (uniões) do desenho com menos de `min` mm.
pub fn small_features(sk: &Sketches, min: f32) -> Vec<SmallFeature> {
    let mut out = vec![];
    for view in ViewKind::ALL {
        for s in sk.view(view) {
            let kind = match s.op {
                Op::Cut => FeatureKind::Hole,
                Op::Join => FeatureKind::Pin,
                Op::Add => continue,
            };
            let Some((w, h)) = s.size() else { continue };
            let size = w.min(h);
            if size < min {
                out.push(SmallFeature {
                    view,
                    name: s.name.clone(),
                    kind,
                    size,
                    center: s.center(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.size.total_cmp(&b.size));
    out
}

fn to_manifold(s: &Solid) -> Option<manifold3d::Manifold> {
    let v: Vec<f32> = s.verts.iter().flat_map(|v| v.to_array()).collect();
    let i: Vec<u32> = s.tris.iter().flatten().copied().collect();
    manifold3d::Manifold::from_mesh_f32(&v, 3, &i).ok()
}

/// Volume (mm³) em que a caixa e a tampa, montadas, ocupam o mesmo lugar.
pub fn interference(base: &Solid, lid: &Solid) -> Option<f32> {
    let (a, b) = (to_manifold(base)?, to_manifold(lid)?);
    Some(a.intersection(&b).volume().abs() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::{Corner, Geometry, Shape};
    use crate::solid::{BuildOpts, build};

    fn rect(lo: (f32, f32), hi: (f32, f32), op: Op, span: Option<(f32, f32)>) -> Shape {
        let mut s = Shape::new(
            Geometry::Rect {
                min: Vec2::new(lo.0, lo.1),
                max: Vec2::new(hi.0, hi.1),
                corner: Corner::default(),
            },
            op,
        );
        s.span = span;
        s
    }

    /// Bloco 20×20×20 sobre o plano z∈[-20,0], y∈[0,20].
    fn bloco() -> Sketches {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect((0.0, 0.0), (20.0, 20.0), Op::Add, None));
        sk.view_mut(ViewKind::Top)
            .push(rect((0.0, -20.0), (20.0, 0.0), Op::Add, None));
        sk
    }

    /// "T": coluna 10×10 com laje larga no topo (balanço de `lado` mm cada lado).
    fn te(lado: f32) -> Solid {
        let w = 10.0 + 2.0 * lado;
        let mut sk = Sketches::default();
        // perfil frontal em T; planta retangular
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Poly {
                pts: vec![
                    Vec2::new(lado, 0.0),
                    Vec2::new(lado + 10.0, 0.0),
                    Vec2::new(lado + 10.0, 20.0),
                    Vec2::new(w, 20.0),
                    Vec2::new(w, 24.0),
                    Vec2::new(0.0, 24.0),
                    Vec2::new(0.0, 20.0),
                    Vec2::new(lado, 20.0),
                ],
                corners: vec![Corner::default(); 8],
            },
            Op::Add,
        ));
        sk.view_mut(ViewKind::Top)
            .push(rect((0.0, -10.0), (w, 0.0), Op::Add, None));
        build(&sk, BuildOpts::default()).unwrap()
    }

    #[test]
    fn bloco_liso_nao_tem_balancos_e_apoia_toda_a_base() {
        let s = build(&bloco(), BuildOpts::default()).unwrap();
        let r = overhangs(&s, -Vec3::Y, 45.0, 10.0);
        assert!(r.regions.is_empty(), "{:?}", r.regions);
        assert!((r.bed_contact - 400.0).abs() < 1.0, "{}", r.bed_contact);
        assert!((r.height - 20.0).abs() < 1e-3);
    }

    #[test]
    fn laje_larga_no_topo_precisa_de_apoio_e_curta_e_ponte() {
        // balanço de 8 mm cada lado: vão 8 → ponte curta, sem apoio
        let curta = overhangs(&te(8.0), -Vec3::Y, 45.0, 10.0);
        assert!(
            curta.support_area == 0.0 && curta.bridge_area > 50.0,
            "{curta:?}"
        );
        // balanço de 15 mm: ponte longa → precisa de apoio
        let longa = overhangs(&te(15.0), -Vec3::Y, 45.0, 10.0);
        assert!(longa.support_area > 100.0, "{longa:?}");
        let r = longa.regions.iter().find(|r| r.needs_support).unwrap();
        assert_eq!(r.kind, OverhangKind::Bridge);
        assert!(r.worst_angle > 85.0, "teto plano ≈ 90°: {}", r.worst_angle);
        // o centro da região está embaixo da laje
        assert!((r.center.y - 20.0).abs() < 0.1, "{:?}", r.center);
    }

    #[test]
    fn melhor_face_para_o_t_e_a_laje_na_mesa() {
        let ranking = rank_faces(&te(15.0), 45.0, 10.0);
        assert_eq!(ranking[0].face, PrintFace::Top, "{ranking:?}");
        assert!(ranking[0].support_area < 1.0);
        let fundo = ranking
            .iter()
            .find(|f| f.face == PrintFace::Bottom)
            .unwrap();
        assert!(fundo.support_area > 100.0);
        // a laje na mesa dá mais contato que a coluna
        assert!(ranking[0].bed_contact > fundo.bed_contact);
    }

    #[test]
    fn reorientar_apoia_cada_face_em_y_zero_sem_mudar_o_volume() {
        let s = te(15.0);
        let vol = s.volume();
        let (lo0, hi0) = s.bounds();
        for face in PrintFace::FACES {
            let r = reorient(&s, face.down(false));
            assert!((r.volume() - vol).abs() < 0.5, "{face:?} volume");
            let (lo, hi) = r.bounds();
            assert!(lo.y.abs() < 1e-3, "{face:?}: apoiado em y=0");
            // a altura nova é a dimensão do sólido ao longo do eixo da face
            let d = face.down(false);
            let altura = ((hi0 - lo0) * d.abs()).max_element();
            assert!(
                (hi.y - altura).abs() < 1e-2,
                "{face:?}: {} vs {altura}",
                hi.y
            );
            // a face escolhida agora é a que toca a mesa
            let rep = overhangs(&r, -Vec3::Y, 45.0, 10.0);
            let antes = overhangs(&s, d, 45.0, 10.0);
            assert!(
                (rep.bed_contact - antes.bed_contact).abs() < 0.5,
                "{face:?}: contato {} vs {}",
                rep.bed_contact,
                antes.bed_contact
            );
        }
    }

    #[test]
    fn furo_horizontal_vira_balanco_inclinado() {
        // bloco com furo cilíndrico horizontal (eixo Z) de Ø10: o teto do furo
        // é um balanço que precisa de apoio ao imprimir de pé
        let mut sk = bloco();
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Circle {
                center: Vec2::new(10.0, 10.0),
                radius: 5.0,
            },
            Op::Cut,
        ));
        let s = build(&sk, BuildOpts::default()).unwrap();
        let r = overhangs(&s, -Vec3::Y, 45.0, 10.0);
        assert!(r.support_area > 5.0, "{r:?}");
        assert!(r.regions.iter().any(|x| x.kind == OverhangKind::Slope));
        // de lado (furo vertical) não há balanço
        let lado = overhangs(&s, Vec3::Z, 45.0, 10.0);
        assert!(lado.support_area < 1.0, "{lado:?}");
    }

    #[test]
    fn detalhes_pequenos_para_o_bico() {
        assert_eq!(min_feature(0.4), 1.0);
        assert_eq!(min_feature(0.8), 1.6);
        let mut sk = bloco();
        let circ = |r: f32, op| {
            Shape::new(
                Geometry::Circle {
                    center: Vec2::new(5.0, 5.0),
                    radius: r,
                },
                op,
            )
        };
        sk.view_mut(ViewKind::Front).push(circ(0.3, Op::Cut)); // Ø0,6 furo
        sk.view_mut(ViewKind::Front).push(circ(1.5, Op::Cut)); // Ø3 ok
        sk.view_mut(ViewKind::Top).push(circ(0.35, Op::Join)); // pino Ø0,7
        sk.view_mut(ViewKind::Top)
            .push(rect((0.0, 0.0), (10.0, 0.5), Op::Cut, None)); // fenda 0,5
        let r = small_features(&sk, min_feature(0.4));
        assert_eq!(r.len(), 3, "{r:?}");
        assert!(
            r.windows(2).all(|w| w[0].size <= w[1].size),
            "mais finos antes"
        );
        assert!((r[0].size - 0.5).abs() < 1e-4);
        assert_eq!(r.iter().filter(|f| f.kind == FeatureKind::Pin).count(), 1);
        // com bico de 0,8 mm o furo de Ø3 continua ok, o de Ø0,6 segue ruim
        assert_eq!(small_features(&sk, min_feature(0.8)).len(), 3);
        assert!(small_features(&bloco(), 1.0).is_empty());
    }

    #[test]
    fn detalhes_pequenos_guardam_o_nome_do_recurso() {
        let mut sk = bloco();
        for i in 0..3 {
            let mut s = rect(
                (i as f32, 0.0),
                (i as f32 + 0.5, 4.0),
                Op::Cut,
                Some((0.0, 1.0)),
            );
            s.name = "Texto \"AB\"".into();
            s.group = 7;
            sk.view_mut(ViewKind::Front).push(s);
        }
        let r = small_features(&sk, 1.0);
        assert_eq!(r.len(), 3);
        assert!(r.iter().all(|f| f.name == "Texto \"AB\""));
    }

    #[test]
    fn interferencia_zero_montada_e_positiva_quando_a_tampa_afunda() {
        use crate::enclosure::{EncParams, Part, generate};
        let ms = vec![crate::mold::PlacedMold::new(crate::mold::custom_component(
            "Placa",
            Vec3::new(50.0, 12.0, 30.0),
        ))];
        let mk = |part| {
            let mut sk = Sketches::default();
            for (v, s) in generate(&ms, &EncParams::default(), part, 0)
                .unwrap()
                .shapes
            {
                sk.view_mut(v).push(s);
            }
            build(&sk, BuildOpts::default()).unwrap()
        };
        let (base, lid) = (mk(Part::Base), mk(Part::Lid));
        assert!(interference(&base, &lid).unwrap() < 0.01);
        let afundada = Solid {
            verts: lid.verts.iter().map(|v| *v - Vec3::Y).collect(),
            tris: lid.tris.clone(),
            edges: lid.edges.clone(),
        };
        assert!(interference(&base, &afundada).unwrap() > 10.0);
    }
}
