//! Rasterizador por software com z-buffer e suavização (supersampling 2x).
//! Gera uma imagem que a interface mostra como textura.

mod backend;
mod material;
mod state;
mod view3d;

pub(crate) use backend::{CpuRaster, Frame, Renderer};
pub use material::{COLORS, Material, Pattern};
pub(crate) use state::{Perspectiva, ViewState};

use crate::solid::Solid;
use eframe::egui::ColorImage;
use glam::{Mat4, Vec3, Vec4};

/// Objeto translúcido de referência (moldes de componentes).
pub struct Ghost {
    pub verts: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    pub edges: Vec<[u32; 2]>,
    pub color: [u8; 3],
    pub alpha: f32,
    pub shade: bool,
}

impl Ghost {
    pub fn cuboid(lo: Vec3, hi: Vec3, color: [u8; 3], alpha: f32) -> Ghost {
        let v = |x: bool, y: bool, z: bool| {
            Vec3::new(
                if x { hi.x } else { lo.x },
                if y { hi.y } else { lo.y },
                if z { hi.z } else { lo.z },
            )
        };
        let verts = vec![
            v(false, false, false),
            v(true, false, false),
            v(true, true, false),
            v(false, true, false),
            v(false, false, true),
            v(true, false, true),
            v(true, true, true),
            v(false, true, true),
        ];
        let tris = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 6, 2],
            [3, 7, 6],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ];
        let edges = vec![
            [0, 1],
            [1, 2],
            [2, 3],
            [3, 0],
            [4, 5],
            [5, 6],
            [6, 7],
            [7, 4],
            [0, 4],
            [1, 5],
            [2, 6],
            [3, 7],
        ];
        Ghost {
            verts,
            tris,
            edges,
            color,
            alpha,
            shade: false,
        }
    }
}

struct Raster {
    w: usize,
    h: usize,
    color: Vec<[u8; 4]>, // RGBA pré-multiplicado
    depth: Vec<f32>,     // 1/w (maior = mais perto), 0 = vazio
}

fn edge(a: [f32; 3], b: [f32; 3], p: (f32, f32)) -> f32 {
    (b[0] - a[0]) * (p.1 - a[1]) - (b[1] - a[1]) * (p.0 - a[0])
}

impl Raster {
    fn new(w: usize, h: usize) -> Self {
        Raster {
            w,
            h,
            color: vec![[0; 4]; w * h],
            depth: vec![0.0; w * h],
        }
    }

    fn fill(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], col: [u8; 3], alpha: f32) {
        self.fill_with(a, b, c, alpha, |_, _, _| col);
    }

    /// Como `fill`, mas a cor vem das coordenadas baricêntricas do pixel.
    fn fill_with(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        alpha: f32,
        color: impl Fn(f32, f32, f32) -> [u8; 3],
    ) {
        let area = edge(a, b, (c[0], c[1]));
        if area.abs() < 1e-9 {
            return;
        }
        let minx = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let maxx = (a[0].max(b[0]).max(c[0]).ceil().min(self.w as f32 - 1.0)).max(0.0) as usize;
        let miny = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let maxy = (a[1].max(b[1]).max(c[1]).ceil().min(self.h as f32 - 1.0)).max(0.0) as usize;
        if a[0].max(b[0]).max(c[0]) < 0.0 || a[1].max(b[1]).max(c[1]) < 0.0 {
            return;
        }
        let eps = -1e-5;
        // w0, w1 e w2 variam linearmente com x em cada linha: resolve o
        // intervalo de x dentro do triângulo em vez de testar o retângulo todo.
        let k0 = -(c[1] - b[1]) / area;
        let k1 = -(a[1] - c[1]) / area;
        let k2 = -(k0 + k1);
        for y in miny..=maxy {
            let py = y as f32 + 0.5;
            let w0_at0 = ((c[0] - b[0]) * (py - b[1])) / area - k0 * b[0];
            let w1_at0 = ((a[0] - c[0]) * (py - c[1])) / area - k1 * c[0];
            let w2_at0 = 1.0 - w0_at0 - w1_at0;
            let (mut lo, mut hi) = (minx as f32, maxx as f32);
            let mut empty = false;
            for (w_at0, k) in [(w0_at0, k0), (w1_at0, k1), (w2_at0, k2)] {
                // w(px) = w_at0 + k * px >= eps, com px = x + 0.5
                if k.abs() < 1e-12 {
                    if w_at0 < eps {
                        empty = true;
                    }
                } else {
                    let edge_x = (eps - w_at0) / k - 0.5;
                    if k > 0.0 {
                        lo = lo.max(edge_x.floor() - 1.0);
                    } else {
                        hi = hi.min(edge_x.ceil() + 1.0);
                    }
                }
            }
            if empty || hi < lo {
                continue;
            }
            let (x0, x1) = (lo.max(minx as f32) as usize, hi.min(maxx as f32) as usize);
            for x in x0..=x1 {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = edge(b, c, p) / area;
                let w1 = edge(c, a, p) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < eps || w1 < eps || w2 < eps {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let i = y * self.w + x;
                if z <= self.depth[i] {
                    continue;
                }
                let col = color(w0, w1, w2);
                if alpha >= 1.0 {
                    self.depth[i] = z;
                    self.color[i] = [col[0], col[1], col[2], 255];
                } else {
                    let d = self.color[i];
                    // fonte pré-multiplicada sobre destino pré-multiplicado
                    let over = |s: u8, d: u8| {
                        (s as f32 * alpha + d as f32 * (1.0 - alpha)).min(255.0) as u8
                    };
                    self.color[i] = [
                        over(col[0], d[0]),
                        over(col[1], d[1]),
                        over(col[2], d[2]),
                        over(255, d[3]),
                    ];
                }
            }
        }
    }

    fn line(&mut self, a: [f32; 3], b: [f32; 3], col: [u8; 3], depth_test: bool, thick: i32) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        if steps > 20000 {
            return;
        }
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let (x, y, z) = (a[0] + dx * t, a[1] + dy * t, a[2] + (b[2] - a[2]) * t);
            for oy in 0..thick {
                for ox in 0..thick {
                    let (px, py) = (x as i32 + ox, y as i32 + oy);
                    if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 {
                        continue;
                    }
                    let i = py as usize * self.w + px as usize;
                    if !depth_test || z * 1.003 >= self.depth[i] {
                        self.color[i] = [col[0], col[1], col[2], 255];
                    }
                }
            }
        }
    }
}

fn project(vp: &Mat4, p: Vec3, w: f32, h: f32) -> Option<[f32; 3]> {
    let c = *vp * Vec4::new(p.x, p.y, p.z, 1.0);
    if c.w < 1.0 {
        return None;
    }
    let inv = 1.0 / c.w;
    Some([
        (c.x * inv * 0.5 + 0.5) * w,
        (1.0 - (c.y * inv * 0.5 + 0.5)) * h,
        inv,
    ])
}

fn shade(n: Vec3, base: [u8; 3]) -> [u8; 3] {
    let key = Vec3::new(0.4, 0.8, 0.5).normalize();
    let fill = Vec3::new(-0.6, 0.1, -0.5).normalize();
    let s = (0.28 + 0.65 * n.dot(key).max(0.0) + 0.22 * n.dot(fill).max(0.0)).min(1.1);
    [
        (base[0] as f32 * s).min(255.0) as u8,
        (base[1] as f32 * s).min(255.0) as u8,
        (base[2] as f32 * s).min(255.0) as u8,
    ]
}

fn downsample<const SS: usize>(
    r: &Raster,
    width: usize,
    height: usize,
    out: &mut [u8],
    near: &mut [f32],
) {
    let n = (SS * SS) as u32;
    for y in 0..height {
        for x in 0..width {
            let mut acc = [0u32; 4];
            let mut nz = 0.0f32;
            for sy in 0..SS {
                let base = (y * SS + sy) * r.w + x * SS;
                for (p, z) in r.color[base..base + SS]
                    .iter()
                    .zip(&r.depth[base..base + SS])
                {
                    for k in 0..4 {
                        acc[k] += p[k] as u32;
                    }
                    nz = nz.max(*z);
                }
            }
            let i = y * width + x;
            near[i] = nz;
            for k in 0..4 {
                out[i * 4 + k] = (acc[k] / n) as u8;
            }
        }
    }
}

/// Oclusão ambiente em espaço de tela: escurece pixels no fundo de rebaixos e
/// na base de relevos. Compara cada pixel com a média de dois vizinhos
/// opostos; planos inclinados dão diferença zero, então só degraus de
/// profundidade escurecem. `depth` é 1/w (maior = mais perto).
fn occlude(rgba: &mut [u8], depth: &[f32], w: usize, h: usize, radius: usize) {
    if w <= 2 * radius || h <= 2 * radius {
        return;
    }
    let dirs = [(1isize, 0isize), (0, 1), (1, 1), (1, -1)];
    let r = radius as isize;
    for y in radius..h - radius {
        for x in radius..w - radius {
            let i = y * w + x;
            let z = depth[i];
            if z <= 0.0 || rgba[i * 4 + 3] < 255 {
                continue;
            }
            let mut shade = 0.0f32;
            for (dx, dy) in dirs {
                let at = |s: isize| {
                    let nx = (x as isize + dx * s * r) as usize;
                    let ny = (y as isize + dy * s * r) as usize;
                    depth[ny * w + nx]
                };
                let (a, b) = (at(1), at(-1));
                if a <= 0.0 || b <= 0.0 {
                    continue; // borda da silhueta
                }
                let occ = ((a + b) * 0.5 - z) / z;
                // ignora degraus enormes (objetos bem mais perto na frente)
                if occ > 0.0015 && occ < 0.25 {
                    shade += (occ / 0.003).min(1.0);
                }
            }
            let f = 1.0 - 0.5 * (shade / 2.0).min(1.0);
            if f < 1.0 {
                for k in 0..3 {
                    rgba[i * 4 + k] = (rgba[i * 4 + k] as f32 * f) as u8;
                }
            }
        }
    }
}

/// Renderiza em `width` x `height` pixels com suavização 2x. Fundo transparente.
#[cfg(test)]
pub fn render(
    width: usize,
    height: usize,
    vp: Mat4,
    eye: Vec3,
    solid: Option<&Solid>,
    ghosts: &[Ghost],
    wireframe: bool,
    mat: &Material,
) -> ColorImage {
    render_ss(width, height, vp, eye, solid, ghosts, wireframe, mat, 2)
}

/// Como `render`, com o supersampling máximo escolhido (1 = rápido, para
/// quando a câmera está em movimento).
pub fn render_ss(
    width: usize,
    height: usize,
    vp: Mat4,
    eye: Vec3,
    solid: Option<&Solid>,
    ghosts: &[Ghost],
    wireframe: bool,
    mat: &Material,
    max_ss: usize,
) -> ColorImage {
    let ss = if width * height * 4 > 6_000_000 {
        1
    } else {
        max_ss.clamp(1, 2)
    };
    let (w, h) = (width * ss, height * ss);
    let mut r = Raster::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    let base = mat.color;

    if let Some(s) = solid {
        let proj: Vec<Option<[f32; 3]>> =
            s.verts.iter().map(|v| project(&vp, *v, wf, hf)).collect();
        if wireframe {
            for t in &s.tris {
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    if let (Some(a), Some(b)) = (proj[t[i] as usize], proj[t[j] as usize]) {
                        r.line(a, b, [170, 205, 255], false, ss as i32);
                    }
                }
            }
        } else {
            for t in &s.tris {
                let [a, b, c] = t.map(|i| s.verts[i as usize]);
                let n = (b - a).cross(c - a).normalize_or_zero();
                if n.dot(eye - (a + b + c) / 3.0) <= 0.0 {
                    continue; // face de trás
                }
                if let (Some(pa), Some(pb), Some(pc)) = (
                    proj[t[0] as usize],
                    proj[t[1] as usize],
                    proj[t[2] as usize],
                ) {
                    if mat.is_textured() {
                        let (wa, wb, wc) = (pa[2], pb[2], pc[2]);
                        r.fill_with(pa, pb, pc, 1.0, |w0, w1, w2| {
                            // posição no mundo com correção de perspectiva
                            let (k0, k1, k2) = (w0 * wa, w1 * wb, w2 * wc);
                            let pos = (a * k0 + b * k1 + c * k2) / (k0 + k1 + k2).max(1e-12);
                            shade(n, mat.albedo(pos, n))
                        });
                    } else {
                        r.fill(pa, pb, pc, shade(n, base), 1.0);
                    }
                }
            }
            for e in &s.edges {
                if let (Some(a), Some(b)) = (proj[e[0] as usize], proj[e[1] as usize]) {
                    r.line(a, b, [25, 35, 55], true, ss as i32);
                }
            }
        }
    }

    for g in ghosts {
        let proj: Vec<Option<[f32; 3]>> =
            g.verts.iter().map(|v| project(&vp, *v, wf, hf)).collect();
        for t in &g.tris {
            let [a, b, c] = t.map(|i| g.verts[i as usize]);
            let col = if g.shade {
                shade((b - a).cross(c - a).normalize_or_zero(), g.color)
            } else {
                g.color
            };
            if let (Some(pa), Some(pb), Some(pc)) = (
                proj[t[0] as usize],
                proj[t[1] as usize],
                proj[t[2] as usize],
            ) {
                r.fill(pa, pb, pc, col, g.alpha);
            }
        }
        for e in &g.edges {
            if let (Some(a), Some(b)) = (proj[e[0] as usize], proj[e[1] as usize]) {
                r.line(a, b, g.color, true, ss as i32);
            }
        }
    }

    // Reduz ss x ss -> 1 (média em pré-multiplicado) e guarda a profundidade
    // mais próxima de cada bloco para a oclusão.
    let mut out = vec![0u8; width * height * 4];
    let mut near = vec![0.0f32; width * height];
    if ss == 1 {
        downsample::<1>(&r, width, height, &mut out, &mut near);
    } else {
        downsample::<2>(&r, width, height, &mut out, &mut near);
    }
    if !wireframe && solid.is_some() {
        occlude(&mut out, &near, width, height, 2);
    }
    ColorImage::from_rgba_premultiplied([width, height], &out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::*;
    use crate::solid::{BuildOpts, build};
    use glam::Vec2;

    /// O preenchimento por linhas cobre exatamente os mesmos pixels que o teste
    /// ponto a ponto no retângulo do triângulo.
    #[test]
    fn preenchimento_por_linhas_igual_a_forca_bruta() {
        let mut seed = 12345u32;
        let mut rnd = |lo: f32, hi: f32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            lo + (seed >> 8) as f32 / (1u32 << 24) as f32 * (hi - lo)
        };
        for caso in 0..300 {
            let mut r = Raster::new(80, 60);
            // inclui triângulos finos, parcialmente fora da tela e enormes
            let span = if caso % 3 == 0 { 400.0 } else { 90.0 };
            let v = |rnd: &mut dyn FnMut(f32, f32) -> f32| {
                [
                    rnd(-span / 2.0, span),
                    rnd(-span / 2.0, span),
                    rnd(0.5, 1.5),
                ]
            };
            let (a, b, c) = (v(&mut rnd), v(&mut rnd), v(&mut rnd));
            r.fill(a, b, c, [200, 100, 50], 1.0);
            let area = edge(a, b, (c[0], c[1]));
            for y in 0..60 {
                for x in 0..80 {
                    let p = (x as f32 + 0.5, y as f32 + 0.5);
                    let (w0, w1) = (edge(b, c, p) / area, edge(c, a, p) / area);
                    let w2 = 1.0 - w0 - w1;
                    let dentro = area.abs() >= 1e-9 && w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5;
                    let pintado = r.depth[y * 80 + x] > 0.0;
                    assert_eq!(pintado, dentro, "caso {caso} pixel {x},{y}");
                }
            }
        }
    }

    #[test]
    fn resolucao_simples_cobre_quase_a_mesma_area_que_a_suavizada() {
        let mut sk = Sketches::default();
        for v in [ViewKind::Front, ViewKind::Top] {
            sk.view_mut(v).push(Shape::new(
                Geometry::Rect {
                    min: Vec2::new(0.0, -40.0),
                    max: Vec2::new(40.0, 0.0),
                    corner: Corner::default(),
                },
                Op::Add,
            ));
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let eye = Vec3::new(90.0, 80.0, 110.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(20.0, 0.0, -20.0), Vec3::Y);
        let proj =
            glam::camera::rh::proj::opengl::perspective(45f32.to_radians(), 1.0, 1.0, 20000.0);
        let m = Material::default();
        let rapido = render_ss(200, 200, proj * view, eye, Some(&s), &[], false, &m, 1);
        let bom = render_ss(200, 200, proj * view, eye, Some(&s), &[], false, &m, 2);
        let cob = |img: &ColorImage| img.pixels.iter().filter(|p| p.a() > 127).count() as f32;
        let (a, b) = (cob(&rapido), cob(&bom));
        assert!(a > 2000.0 && (a - b).abs() / b < 0.03, "{a} vs {b}");
    }

    #[test]
    fn textura_muda_os_pixels_mas_liso_e_igual_ao_padrao() {
        let mut sk = Sketches::default();
        for v in [ViewKind::Front, ViewKind::Top] {
            sk.view_mut(v).push(Shape::new(
                Geometry::Rect {
                    min: Vec2::new(0.0, -40.0),
                    max: Vec2::new(40.0, 0.0),
                    corner: Corner::default(),
                },
                Op::Add,
            ));
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let eye = Vec3::new(90.0, 80.0, 110.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(20.0, 0.0, -20.0), Vec3::Y);
        let proj =
            glam::camera::rh::proj::opengl::perspective(45f32.to_radians(), 1.0, 1.0, 20000.0);
        let vp = proj * view;
        let smooth = render(
            200,
            200,
            vp,
            eye,
            Some(&s),
            &[],
            false,
            &Material::default(),
        );
        let textured = render(
            200,
            200,
            vp,
            eye,
            Some(&s),
            &[],
            false,
            &Material {
                pattern: Pattern::Grain,
                strength: 0.9,
                ..Material::default()
            },
        );
        assert_ne!(smooth.pixels, textured.pixels);
        let covered = |img: &ColorImage| img.pixels.iter().filter(|p| p.a() > 0).count();
        assert_eq!(covered(&smooth), covered(&textured), "mesma silhueta");
        assert!(covered(&smooth) > 2000);
    }

    #[test]
    fn renderiza_cena_de_exemplo() {
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32, op, corner: f32| {
            Shape::new(
                Geometry::Rect {
                    min: Vec2::new(x0, y0),
                    max: Vec2::new(x1, y1),
                    corner: Corner {
                        size: corner,
                        chamfer: false,
                    },
                },
                op,
            )
        };
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front)
            .push(rect(0., 0., 60., 30., Op::Add, 6.0));
        sk.view_mut(ViewKind::Top)
            .push(rect(0., -40., 60., 0., Op::Add, 0.0));
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Circle {
                center: Vec2::new(30., 15.),
                radius: 6.0,
            },
            Op::Cut,
        ));
        let mut pocket = rect(5., 20., 25., 27., Op::Cut, 0.0);
        pocket.span = Some((35.0, 40.0));
        sk.view_mut(ViewKind::Front).push(pocket);
        let mut pino = Shape::new(
            Geometry::Circle {
                center: Vec2::new(-20., -20.),
                radius: 4.0,
            },
            Op::Join,
        );
        pino.span = Some((0.0, 12.0));
        sk.view_mut(ViewKind::Top).push(pino);
        let s = build(&sk, BuildOpts::default()).unwrap();

        let ghosts = vec![
            Ghost::cuboid(
                Vec3::new(5.0, 36.0, 5.0),
                Vec3::new(56.0, 44.0, 33.5),
                [110, 190, 120],
                0.2,
            ),
            Ghost::cuboid(
                Vec3::new(-1.0, 37.6, 12.0),
                Vec3::new(5.5, 40.6, 20.0),
                [255, 170, 60],
                0.3,
            ),
        ];
        let eye = Vec3::new(20.0, 20.0, 20.0)
            + 190.0
                * Vec3::new(
                    0.5f32.cos() * 0.8f32.sin(),
                    0.5f32.sin(),
                    0.5f32.cos() * 0.8f32.cos(),
                );
        let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(20.0, 20.0, 20.0), Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            700.0 / 450.0,
            1.0,
            20000.0,
        );
        let img = render(
            700,
            450,
            proj * view,
            eye,
            Some(&s),
            &ghosts,
            false,
            &Material::default(),
        );
        if let Ok(path) = std::env::var("RENDER_OUT") {
            let mut raw = Vec::new();
            for p in &img.pixels {
                // sobre fundo cinza escuro
                let a = p.a() as f32 / 255.0;
                for c in [p.r(), p.g(), p.b()] {
                    raw.push((c as f32 + 38.0 * (1.0 - a)) as u8);
                }
            }
            std::fs::write(path, raw).unwrap();
        }
        assert!(img.pixels.iter().any(|p| p.a() == 255));
    }
}

#[cfg(test)]
mod tests_projeto_real {
    use super::*;
    use crate::enclosure::{EncParams, Part, SnapKind, generate};
    use crate::fritzing::{default_parts_dir, import_fzz, scan};
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};

    #[test]
    fn renderiza_caixa_de_projeto_real() {
        let Ok(out) = std::env::var("RENDER_REAL") else {
            return;
        };
        let d = default_parts_dir();
        let name = std::env::var("RENDER_FZZ").unwrap_or("Arduino-no-FTDI.fzz".into());
        let ex = d
            .parent()
            .unwrap()
            .join("exemplos/sketches/core")
            .join(name);
        let idx = scan(&d);
        let imp = import_fzz(&ex, &idx).unwrap();
        let p = EncParams {
            snap: SnapKind::Hook,
            ..EncParams::default()
        };
        let part = if std::env::var("RENDER_LID").is_ok() {
            Part::Lid
        } else {
            Part::Base
        };
        let g = generate(&imp.molds, &p, part, 0).unwrap();
        let mut sk = Sketches::default();
        for (v, s) in g.shapes {
            sk.view_mut(v).push(s);
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let (lo, hi) = s.bounds();
        let c = (lo + hi) / 2.0;
        let mut ghosts = vec![];
        for m in &imp.molds {
            let (a, b) = m.body_box();
            ghosts.push(Ghost::cuboid(a, b, [110, 220, 120], 0.35));
        }
        let dist = (hi - lo).length() * 1.6;
        let eye = c + dist * Vec3::new(0.35, 0.8, 0.5).normalize();
        let view = glam::camera::rh::view::look_at_mat4(eye, c, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            900.0 / 560.0,
            1.0,
            20000.0,
        );
        let img = render(
            900,
            560,
            proj * view,
            eye,
            Some(&s),
            &ghosts,
            false,
            &Material::default(),
        );
        let mut raw = Vec::new();
        for px in &img.pixels {
            let a = px.a() as f32 / 255.0;
            for ch in [px.r(), px.g(), px.b()] {
                raw.push((ch as f32 + 38.0 * (1.0 - a)) as u8);
            }
        }
        std::fs::write(out, raw).unwrap();
        eprintln!("{} moldes, bounds {:?} {:?}", imp.molds.len(), lo, hi);
    }
}
