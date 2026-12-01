mod circuit;
mod enclosure;
mod export;
mod fritzing;
mod interaction;
mod mold;
mod picking;
mod profile;
mod render;
mod sketch;
mod solid;

use eframe::egui::{
    self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind,
};
use enclosure::{EncParams, Feature, ScrewMode, SnapKind};
use glam::{Mat4, Vec2, Vec3};
use mold::{Component, PlacedMold, view_point, view_rect};
use profile::{Material, NOZZLES, Printer, Profile};
use serde::{Deserialize, Serialize};
use sketch::{Corner, Geometry, Op, Shape, Sketches, ViewKind, is_convex};
use solid::{BuildOpts, Solid};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::mpsc;

/// As prévias são rasterizadas uma única vez por peça/tipo e escaladas na tela.
/// Um tamanho fixo evita re-renderizar ao redimensionar o painel ou a janela.
const FZ_PREVIEW_W: u32 = 1024;
const FZ_PREVIEW_H: u32 = 640;
const FZ_PREVIEW_ASPECT: f32 = FZ_PREVIEW_W as f32 / FZ_PREVIEW_H as f32;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Rect,
    Circle,
    Poly,
    Feature,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Tab {
    Draw,
    Molds,
    Fritz,
    Enc,
    Print,
}

#[derive(Clone, Copy)]
enum DragPayload {
    Library(usize),
    Fritzing(usize),
    Feature(Feature),
}

#[derive(Clone, Copy)]
struct View2D {
    pan: Vec2,
    zoom: f32, // pixels por mm
}

fn to_screen(rect: Rect, vw: View2D, p: Vec2) -> Pos2 {
    Pos2::new(
        rect.center().x + (p.x - vw.pan.x) * vw.zoom,
        rect.center().y - (p.y - vw.pan.y) * vw.zoom,
    )
}

fn to_world(rect: Rect, vw: View2D, s: Pos2) -> Vec2 {
    Vec2::new(
        vw.pan.x + (s.x - rect.center().x) / vw.zoom,
        vw.pan.y - (s.y - rect.center().y) / vw.zoom,
    )
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Project {
    #[serde(default)]
    sk: Sketches,
    #[serde(default)]
    molds: Vec<PlacedMold>,
    #[serde(default)]
    profile: Profile,
    #[serde(default)]
    enc: EncParams,
    #[serde(default)]
    other_sk: Sketches,
    #[serde(default)]
    enc_part: enclosure::Part,
    #[serde(default)]
    flip_print: bool,
    #[serde(default)]
    nets: Vec<circuit::Net>,
}

struct App {
    sk: Sketches,
    undo: Vec<Project>,
    redo: Vec<Project>,
    panel_edit_active: bool,
    solid: Option<Solid>,
    solid_version: u64,
    dirty: bool,
    views: [View2D; 3],
    tool: Tool,
    tab: Tab,
    new_op: Op,
    snap: f32,
    obj_snap: bool,
    selected: Option<(ViewKind, usize)>,
    draft: Option<(ViewKind, Vec2)>,
    poly: Option<(ViewKind, Vec<Vec2>)>,
    drag: Option<(Vec<(ViewKind, usize, Shape)>, Vec2)>,
    drag_mold: Option<(usize, Vec3, Vec2)>,
    // cópias / espelho
    copy_dx: f32,
    copy_dy: f32,
    copy_n: u32,
    mirror_vertical: bool,
    mirror_at: f32,
    // moldes
    molds: Vec<PlacedMold>,
    library: Vec<Component>,
    lib_idx: usize,
    sel_mold: Option<usize>,
    stl_path: String,
    cut_depth: f32,
    // impressão
    profile: Profile,
    // câmera 3D
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: Vec3,
    wireframe: bool,
    tex: Option<egui::TextureHandle>,
    tex_key: u64,
    // arquivos
    file: String,
    project_path: String,
    status: String,
    // caixa e recursos
    next_group: u32,
    enc: EncParams,
    enc_part: enclosure::Part,
    enc_auto: bool,
    enc_key: u64,
    feature: Feature,
    feat_post_h: f32,
    feat_base_y: f32,
    flip_print: bool,
    focus: [bool; 3],
    // Fritzing
    fz_index: fritzing::Index,
    fz_rx: Option<mpsc::Receiver<fritzing::Index>>,
    fz_dir: String,
    fz_query: String,
    fz_results: Vec<usize>,
    fz_sel: Option<usize>,
    fz_height: f32,
    fz_path: String,
    fz_proj: String,
    fz_replace: bool,
    fz_make_box: bool,
    preview_cache: HashMap<(String, fritzing::PreviewKind), egui::TextureHandle>,
    preview_large: Option<(usize, fritzing::PreviewKind)>,
    nets: Vec<circuit::Net>,
    show_nets: bool,
    import_report: String,
    other_sk: Sketches,
    assembly: bool,
    explosion: f32,
    assembly_solid: Option<Solid>,
    assembly_key: u64,
    drag3d: Option<interaction::Drag3D>,
    history_epoch: u64,
    sidebar_edit: bool,
}

impl App {
    fn new() -> Self {
        let v = View2D {
            pan: Vec2::new(30.0, 10.0),
            zoom: 4.0,
        };
        let fz_dir = fritzing::default_parts_dir();
        let fz_rx = if !cfg!(test) && fz_dir.join("core").exists() {
            let (tx, rx) = mpsc::channel();
            let d = fz_dir.clone();
            std::thread::spawn(move || {
                let _ = tx.send(fritzing::scan(&d));
            });
            Some(rx)
        } else {
            None
        };
        let mut library = mold::builtin_library();
        library.extend(mold::load_user_library("moldes"));
        App {
            sk: Sketches::default(),
            undo: vec![],
            redo: vec![],
            panel_edit_active: false,
            solid: None,
            solid_version: 0,
            dirty: false,
            views: [
                v,
                View2D {
                    pan: Vec2::new(30.0, -20.0),
                    ..v
                },
                View2D {
                    pan: Vec2::new(-20.0, 10.0),
                    ..v
                },
            ],
            tool: Tool::Rect,
            tab: Tab::Draw,
            new_op: Op::Add,
            snap: 1.0,
            obj_snap: true,
            selected: None,
            draft: None,
            poly: None,
            drag: None,
            drag_mold: None,
            copy_dx: 10.0,
            copy_dy: 0.0,
            copy_n: 1,
            mirror_vertical: true,
            mirror_at: 0.0,
            molds: vec![],
            library,
            lib_idx: 0,
            sel_mold: None,
            stl_path: String::new(),
            cut_depth: 6.0,
            profile: Profile::default(),
            yaw: 0.7,
            pitch: 0.5,
            dist: 160.0,
            target: Vec3::new(30.0, 10.0, -15.0),
            wireframe: false,
            tex: None,
            tex_key: 0,
            file: "peca".into(),
            project_path: "projeto.modelador.json".into(),
            status: "Desenhe em qualquer vista. O 3D se monta sozinho.".into(),
            next_group: 0,
            enc: EncParams::default(),
            enc_part: enclosure::Part::Base,
            enc_auto: false,
            enc_key: 0,
            feature: Feature::ScrewPost,
            feat_post_h: 6.0,
            feat_base_y: 0.0,
            flip_print: false,
            focus: [false; 3],
            fz_index: fritzing::Index::default(),
            fz_rx,
            fz_dir: fz_dir.to_string_lossy().to_string(),
            fz_query: String::new(),
            fz_results: vec![],
            fz_sel: None,
            fz_height: 10.0,
            fz_path: String::new(),
            fz_proj: String::new(),
            fz_replace: true,
            fz_make_box: true,
            preview_cache: HashMap::new(),
            preview_large: None,
            nets: vec![],
            show_nets: true,
            import_report: String::new(),
            other_sk: Sketches::default(),
            assembly: false,
            explosion: 15.0,
            assembly_solid: None,
            assembly_key: 0,
            drag3d: None,
            history_epoch: 0,
            sidebar_edit: false,
        }
    }

    // ------------------------------------------------------------ utilidades
    fn snap_pt(&self, p: Vec2) -> Vec2 {
        if self.snap > 0.0 {
            (p / self.snap).round() * self.snap
        } else {
            p
        }
    }

    /// Snap em pontos de objetos (cantos, centros, moldes) e, se não houver, na grade.
    fn snap_world(&self, kind: ViewKind, rect: Rect, vw: View2D, screen: Pos2) -> Vec2 {
        let w = to_world(rect, vw, screen);
        if !self.obj_snap {
            return self.snap_pt(w);
        }
        let mut best: Option<(f32, Vec2)> = None;
        let mut consider = |p: Vec2| {
            let d = to_screen(rect, vw, p).distance(screen);
            if d < 9.0 && best.is_none_or(|b| d < b.0) {
                best = Some((d, p));
            }
        };
        for s in self.sk.view(kind) {
            match &s.geom {
                Geometry::Rect { min, max, .. } => {
                    for p in [
                        *min,
                        Vec2::new(max.x, min.y),
                        *max,
                        Vec2::new(min.x, max.y),
                        (*min + *max) / 2.0,
                    ] {
                        consider(p);
                    }
                }
                Geometry::Circle { center, radius } => {
                    consider(*center);
                    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                        consider(*center + d * *radius);
                    }
                }
                Geometry::Poly { pts, .. } => pts.iter().for_each(|p| consider(*p)),
            }
        }
        for m in self.molds.iter().filter(|m| m.visible) {
            let (lo, hi) = m.body_box();
            let (a, b) = view_rect(kind, lo, hi);
            for p in [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)] {
                consider(p);
            }
            for c in &m.comp.connectors {
                let (clo, chi) = m.world_box(c.min, c.max);
                let (a, b) = view_rect(kind, clo, chi);
                for p in [
                    a,
                    Vec2::new(b.x, a.y),
                    b,
                    Vec2::new(a.x, b.y),
                    (a + b) / 2.0,
                ] {
                    consider(p);
                }
            }
            if kind == ViewKind::Top {
                for h in &m.comp.holes {
                    consider(view_point(kind, m.to_world(Vec3::new(h.x, 0.0, h.z))));
                }
            }
        }
        best.map(|b| b.1).unwrap_or_else(|| self.snap_pt(w))
    }

    fn push_undo(&mut self) {
        self.undo.push(self.project());
        self.history_epoch += 1;
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn do_undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.project());
            self.restore_project(s);
        }
    }

    fn do_redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.project());
            self.restore_project(s);
        }
    }

    fn delete_selected(&mut self) {
        if let Some((k, i)) = self.selected.take() {
            if i < self.sk.view(k).len() {
                self.push_undo();
                // formas do mesmo grupo (poste + furo, recorte, etc.) saem juntas
                let g = self.sk.view(k)[i].group;
                if g != 0 {
                    for v in &mut self.sk.views {
                        v.retain(|s| s.group != g);
                    }
                } else {
                    self.sk.view_mut(k).remove(i);
                }
                self.dirty = true;
            }
        }
    }

    fn set_tool(&mut self, t: Tool) {
        self.tool = t;
        self.draft = None;
        self.poly = None;
    }

    fn add_shape(&mut self, k: ViewKind, mut shape: Shape) {
        if !shape.is_valid() {
            return;
        }
        if shape.op == Op::Join && shape.span == Some((0.0, 10.0)) {
            // une: começa na face próxima do sólido atual
            shape.span = Some(self.near_face_span(k));
        }
        self.push_undo();
        self.sk.view_mut(k).push(shape);
        self.selected = Some((k, self.sk.view(k).len() - 1));
        self.dirty = true;
    }

    /// Trecho padrão de 5 mm junto à face próxima (a que aparece de frente na vista).
    fn near_face_span(&self, k: ViewKind) -> (f32, f32) {
        match &self.solid {
            Some(s) => {
                let m = s.bounds().1[k.depth_axis()];
                (m - 5.0, m)
            }
            None => (0.0, 5.0),
        }
    }

    fn finish_poly(&mut self) {
        if let Some((k, mut pts)) = self.poly.take() {
            pts.dedup_by(|a, b| a.distance(*b) < 1e-4);
            if pts.len() > 1 && pts.first().unwrap().distance(*pts.last().unwrap()) < 1e-4 {
                pts.pop();
            }
            let corners = vec![Corner::default(); pts.len()];
            self.add_shape(k, Shape::new(Geometry::Poly { pts, corners }, self.new_op));
        }
    }

    fn mold_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&self.molds)
            .unwrap_or_default()
            .hash(&mut h);
        h.finish()
    }

    fn ghosts(&self) -> Vec<render::Ghost> {
        let mut out = vec![];
        for m in self.molds.iter().filter(|m| m.visible) {
            if let Some(mesh) = &m.comp.mesh {
                out.push(render::Ghost {
                    verts: mesh.verts.iter().map(|v| m.to_world(*v)).collect(),
                    tris: mesh.tris.clone(),
                    edges: vec![],
                    color: [150, 190, 150],
                    alpha: 0.35,
                    shade: true,
                });
            } else {
                let mut ghost =
                    render::Ghost::cuboid(Vec3::ZERO, m.comp.size, [110, 190, 120], 0.16);
                for v in &mut ghost.verts {
                    *v = m.to_world(*v);
                }
                out.push(ghost);
            }
            for c in &m.comp.connectors {
                let (lo, hi) = m.world_box(c.min, c.max);
                out.push(render::Ghost::cuboid(lo, hi, [255, 170, 60], 0.28));
            }
        }
        if self.assembly {
            if let Some(s) = &self.assembly_solid {
                let offset = if self.enc_part == enclosure::Part::Base {
                    self.explosion
                } else {
                    -self.explosion
                };
                out.push(render::Ghost {
                    verts: s.verts.iter().map(|v| *v + Vec3::Y * offset).collect(),
                    tris: s.tris.clone(),
                    edges: s.edges.clone(),
                    color: [180, 195, 230],
                    alpha: 0.35,
                    shade: true,
                });
            }
        }
        if self.show_nets {
            for [a, b] in circuit::segments(&self.nets, &self.molds) {
                out.push(render::Ghost {
                    verts: vec![a, b],
                    tris: vec![],
                    edges: vec![[0, 1]],
                    color: [230, 190, 75],
                    alpha: 1.0,
                    shade: false,
                });
            }
        }
        out
    }

    // ------------------------------------------------------------ arquivos
    fn build_opts(&self) -> BuildOpts {
        if self.profile.apply_on_export {
            BuildOpts {
                clearance: self.profile.clearance,
                scale: 1.0 + self.profile.shrink_pct / 100.0,
                flip: self.flip_print,
            }
        } else {
            BuildOpts {
                flip: self.flip_print,
                ..BuildOpts::default()
            }
        }
    }

    fn export(&mut self, three_mf: bool) {
        let opts = self.build_opts();
        let Some(s) = solid::build(&self.sk, opts) else {
            self.status = "Nada para exportar: desenhe uma forma 'Base'.".into();
            return;
        };
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let (path, bytes) = if three_mf {
            (format!("{base}.3mf"), export::to_3mf(&s, &base))
        } else {
            (format!("{base}.stl"), Ok(s.to_stl()))
        };
        self.status = match bytes.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                let (lo, hi) = s.bounds();
                let d = hi - lo;
                let v = self.profile.volume;
                let fits = d.x <= v[0] && d.z <= v[1] && d.y <= v[2];
                format!(
                    "Exportado {path}: {:.1}×{:.1}×{:.1} mm, folga {:.2} mm, escala {:.2}%{}",
                    d.x,
                    d.z,
                    d.y,
                    if opts.clearance > 0.0 {
                        opts.clearance
                    } else {
                        0.0
                    },
                    (opts.scale - 1.0) * 100.0,
                    if fits {
                        ""
                    } else {
                        "  ⚠ NÃO CABE na mesa da impressora"
                    }
                )
            }
            Err(e) => format!("Erro ao exportar: {e}"),
        };
    }

    fn save_project(&mut self) {
        let p = self.project();
        self.status = match serde_json::to_string_pretty(&p)
            .map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(&self.project_path, s).map_err(|e| e.to_string()))
        {
            Ok(_) => format!("Projeto salvo: {}", self.project_path),
            Err(e) => format!("Erro ao salvar: {e}"),
        };
    }

    fn load_project(&mut self) {
        let res = std::fs::read_to_string(&self.project_path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string()));
        match res {
            Ok(mut p) => {
                for m in &mut p.molds {
                    if let Some(path) = m.comp.stl_path.clone() {
                        if let Ok((_, mesh)) = mold::load_stl(&path) {
                            m.comp.mesh = Some(std::rc::Rc::new(mesh));
                        }
                    }
                }
                self.restore_project(p);
                self.undo.clear();
                self.redo.clear();
                self.selected = None;
                self.sel_mold = None;
                self.focus_content();
                self.status = format!("Projeto aberto: {}", self.project_path);
            }
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }

    // ------------------------------------------------------------ vista 2D
    fn view2d(&mut self, ui: &mut egui::Ui, kind: ViewKind, rect: Rect) {
        let i = kind.index();
        let resp = ui.interact(
            rect,
            egui::Id::unique(("view2d", i)),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_gray(30));
        let mut vw = self.views[i];

        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            let d = resp.drag_delta();
            vw.pan.x -= d.x / vw.zoom;
            vw.pan.y += d.y / vw.zoom;
        }
        if let (true, Some(h)) = (resp.hovered(), resp.hover_pos()) {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 {
                let anchor = to_world(rect, vw, h);
                vw.zoom = (vw.zoom * (1.0 + s * 0.002)).clamp(0.5, 200.0);
                vw.pan.x = anchor.x - (h.x - rect.center().x) / vw.zoom;
                vw.pan.y = anchor.y + (h.y - rect.center().y) / vw.zoom;
            }
        }
        if self.focus[i] {
            if let Some((lo, hi)) = self.content_box() {
                let (a, b) = view_rect(kind, lo, hi);
                let size = (b - a).max(Vec2::splat(1.0));
                vw.zoom = (rect.width() / (size.x * 1.4))
                    .min(rect.height() / (size.y * 1.4))
                    .clamp(0.5, 80.0);
                vw.pan = (a + b) / 2.0;
            }
            self.focus[i] = false;
        }
        self.views[i] = vw;

        // Grade
        let (w0, w1) = (
            to_world(rect, vw, rect.left_bottom()),
            to_world(rect, vw, rect.right_top()),
        );
        let mut step = 1.0f32;
        for s in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0] {
            step = s;
            if s * vw.zoom >= 9.0 {
                break;
            }
        }
        let line = |a: Pos2, b: Pos2, c: Color32| painter.line_segment([a, b], Stroke::new(1.0, c));
        for g in (w0.x / step).floor() as i32..=(w1.x / step).ceil() as i32 {
            let x = g as f32 * step;
            let c = if g % 5 == 0 {
                Color32::from_gray(58)
            } else {
                Color32::from_gray(40)
            };
            line(
                to_screen(rect, vw, Vec2::new(x, w0.y)),
                to_screen(rect, vw, Vec2::new(x, w1.y)),
                c,
            );
        }
        for g in (w0.y / step).floor() as i32..=(w1.y / step).ceil() as i32 {
            let y = g as f32 * step;
            let c = if g % 5 == 0 {
                Color32::from_gray(58)
            } else {
                Color32::from_gray(40)
            };
            line(
                to_screen(rect, vw, Vec2::new(w0.x, y)),
                to_screen(rect, vw, Vec2::new(w1.x, y)),
                c,
            );
        }
        line(
            to_screen(rect, vw, Vec2::new(w0.x, 0.0)),
            to_screen(rect, vw, Vec2::new(w1.x, 0.0)),
            Color32::from_rgb(160, 70, 70),
        );
        line(
            to_screen(rect, vw, Vec2::new(0.0, w0.y)),
            to_screen(rect, vw, Vec2::new(0.0, w1.y)),
            Color32::from_rgb(70, 160, 70),
        );

        // Moldes (referência)
        for (mi, m) in self.molds.iter().enumerate().filter(|(_, m)| m.visible) {
            let sel = self.sel_mold == Some(mi);
            let (lo, hi) = m.body_box();
            let (a, b) = view_rect(kind, lo, hi);
            let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
            let green = if sel {
                Color32::from_rgb(160, 230, 160)
            } else {
                Color32::from_rgb(110, 160, 110)
            };
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(120, 170, 120, 26));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, green), StrokeKind::Middle);
            painter.text(
                r.left_top() + egui::vec2(3.0, 2.0),
                Align2::LEFT_TOP,
                &m.comp.name,
                FontId::proportional(10.0),
                green,
            );
            for c in &m.comp.connectors {
                let (clo, chi) = m.world_box(c.min, c.max);
                let (a, b) = view_rect(kind, clo, chi);
                let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
                painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 170, 60, 40));
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgb(255, 170, 60)),
                    StrokeKind::Middle,
                );
            }
            if kind == ViewKind::Top {
                for h in &m.comp.holes {
                    let c = view_point(kind, m.to_world(Vec3::new(h.x, 0.0, h.z)));
                    painter.circle_stroke(
                        to_screen(rect, vw, c),
                        h.diameter / 2.0 * vw.zoom,
                        Stroke::new(1.0, Color32::from_rgb(255, 170, 60)),
                    );
                }
                for pin in &m.comp.pins {
                    let c = view_point(kind, m.to_world(Vec3::new(pin.x, 0.0, pin.z)));
                    painter.circle_filled(
                        to_screen(rect, vw, c),
                        (pin.d / 2.0 * vw.zoom).max(1.0),
                        Color32::from_rgba_unmultiplied(230, 200, 90, 150),
                    );
                }
            }
        }

        // Formas
        for (si, s) in self.sk.view(kind).iter().enumerate() {
            let world = s.outline();
            let pts: Vec<Pos2> = world.iter().map(|p| to_screen(rect, vw, *p)).collect();
            let base = match s.op {
                Op::Add => Color32::from_rgb(80, 150, 255),
                Op::Join => Color32::from_rgb(90, 210, 120),
                Op::Cut => Color32::from_rgb(255, 90, 90),
            };
            let sel = self.selected == Some((kind, si));
            let stroke = Stroke::new(
                if sel { 2.5 } else { 1.5 },
                if sel {
                    Color32::from_rgb(255, 220, 0)
                } else {
                    base
                },
            );
            let alpha = if s.op == Op::Cut && s.span.is_some() {
                30
            } else {
                60
            };
            if is_convex(&world) {
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha),
                    stroke,
                ));
            } else {
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
            if let (Op::Cut | Op::Join, Some((a, b))) = (s.op, s.span) {
                painter.text(
                    to_screen(rect, vw, s.center()),
                    Align2::CENTER_CENTER,
                    format!(
                        "{} {}{:.0}→{:.0}",
                        if s.op == Op::Cut { "cego" } else { "une" },
                        kind.depth_axis_name(),
                        a,
                        b
                    ),
                    FontId::proportional(10.0),
                    base,
                );
            }
        }

        // Entrada do mouse
        let hover_w = resp.hover_pos().map(|h| self.snap_world(kind, rect, vw, h));
        let press_w = resp
            .interact_pointer_pos()
            .map(|h| self.snap_world(kind, rect, vw, h));
        let press_raw = resp.interact_pointer_pos().map(|h| to_world(rect, vw, h));
        let preview = Stroke::new(1.5, Color32::from_rgb(255, 255, 120));
        if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                let at = self.snap_world(kind, rect, vw, pos);
                self.drop_payload(*payload, kind, at, 0.0);
            }
        }

        match self.tool {
            Tool::Feature => {
                if resp.clicked_by(PointerButton::Primary) {
                    if let Some(p) = hover_w {
                        self.place_feature_at(kind, p);
                    }
                }
            }
            Tool::Select => {
                let hit_mold = |app: &App, p: Vec2| {
                    app.molds.iter().rposition(|m| {
                        m.visible && {
                            let (lo, hi) = m.body_box();
                            let (a, b) = view_rect(kind, lo, hi);
                            p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y
                        }
                    })
                };
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(p) = press_raw {
                        let mi = if matches!(self.tab, Tab::Molds | Tab::Fritz) {
                            hit_mold(self, p)
                        } else {
                            None
                        };
                        let hit = if mi.is_some() {
                            None
                        } else {
                            self.sk.view(kind).iter().rposition(|s| s.contains(p))
                        };
                        self.selected = hit.map(|h| (kind, h));
                        if let Some(h) = hit {
                            self.push_undo();
                            self.drag = Some((self.group_shapes(kind, h), p));
                            self.drag_mold = None;
                        } else {
                            let mi = hit_mold(self, p);
                            if mi.is_some() {
                                self.push_undo();
                            }
                            self.sel_mold = mi;
                            self.drag_mold = mi.map(|i| (i, self.molds[i].pos, p));
                            self.drag = None;
                        }
                    }
                } else if resp.dragged_by(PointerButton::Primary) {
                    if let (Some((items, start)), Some(p)) = (self.drag.clone(), press_raw) {
                        let d = self.snap_pt(p - start);
                        let delta = match kind {
                            ViewKind::Top => Vec3::new(d.x, 0.0, -d.y),
                            ViewKind::Front => Vec3::new(d.x, d.y, 0.0),
                            ViewKind::Right => Vec3::new(0.0, d.y, -d.x),
                        };
                        self.move_shapes(&items, delta);
                    } else if let (Some((mi, orig, start)), Some(p)) = (self.drag_mold, press_raw) {
                        let d = self.snap_pt(p - start);
                        // vista -> eixos do modelo (Superior: v = -z; Lateral: u = -z)
                        let np = match kind {
                            ViewKind::Top => Vec3::new(orig.x + d.x, orig.y, orig.z - d.y),
                            ViewKind::Front => Vec3::new(orig.x + d.x, orig.y + d.y, orig.z),
                            ViewKind::Right => Vec3::new(orig.x, orig.y + d.y, orig.z - d.x),
                        };
                        if mi < self.molds.len() {
                            self.molds[mi].pos = np;
                        }
                    }
                } else if resp.clicked_by(PointerButton::Primary) {
                    if let Some(p) = press_raw {
                        let mi = if matches!(self.tab, Tab::Molds | Tab::Fritz) {
                            hit_mold(self, p)
                        } else {
                            None
                        };
                        let hit = if mi.is_some() {
                            None
                        } else {
                            self.sk.view(kind).iter().rposition(|s| s.contains(p))
                        };
                        self.selected = hit.map(|h| (kind, h));
                        if hit.is_none() {
                            self.sel_mold = hit_mold(self, p);
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.drag = None;
                    self.drag_mold = None;
                }
            }
            Tool::Rect | Tool::Circle => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(h) = resp.interact_pointer_pos() {
                        // início do arrasto: usa a posição de origem do clique
                        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(h);
                        self.draft = Some((kind, self.snap_world(kind, rect, vw, origin)));
                    }
                }
                if let (Some((k, start)), Some(end)) = (self.draft, press_w) {
                    if k == kind {
                        let sp = to_screen(rect, vw, start);
                        let ep = to_screen(rect, vw, end);
                        let geom = if self.tool == Tool::Rect {
                            painter.rect_stroke(
                                Rect::from_two_pos(sp, ep),
                                0.0,
                                preview,
                                StrokeKind::Middle,
                            );
                            painter.text(
                                ep + egui::vec2(8.0, 8.0),
                                Align2::LEFT_TOP,
                                format!(
                                    "{:.1} × {:.1}",
                                    (end.x - start.x).abs(),
                                    (end.y - start.y).abs()
                                ),
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            Geometry::Rect {
                                min: start.min(end),
                                max: start.max(end),
                                corner: Corner::default(),
                            }
                        } else {
                            let r = start.distance(end);
                            painter.circle_stroke(sp, r * vw.zoom, preview);
                            painter.text(
                                ep + egui::vec2(8.0, 8.0),
                                Align2::LEFT_TOP,
                                format!("r {:.1}  ⌀ {:.1}", r, r * 2.0),
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            Geometry::Circle {
                                center: start,
                                radius: r,
                            }
                        };
                        if resp.drag_stopped() {
                            self.draft = None;
                            self.add_shape(kind, Shape::new(geom, self.new_op));
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.draft = None;
                }
            }
            Tool::Poly => {
                if resp.clicked_by(PointerButton::Primary) || resp.double_clicked() {
                    if let Some(p) = hover_w {
                        if !matches!(&self.poly, Some((k, _)) if *k == kind) {
                            self.poly = Some((kind, vec![]));
                        }
                        let close_to_first = self.poly.as_ref().is_some_and(|(_, pts)| {
                            pts.len() >= 3
                                && to_screen(rect, vw, pts[0]).distance(to_screen(rect, vw, p))
                                    < 8.0
                        });
                        if close_to_first || resp.double_clicked() {
                            self.finish_poly();
                        } else if let Some((_, pts)) = &mut self.poly {
                            pts.push(p);
                        }
                    }
                }
                if let Some((k, pts)) = &self.poly {
                    if *k == kind {
                        let mut sp: Vec<Pos2> =
                            pts.iter().map(|p| to_screen(rect, vw, *p)).collect();
                        if let Some(h) = hover_w {
                            if let Some(last) = pts.last() {
                                painter.text(
                                    to_screen(rect, vw, h) + egui::vec2(8.0, 8.0),
                                    Align2::LEFT_TOP,
                                    format!(
                                        "{:.1} mm  {:.0}°",
                                        last.distance(h),
                                        (h - *last).to_angle().to_degrees()
                                    ),
                                    FontId::proportional(12.0),
                                    Color32::WHITE,
                                );
                            }
                            sp.push(to_screen(rect, vw, h));
                        }
                        painter.add(egui::Shape::line(sp, preview));
                    }
                }
            }
        }

        if self.show_nets {
            for [a, b] in circuit::segments(&self.nets, &self.molds) {
                painter.line_segment(
                    [
                        to_screen(rect, vw, view_point(kind, a)),
                        to_screen(rect, vw, view_point(kind, b)),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(220, 185, 70)),
                );
            }
        }
        // Marcador do ponto de snap
        if let Some(h) = hover_w {
            let c = to_screen(rect, vw, h);
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(7.0, 7.0)),
                0.0,
                Stroke::new(1.0, Color32::from_rgb(255, 255, 120)),
                StrokeKind::Middle,
            );
        }

        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(
                1.0,
                if resp.hovered() {
                    Color32::from_gray(120)
                } else {
                    Color32::from_gray(70)
                },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            rect.left_top() + egui::vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            kind.name(),
            FontId::proportional(14.0),
            Color32::from_gray(210),
        );
        if let Some(h) = hover_w {
            painter.text(
                rect.left_bottom() + egui::vec2(6.0, -4.0),
                Align2::LEFT_BOTTOM,
                format!("{:.1}, {:.1} mm", h.x, h.y),
                FontId::monospace(12.0),
                Color32::from_gray(170),
            );
        }
    }

    // ------------------------------------------------------------ vista 3D
    fn pan3d(&mut self, d: egui::Vec2) {
        let fwd = -self.cam_dir();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        self.target += (-right * d.x + up * d.y) * self.dist * 0.002;
    }

    fn view3d(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let resp = ui.interact(rect, egui::Id::unique("view3d"), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_gray(38));

        let editing = self.interact_3d(ui, rect, &resp);
        if resp.dragged_by(PointerButton::Primary) && !editing {
            let d = resp.drag_delta();
            if ui.input(|i| i.modifiers.shift) {
                self.pan3d(d);
            } else {
                self.yaw -= d.x * 0.01;
                self.pitch = (self.pitch + d.y * 0.01).clamp(-1.55, 1.55);
            }
        }
        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            self.pan3d(resp.drag_delta());
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            self.dist = (self.dist * (1.0 - s * 0.002)).clamp(5.0, 5000.0);
        }

        let eye = self.target + self.dist * self.cam_dir();
        let view = glam::camera::rh::view::look_at_mat4(eye, self.target, Vec3::Y);
        let aspect = rect.width() / rect.height().max(1.0);
        let proj =
            glam::camera::rh::proj::opengl::perspective(45f32.to_radians(), aspect, 1.0, 20000.0);
        let vp: Mat4 = proj * view;
        let project = |p: Vec3| -> Option<Pos2> {
            let c = vp * glam::Vec4::new(p.x, p.y, p.z, 1.0);
            if c.w <= 1.0 {
                return None;
            }
            let n = c.truncate() / c.w;
            Some(Pos2::new(
                rect.center().x + n.x * rect.width() * 0.5,
                rect.center().y - n.y * rect.height() * 0.5,
            ))
        };

        // Chão (10 mm por quadrado) e eixos
        for g in -20..=20 {
            let f = g as f32 * 10.0;
            let c = if g == 0 {
                Color32::from_gray(90)
            } else {
                Color32::from_gray(50)
            };
            for (a, b) in [
                (Vec3::new(f, 0., -200.), Vec3::new(f, 0., 200.)),
                (Vec3::new(-200., 0., f), Vec3::new(200., 0., f)),
            ] {
                if let (Some(p), Some(q)) = (project(a), project(b)) {
                    painter.line_segment([p, q], Stroke::new(1.0, c));
                }
            }
        }
        for (d, col) in [
            (Vec3::X, Color32::from_rgb(200, 70, 70)),
            (Vec3::Y, Color32::from_rgb(70, 200, 70)),
            (Vec3::Z, Color32::from_rgb(80, 120, 230)),
        ] {
            if let (Some(p), Some(q)) = (project(Vec3::ZERO), project(d * 30.0)) {
                painter.line_segment([p, q], Stroke::new(2.0, col));
            }
        }

        // Imagem renderizada com z-buffer (só refaz quando algo muda)
        let ppp = ui.ctx().pixels_per_point();
        let (pw, ph) = (
            ((rect.width() * ppp) as usize).clamp(16, 2400),
            ((rect.height() * ppp) as usize).clamp(16, 2400),
        );
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for f in [
            self.yaw,
            self.pitch,
            self.dist,
            self.target.x,
            self.target.y,
            self.target.z,
        ] {
            f.to_bits().hash(&mut h);
        }
        (
            pw,
            ph,
            self.solid_version,
            self.mold_key(),
            self.wireframe,
            self.assembly,
            self.assembly_key,
            self.explosion.to_bits(),
            self.show_nets,
        )
            .hash(&mut h);
        serde_json::to_string(&self.nets)
            .unwrap_or_default()
            .hash(&mut h);
        let key = h.finish();
        if self.tex.is_none() || key != self.tex_key {
            let ghosts = self.ghosts();
            let img = render::render(
                pw,
                ph,
                vp,
                eye,
                self.solid.as_ref(),
                &ghosts,
                self.wireframe,
            );
            match &mut self.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => {
                    self.tex = Some(ui.ctx().load_texture(
                        "cena3d",
                        img,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
            self.tex_key = key;
        }
        if let Some(t) = &self.tex {
            painter.image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, Color32::from_gray(70)),
            StrokeKind::Inside,
        );
        painter.text(
            rect.left_top() + egui::vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            "3D",
            FontId::proportional(14.0),
            Color32::from_gray(210),
        );
        painter.text(
            rect.right_bottom() + egui::vec2(-6.0, -4.0),
            Align2::RIGHT_BOTTOM,
            "arrastar orbita · Shift move · roda zoom",
            FontId::proportional(11.0),
            Color32::from_gray(125),
        );
        if self.solid.is_none() && self.molds.is_empty() && rect.width() > 170.0 {
            let width = (rect.width() - 30.0).clamp(150.0, 360.0);
            let title = painter.layout(
                "Comece em 1 Componentes".into(),
                FontId::proportional(if width < 250.0 { 15.0 } else { 18.0 }),
                Color32::from_gray(228),
                width - 20.0,
            );
            let hint = painter.layout(
                "Importe um .fzz ou arraste uma peça para uma vista".into(),
                FontId::proportional(12.0),
                Color32::from_gray(170),
                width - 20.0,
            );
            let height = title.size().y + hint.size().y + 30.0;
            let card = Rect::from_center_size(rect.center(), egui::vec2(width, height));
            painter.rect_filled(card, 8.0, Color32::from_rgba_unmultiplied(22, 24, 27, 232));
            painter.rect_stroke(
                card,
                8.0,
                Stroke::new(1.0, Color32::from_gray(80)),
                StrokeKind::Inside,
            );
            let mut y = card.top() + 14.0;
            painter.galley(
                egui::pos2(card.center().x - title.size().x / 2.0, y),
                title.clone(),
                Color32::from_gray(228),
            );
            y += title.size().y + 7.0;
            painter.galley(
                egui::pos2(card.center().x - hint.size().x / 2.0, y),
                hint.clone(),
                Color32::from_gray(170),
            );
        }
        if let Some(s) = &self.solid {
            let (lo, hi) = s.bounds();
            let d = hi - lo;
            painter.text(
                rect.left_bottom() + egui::vec2(6.0, -4.0),
                Align2::LEFT_BOTTOM,
                format!(
                    "L {:.1} × P {:.1} × A {:.1} mm   {:.1} cm³",
                    d.x,
                    d.z,
                    d.y,
                    s.volume() / 1000.0
                ),
                FontId::monospace(12.0),
                Color32::from_gray(170),
            );
        }
    }

    fn cam_dir(&self) -> Vec3 {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        )
    }

    // ------------------------------------------------------------ painel
    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let before = self.project();
        let epoch = self.history_epoch;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Modelador 3D");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!self.undo.is_empty(), egui::Button::new("↶"))
                    .on_hover_text("Desfazer (Ctrl+Z)")
                    .clicked()
                {
                    self.do_undo();
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), egui::Button::new("↷"))
                    .on_hover_text("Refazer (Ctrl+Y)")
                    .clicked()
                {
                    self.do_redo();
                }
                if ui
                    .button("Salvar")
                    .on_hover_text("Salvar projeto (Ctrl+S)")
                    .clicked()
                {
                    self.save_project();
                }
            });
        });
        ui.small("Do componente à caixa pronta para imprimir.");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (tab, step, name, hint) in [
                (
                    Tab::Fritz,
                    "1",
                    "Componentes",
                    "Buscar, ver a prévia e posicionar as peças",
                ),
                (
                    Tab::Enc,
                    "2",
                    "Caixa",
                    "Gerar caixa, tampa, furos e encaixes",
                ),
                (
                    Tab::Print,
                    "3",
                    "Imprimir",
                    "Conferir medidas e exportar STL ou 3MF",
                ),
            ] {
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(format!("{step} {name}")).size(12.0))
                        .selected(self.tab == tab),
                );
                if response.clicked() {
                    self.tab = tab;
                }
                response.on_hover_text(hint);
            }
        });
        ui.horizontal(|ui| {
            ui.small("Ajustes:");
            ui.selectable_value(&mut self.tab, Tab::Draw, "Desenho");
            ui.selectable_value(&mut self.tab, Tab::Molds, "Moldes");
        });
        ui.horizontal(|ui| {
            if ui
                .button("Selecionar / mover")
                .on_hover_text("Arraste formas, componentes e grupos nas vistas")
                .clicked()
            {
                self.set_tool(Tool::Select);
            }
            if ui
                .button("Enquadrar")
                .on_hover_text("Mostrar todo o conteúdo nas quatro vistas")
                .clicked()
            {
                self.focus_content();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(self.tab)
            .show(ui, |ui| match self.tab {
                Tab::Draw => self.tab_draw(ui),
                Tab::Molds => self.tab_molds(ui),
                Tab::Fritz => self.tab_fritzing(ui),
                Tab::Enc => self.tab_enclosure(ui),
                Tab::Print => self.tab_print(ui),
            });
        // Um gesto de edição no painel também inclui moldes, conexões e parâmetros.
        if epoch == self.history_epoch
            && serde_json::to_vec(&before).ok() != serde_json::to_vec(&self.project()).ok()
        {
            if !self.sidebar_edit {
                self.undo.push(before);
                if self.undo.len() > 200 {
                    self.undo.remove(0);
                }
                self.redo.clear();
                self.history_epoch += 1;
            }
            self.sidebar_edit = true;
        }
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            self.sidebar_edit = false;
        }
    }

    fn tab_draw(&mut self, ui: &mut egui::Ui) {
        ui.label("Ferramenta");
        for (t, n) in [
            (Tool::Select, "Selecionar / mover"),
            (Tool::Rect, "Retângulo"),
            (Tool::Circle, "Círculo"),
            (Tool::Poly, "Linha / polígono"),
        ] {
            if ui.selectable_label(self.tool == t, n).clicked() {
                self.set_tool(t);
            }
        }
        ui.add_space(4.0);
        ui.label("Novas formas");
        ui.horizontal(|ui| {
            for op in [Op::Add, Op::Join, Op::Cut] {
                ui.selectable_value(&mut self.new_op, op, op.label());
            }
        });
        ui.small("Base: volume da peça · Une: pino/reforço · Corta: furo/recorte");
        ui.horizontal(|ui| {
            ui.label("Snap (mm)");
            ui.add(
                egui::DragValue::new(&mut self.snap)
                    .speed(0.1)
                    .range(0.0..=50.0),
            );
            ui.checkbox(&mut self.obj_snap, "Pontos");
        });
        ui.separator();
        self.shape_props(ui);
        ui.separator();
        ui.small("Retângulo/círculo: arrastar. Polígono: clique nos pontos; duplo clique, Enter ou clicar no 1º ponto fecha; Esc cancela.");
        ui.small(
            "2D: scroll = zoom, botão direito/meio = pan. 3D: arrastar = orbitar, Shift = pan.",
        );
        ui.small("Ctrl+Z desfaz, Ctrl+Y refaz, Del exclui, Ctrl+S salva.");
        ui.separator();
        ui.checkbox(&mut self.wireframe, "Wireframe no 3D");
        if ui.button("Centralizar câmera 3D").clicked() {
            if let Some(s) = &self.solid {
                let (lo, hi) = s.bounds();
                self.target = (lo + hi) / 2.0;
                self.dist = ((hi - lo).length() * 2.0).max(30.0);
            }
        }
        ui.separator();
        ui.label(&self.status);
    }

    fn shape_props(&mut self, ui: &mut egui::Ui) {
        let Some((k, i)) = self.selected else {
            ui.label("Nenhuma forma selecionada");
            return;
        };
        if i >= self.sk.view(k).len() {
            return;
        }
        ui.label(format!("Selecionada ({})", k.name()));
        let mut s = self.sk.view(k)[i].clone();
        let mut changed = false;
        let mut copy = false;
        let mut mirror = false;
        let mut delete = false;

        ui.horizontal(|ui| {
            for op in [Op::Add, Op::Join, Op::Cut] {
                if ui.selectable_value(&mut s.op, op, op.label()).changed() {
                    changed = true;
                    if op == Op::Join && s.span.is_none() {
                        s.span = Some(self.near_face_span(k));
                    }
                }
            }
        });

        // Profundidade (cego / une)
        let axis = k.depth_axis_name();
        match s.op {
            Op::Cut => {
                let mut blind = s.span.is_some();
                if ui
                    .checkbox(&mut blind, "Cego (só um trecho de profundidade)")
                    .changed()
                {
                    s.span = if blind {
                        Some(self.near_face_span(k))
                    } else {
                        None
                    };
                    changed = true;
                }
                ui.checkbox(&mut s.fit, "Aplicar folga do perfil na exportação")
                    .changed()
                    .then(|| changed = true);
            }
            Op::Join => {
                if s.span.is_none() {
                    s.span = Some(self.near_face_span(k));
                    changed = true;
                }
            }
            Op::Add => {}
        }
        if let Some((a, b)) = &mut s.span {
            ui.horizontal(|ui| {
                changed |= ui
                    .add(
                        egui::DragValue::new(a)
                            .speed(0.1)
                            .prefix(format!("{axis} de ")),
                    )
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(b).speed(0.1).prefix("até "))
                    .changed();
            });
        }

        // Cotas e cantos
        match &mut s.geom {
            Geometry::Rect { min, max, corner } => {
                let (mut w, mut h) = (max.x - min.x, max.y - min.y);
                let old_min = *min;
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(&mut min.x).speed(0.1).prefix("X "))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut min.y).speed(0.1).prefix("Y "))
                        .changed();
                });
                *max += *min - old_min;
                let (w0, h0) = (w, h);
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut w).speed(0.1).prefix("Larg "));
                    ui.add(egui::DragValue::new(&mut h).speed(0.1).prefix("Alt "));
                });
                if w != w0 || h != h0 {
                    max.x = min.x + w;
                    max.y = min.y + h;
                    changed = true;
                }
                ui.horizontal(|ui| {
                    changed |= ui
                        .selectable_value(&mut corner.chamfer, false, "Raio")
                        .changed();
                    changed |= ui
                        .selectable_value(&mut corner.chamfer, true, "Chanfro")
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut corner.size)
                                .speed(0.1)
                                .range(0.0..=500.0)
                                .suffix(" mm"),
                        )
                        .changed();
                });
            }
            Geometry::Circle { center, radius } => {
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(&mut center.x).speed(0.1).prefix("X "))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut center.y).speed(0.1).prefix("Y "))
                        .changed();
                });
                let mut d = *radius * 2.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut d)
                            .speed(0.1)
                            .prefix("Diâmetro ")
                            .range(0.1..=5000.0),
                    )
                    .changed()
                {
                    *radius = d / 2.0;
                    changed = true;
                }
            }
            Geometry::Poly { pts, corners } => {
                corners.resize(pts.len(), Corner::default());
                ui.small("Vértices: X, Y, raio/chanfro (C = chanfro)");
                for (p, c) in pts.iter_mut().zip(corners.iter_mut()) {
                    ui.horizontal(|ui| {
                        changed |= ui.add(egui::DragValue::new(&mut p.x).speed(0.1)).changed();
                        changed |= ui.add(egui::DragValue::new(&mut p.y).speed(0.1)).changed();
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut c.size)
                                    .speed(0.1)
                                    .range(0.0..=500.0),
                            )
                            .changed();
                        changed |= ui.checkbox(&mut c.chamfer, "C").changed();
                    });
                }
            }
        }

        // Copiar em matriz / espelhar / excluir
        ui.separator();
        ui.label("Copiar (matriz)");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.copy_dx)
                    .speed(0.1)
                    .prefix("dx "),
            );
            ui.add(
                egui::DragValue::new(&mut self.copy_dy)
                    .speed(0.1)
                    .prefix("dy "),
            );
            ui.add(
                egui::DragValue::new(&mut self.copy_n)
                    .range(1..=100)
                    .prefix("× "),
            );
        });
        copy |= ui.button("Copiar").clicked();
        ui.label("Espelhar (cria cópia)");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.mirror_vertical, true, "eixo X =");
            ui.selectable_value(&mut self.mirror_vertical, false, "eixo Y =");
            ui.add(
                egui::DragValue::new(&mut self.mirror_at)
                    .speed(0.1)
                    .suffix(" mm"),
            );
        });
        mirror |= ui.button("Espelhar").clicked();
        delete |= ui.button("Excluir (Del)").clicked();

        if changed {
            // um gesto de edição = um passo de desfazer
            if !self.panel_edit_active {
                self.push_undo();
                self.panel_edit_active = true;
            }
            self.sk.view_mut(k)[i] = s.clone();
            self.dirty = true;
        } else if !ui.input(|i| i.pointer.any_down()) {
            self.panel_edit_active = false;
        }

        if copy {
            self.push_undo();
            let group = self.group_shapes(k, i);
            for n in 1..=self.copy_n {
                self.next_group += 1;
                let delta = Vec2::new(self.copy_dx, self.copy_dy) * n as f32;
                let world = match k {
                    ViewKind::Top => Vec3::new(delta.x, 0.0, -delta.y),
                    ViewKind::Front => Vec3::new(delta.x, delta.y, 0.0),
                    ViewKind::Right => Vec3::new(0.0, delta.y, -delta.x),
                };
                for (view, _, original) in &group {
                    let mut c = original.clone();
                    c.translate(view_point(*view, world));
                    c.span = c
                        .span
                        .map(|(a, b)| (a + world[view.depth_axis()], b + world[view.depth_axis()]));
                    c.group = self.next_group;
                    c.auto = false;
                    self.sk.view_mut(*view).push(c);
                }
            }
            self.selected = Some((k, self.sk.view(k).len() - 1));
            self.dirty = true;
        }
        if mirror {
            self.push_undo();
            self.next_group += 1;
            let group = self.group_shapes(k, i);
            let (axis, at) = match (k, self.mirror_vertical) {
                (ViewKind::Top, true) | (ViewKind::Front, true) => (0, self.mirror_at),
                (ViewKind::Front, false) | (ViewKind::Right, false) => (1, self.mirror_at),
                _ => (2, -self.mirror_at),
            };
            for (view, _, original) in group {
                let mut m = if view.depth_axis() == axis {
                    original.clone()
                } else {
                    let vertical = matches!(
                        (view, axis),
                        (ViewKind::Front, 0) | (ViewKind::Top, 0) | (ViewKind::Right, 2)
                    );
                    original.mirrored(vertical, if axis == 2 { -at } else { at })
                };
                if view.depth_axis() == axis {
                    m.span = m.span.map(|(a, b)| (2.0 * at - b, 2.0 * at - a));
                }
                m.group = self.next_group;
                m.auto = false;
                self.sk.view_mut(view).push(m);
            }
            self.selected = Some((k, self.sk.view(k).len() - 1));
            self.dirty = true;
        }
        if delete {
            self.delete_selected();
        }
    }

    fn tab_molds(&mut self, ui: &mut egui::Ui) {
        ui.label("Moldes servem só de referência (não são exportados).");
        ui.separator();
        ui.label("Biblioteca");
        let name = self
            .library
            .get(self.lib_idx)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("lib")
            .selected_text(name)
            .width(220.0)
            .show_ui(ui, |ui| {
                for (i, c) in self.library.iter().enumerate() {
                    ui.selectable_value(&mut self.lib_idx, i, &c.name);
                }
            });
        let drag =
            ui.add(egui::Label::new("↗ Arraste o componente para uma vista").sense(Sense::drag()));
        drag.dnd_set_drag_payload(DragPayload::Library(self.lib_idx));
        ui.horizontal(|ui| {
            if ui.button("Adicionar ao projeto").clicked() {
                if let Some(c) = self.library.get(self.lib_idx).cloned() {
                    self.molds.push(PlacedMold::new(c));
                    self.sel_mold = Some(self.molds.len() - 1);
                }
            }
            if ui.button("Componente em branco").clicked() {
                self.molds.push(PlacedMold::new(mold::custom_component(
                    "Novo componente",
                    Vec3::new(40.0, 10.0, 30.0),
                )));
                self.sel_mold = Some(self.molds.len() - 1);
            }
        });
        ui.label("Importar STL como molde");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.stl_path);
            if ui.button("Importar").clicked() {
                match mold::load_stl(&self.stl_path) {
                    Ok((size, mesh)) => {
                        let name = std::path::Path::new(&self.stl_path)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or("STL".into());
                        let mut c = mold::custom_component(&name, size);
                        c.stl_path = Some(self.stl_path.clone());
                        c.mesh = Some(std::rc::Rc::new(mesh));
                        self.molds.push(PlacedMold::new(c));
                        self.sel_mold = Some(self.molds.len() - 1);
                        self.status = format!(
                            "STL importado: {name} ({:.1}×{:.1}×{:.1} mm)",
                            size.x, size.z, size.y
                        );
                    }
                    Err(e) => self.status = format!("Erro ao importar STL: {e}"),
                }
            }
        });
        ui.separator();
        ui.label("No projeto");
        for i in 0..self.molds.len() {
            let n = self.molds[i].comp.name.clone();
            if ui.selectable_label(self.sel_mold == Some(i), n).clicked() {
                self.sel_mold = Some(i);
            }
        }
        let Some(mi) = self.sel_mold.filter(|&i| i < self.molds.len()) else {
            ui.separator();
            ui.label(&self.status);
            return;
        };
        ui.separator();
        let mut remove = false;
        let mut cut_requests: Vec<(ViewKind, Vec2, Vec2, (f32, f32))> = vec![];
        {
            let wall = self.cut_depth;
            let m = &mut self.molds[mi];
            ui.text_edit_singleline(&mut m.comp.name);
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut m.pos.x).speed(0.2).prefix("X "));
                ui.add(egui::DragValue::new(&mut m.pos.y).speed(0.2).prefix("Y "));
                ui.add(egui::DragValue::new(&mut m.pos.z).speed(0.2).prefix("Z "));
            });
            ui.small("Posição = canto mínimo do corpo (Y = altura, Z = profundidade)");
            ui.horizontal(|ui| {
                if ui.button("Girar 90°").clicked() {
                    m.rot = (m.rot + 1) % 4;
                }
                ui.checkbox(&mut m.visible, "Visível");
                remove = ui.button("Remover").clicked();
            });
            if m.comp.mesh.is_none() {
                ui.label(if m.comp.source.is_some() {
                    "Pegada PCB e altura (editáveis)"
                } else {
                    "Tamanho do corpo (editável)"
                });
                if m.comp.height_guessed {
                    ui.small("Altura estimada: confira com o componente físico.");
                }
                ui.checkbox(&mut m.comp.height_guessed, "Altura ainda não conferida");
                ui.checkbox(&mut m.comp.port, "Criar abertura na parede mais próxima");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut m.comp.size.x)
                            .speed(0.1)
                            .range(0.1..=2000.0)
                            .prefix("C "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut m.comp.size.y)
                            .speed(0.1)
                            .range(0.1..=2000.0)
                            .prefix("A "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut m.comp.size.z)
                            .speed(0.1)
                            .range(0.1..=2000.0)
                            .prefix("P "),
                    );
                });
            } else {
                let s = m.comp.size;
                ui.label(format!("STL: {:.1} × {:.1} × {:.1} mm", s.x, s.z, s.y));
            }
            if !m.comp.connectors.is_empty() {
                ui.separator();
                ui.label("Conectores → criar recorte");
                ui.add(
                    egui::DragValue::new(&mut self.cut_depth)
                        .speed(0.1)
                        .range(1.0..=50.0)
                        .prefix("Profundidade "),
                );
                ui.small("O recorte é cego: 4 mm para fora e a profundidade acima para dentro da face do conector.");
                for c in &m.comp.connectors {
                    if ui.button(format!("Recorte: {}", c.name)).clicked() {
                        let kind = m.connector_view(c);
                        let (lo, hi) = m.world_box(c.min, c.max);
                        let (a, b) = view_rect(kind, lo, hi);
                        let ax = kind.depth_axis();
                        let dir = {
                            let mut d = c.face.dir();
                            for _ in 0..m.rot % 4 {
                                d = Vec3::new(d.z, d.y, -d.x);
                            }
                            d[ax]
                        };
                        let span = if dir > 0.0 {
                            (hi[ax] - wall, hi[ax] + 4.0)
                        } else {
                            (lo[ax] - 4.0, lo[ax] + wall)
                        };
                        cut_requests.push((kind, a, b, span));
                    }
                }
            }
            if ui.button("Salvar na biblioteca (moldes/*.json)").clicked() {
                let _ = std::fs::create_dir_all("moldes");
                let file = format!("moldes/{}.json", m.comp.name.replace(['/', ' ', '"'], "_"));
                self.status = match serde_json::to_string_pretty(&m.comp)
                    .map_err(|e| e.to_string())
                    .and_then(|s| std::fs::write(&file, s).map_err(|e| e.to_string()))
                {
                    Ok(_) => format!("Salvo em {file} (aparece na biblioteca na próxima abertura)"),
                    Err(e) => format!("Erro: {e}"),
                };
            }
        }
        if let Some(source) = self.molds[mi].comp.source.clone() {
            if ui.button("Ver aparência e esquema no Fritzing").clicked() {
                if let Some(i) = self.fz_index.parts.iter().position(|p| p.id == source) {
                    self.select_fz_part(i);
                    self.fz_query = self.fz_index.parts[i].title.clone();
                    self.fz_results = self.fz_index.search(&self.fz_query, 80);
                    self.tab = Tab::Fritz;
                    self.status = format!("Prévia de {}", self.fz_index.parts[i].title);
                } else {
                    self.status =
                        "A peça original não está na biblioteca Fritzing indexada.".into();
                }
            }
        }
        for (kind, a, b, span) in cut_requests {
            let mut s = Shape::new(
                Geometry::Rect {
                    min: a,
                    max: b,
                    corner: Corner::default(),
                },
                Op::Cut,
            );
            s.span = Some(span);
            self.add_shape(kind, s);
        }
        if remove {
            self.molds.remove(mi);
            self.sel_mold = None;
        }
        ui.separator();
        ui.label(&self.status);
    }

    fn tab_print(&mut self, ui: &mut egui::Ui) {
        ui.label("Perfil de impressão");
        let mut reset = false;
        egui::ComboBox::from_id_salt("printer")
            .selected_text(self.profile.printer.name())
            .width(220.0)
            .show_ui(ui, |ui| {
                for p in Printer::ALL {
                    reset |= ui
                        .selectable_value(&mut self.profile.printer, p, p.name())
                        .changed();
                }
            });
        egui::ComboBox::from_id_salt("nozzle")
            .selected_text(format!("Bico {} mm", self.profile.nozzle))
            .show_ui(ui, |ui| {
                for n in NOZZLES {
                    reset |= ui
                        .selectable_value(&mut self.profile.nozzle, n, format!("{n} mm"))
                        .changed();
                }
            });
        egui::ComboBox::from_id_salt("material")
            .selected_text(self.profile.material.name())
            .show_ui(ui, |ui| {
                for m in Material::ALL {
                    reset |= ui
                        .selectable_value(&mut self.profile.material, m, m.name())
                        .changed();
                }
            });
        if reset {
            self.profile.reset_to_defaults();
        }
        ui.small(
            "Valores sugeridos (regra prática). Ajuste após um teste de encaixe na sua impressora.",
        );
        ui.add(
            egui::DragValue::new(&mut self.profile.clearance)
                .speed(0.01)
                .range(0.0..=1.0)
                .prefix("Folga por lado ")
                .suffix(" mm"),
        );
        ui.add(
            egui::DragValue::new(&mut self.profile.shrink_pct)
                .speed(0.05)
                .range(0.0..=5.0)
                .prefix("Encolhimento ")
                .suffix(" %"),
        );
        ui.add(
            egui::DragValue::new(&mut self.profile.min_wall)
                .speed(0.05)
                .range(0.2..=10.0)
                .prefix("Parede mínima ")
                .suffix(" mm"),
        );
        if self.profile.printer == Printer::Custom {
            ui.horizontal(|ui| {
                for (k, n) in ["X ", "Y ", "Z "].iter().enumerate() {
                    ui.add(egui::DragValue::new(&mut self.profile.volume[k]).prefix(*n));
                }
            });
        } else {
            let v = self.profile.volume;
            ui.label(format!("Mesa: {} × {} × {} mm", v[0], v[1], v[2]));
        }
        if ui.button("Restaurar valores sugeridos").clicked() {
            self.profile.reset_to_defaults();
        }
        ui.checkbox(
            &mut self.profile.apply_on_export,
            "Aplicar folga e encolhimento ao exportar",
        );
        ui.checkbox(
            &mut self.flip_print,
            "Virar 180° ao exportar (tampa: lado plano na mesa)",
        );
        ui.small(
            "A folga aumenta só as formas 'Corta' (furos e recortes). O desenho nominal não muda.",
        );
        ui.small(format!(
            "Recomendado: paredes ≥ {:.2} mm para {}",
            self.profile.min_wall,
            self.profile.summary()
        ));

        if let Some(s) = &self.solid {
            let (lo, hi) = s.bounds();
            let d = hi - lo;
            let v = self.profile.volume;
            let ok = d.x <= v[0] && d.z <= v[1] && d.y <= v[2];
            ui.separator();
            ui.label(format!(
                "Peça: {:.1} × {:.1} × {:.1} mm (L × P × A)",
                d.x, d.z, d.y
            ));
            ui.colored_label(
                if ok {
                    Color32::from_rgb(120, 220, 120)
                } else {
                    Color32::from_rgb(255, 110, 110)
                },
                if ok {
                    "Cabe na mesa da impressora"
                } else {
                    "NÃO cabe na mesa da impressora"
                },
            );
        }

        ui.separator();
        ui.label("Exportar (mm, Z para cima)");
        ui.horizontal(|ui| {
            ui.label("Nome:");
            ui.text_edit_singleline(&mut self.file);
        });
        ui.horizontal(|ui| {
            if ui.button("Exportar STL").clicked() {
                self.export(false);
            }
            if ui.button("Exportar 3MF").clicked() {
                self.export(true);
            }
        });
        ui.separator();
        ui.label("Projeto");
        ui.text_edit_singleline(&mut self.project_path);
        ui.horizontal(|ui| {
            if ui.button("Salvar").clicked() {
                self.save_project();
            }
            if ui.button("Abrir").clicked() {
                self.load_project();
            }
        });
        ui.separator();
        ui.label(&self.status);
    }
}

impl App {
    fn content_box(&self) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for m in self.molds.iter().filter(|m| m.visible) {
            let (a, b) = m.body_box();
            lo = lo.min(a);
            hi = hi.max(b);
            any = true;
        }
        if let Some(s) = &self.solid {
            let (a, b) = s.bounds();
            lo = lo.min(a);
            hi = hi.max(b);
            any = true;
        }
        any.then_some((lo, hi))
    }

    fn focus_content(&mut self) {
        self.focus = [true; 3];
        if let Some((lo, hi)) = self.content_box() {
            self.target = (lo + hi) / 2.0;
            self.dist = ((hi - lo).length() * 2.0).max(60.0);
        }
    }

    fn poll_index(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.fz_rx else { return };
        match rx.try_recv() {
            Ok(idx) => {
                self.status = format!("Biblioteca Fritzing pronta: {} peças", idx.parts.len());
                self.fz_index = idx;
                self.preview_cache.clear();
                self.fz_results = self.fz_index.search(&self.fz_query, 80);
                self.fz_sel = None;
                self.fz_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(150))
            }
            Err(mpsc::TryRecvError::Disconnected) => self.fz_rx = None,
        }
    }

    fn start_index(&mut self) {
        let d = expand_path(&self.fz_dir);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fritzing::scan(&d));
        });
        self.preview_cache.clear();
        self.fz_rx = Some(rx);
    }

    fn enc_state_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.mold_key().hash(&mut h);
        serde_json::to_string(&self.enc)
            .unwrap_or_default()
            .hash(&mut h);
        (self.enc_part as u8).hash(&mut h);
        h.finish().max(1)
    }

    fn generate_enclosure(&mut self, part: enclosure::Part, record_undo: bool) {
        match enclosure::generate(&self.molds, &self.enc, part, self.next_group) {
            Err(e) => self.status = e,
            Ok(g) => {
                if record_undo {
                    self.push_undo();
                }
                if part != self.enc_part {
                    std::mem::swap(&mut self.sk, &mut self.other_sk);
                }
                for v in &mut self.sk.views {
                    v.retain(|s| !s.auto);
                }
                self.next_group = g.next_group;
                for (v, s) in g.shapes {
                    self.sk.view_mut(v).push(s);
                }
                self.selected = None;
                self.enc_part = part;
                self.flip_print = part == enclosure::Part::Lid;
                self.enc_key = self.enc_state_key();
                self.dirty = true;
                self.assembly_key = 0;
                if let Ok(l) = enclosure::layout(&self.molds, &self.enc) {
                    let d = l.out_max - l.out_min;
                    let h = if part == enclosure::Part::Lid {
                        self.enc.lid + self.enc.lip_h
                    } else {
                        d.y
                    };
                    self.status = format!(
                        "{} gerada: {:.1} × {:.1} × {:.1} mm{}",
                        if part == enclosure::Part::Base {
                            "Caixa"
                        } else {
                            "Tampa"
                        },
                        d.x,
                        d.z,
                        h,
                        if part == enclosure::Part::Lid {
                            " (vira 180° ao exportar)"
                        } else {
                            ""
                        }
                    );
                }
            }
        }
    }

    fn clear_generated(&mut self) {
        self.push_undo();
        for v in &mut self.sk.views {
            v.retain(|s| !s.auto);
        }
        self.enc_key = 0;
        self.selected = None;
        self.dirty = true;
        self.assembly = false;
    }

    fn place_feature_at(&mut self, kind: ViewKind, at: Vec2) {
        let fp = enclosure::FeatureParams {
            screw_d: self.enc.screw_d,
            mode: self.enc.screw_mode,
            post_wall: self.enc.post_wall,
            post_h: self.feat_post_h,
            pilot_depth: self.enc.pilot_depth,
            base_y: self.feat_base_y,
            near: self.near_face_span(kind).1,
        };
        self.next_group += 1;
        match enclosure::place_feature(kind, at, self.feature, &fp, self.next_group) {
            Ok(shapes) => {
                self.push_undo();
                for s in shapes {
                    self.sk.view_mut(kind).push(s);
                }
                self.selected = Some((kind, self.sk.view(kind).len() - 1));
                self.dirty = true;
                self.status = format!(
                    "{} colocado em ({:.1}, {:.1})",
                    self.feature.label(),
                    at.x,
                    at.y
                );
            }
            Err(e) => self.status = e,
        }
    }

    /// Adiciona uma peça do Fritzing ao projeto.
    ///
    /// `at` é a posição do canto mínimo do molde no espaço do modelo. Quando
    /// vem de um drop numa vista, a posição já chega centralizada no cursor;
    /// sem posição, a peça entra ao lado do conteúdo existente.
    fn add_fz_part(&mut self, i: usize, height: Option<f32>, at: Option<Vec3>) -> Option<usize> {
        let part = &self.fz_index.parts[i];
        let Some(mut c) = fritzing::to_component(part) else {
            self.status = "Peça sem footprint de PCB: não dá para medir".into();
            return None;
        };
        if let Some(h) = height {
            // O campo começa com a altura estimada; só deixa de ser "não
            // conferida" quando o valor realmente difere da estimativa.
            let guess = fritzing::guess_height(&part.title, &part.family, &part.package);
            c.size.y = h;
            c.height_guessed = (h - guess).abs() < 0.05;
        }
        let mut m = PlacedMold::new(c);
        m.pos = at.unwrap_or_else(|| {
            self.content_box_molds()
                .map(|(_, hi)| Vec3::new(hi.x + 5.0, 0.0, 0.0))
                .unwrap_or(Vec3::ZERO)
        });
        self.status = format!(
            "Adicionado: {} ({:.1} × {:.1} × {:.1} mm)",
            m.comp.name, m.comp.size.x, m.comp.size.z, m.comp.size.y
        );
        self.molds.push(m);
        self.tool = Tool::Select;
        self.sel_mold = Some(self.molds.len() - 1);
        if at.is_none() {
            self.focus_content();
        }
        Some(self.molds.len() - 1)
    }

    /// Importa um `.fzpz` avulso para a biblioteca, mantendo o pacote para a
    /// próxima abertura. Usado pelo botão e pelo drop externo de arquivos.
    fn import_fz_part_file(&mut self) {
        match fritzing::load_fzpz(&expand_path(&self.fz_path)) {
            Ok(parts) => {
                if parts.is_empty() {
                    self.status = "Nenhuma peça encontrada no .fzpz".into();
                    return;
                }
                let n = parts.len();
                let first = parts[0].title.clone();
                for p in parts {
                    self.fz_index.add(p);
                }
                self.preview_cache.clear();
                self.fz_query = first;
                self.fz_results = self.fz_index.search(&self.fz_query, 80);
                self.fz_sel = None;
                self.status = format!("{n} peça(s) importada(s) do .fzpz");
                if let Err(e) =
                    fritzing::keep_package(&expand_path(&self.fz_path), &expand_path(&self.fz_dir))
                {
                    self.status += &format!("; não foi possível guardar o pacote: {e}");
                }
            }
            Err(e) => self.status = format!("Erro: {e}"),
        }
    }

    fn content_box_molds(&self) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for m in &self.molds {
            let (a, b) = m.body_box();
            lo = lo.min(a);
            hi = hi.max(b);
            any = true;
        }
        any.then_some((lo, hi))
    }

    fn select_fz_part(&mut self, i: usize) {
        if let Some(p) = self.fz_index.parts.get(i) {
            self.fz_sel = Some(i);
            self.fz_height = fritzing::guess_height(&p.title, &p.family, &p.package);
        }
    }

    fn preview_texture(
        &mut self,
        ctx: &egui::Context,
        part: usize,
        kind: fritzing::PreviewKind,
    ) -> Option<egui::TextureHandle> {
        let (key, svg) = {
            let p = self.fz_index.parts.get(part)?;
            ((p.id.clone(), kind), p.preview_svg(kind))
        };
        if let Some(texture) = self.preview_cache.get(&key) {
            return Some(texture.clone());
        }
        let svg = svg?;
        let pixels = fritzing::render_svg(&svg, FZ_PREVIEW_W, FZ_PREVIEW_H, [247, 245, 239, 255])?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [FZ_PREVIEW_W as usize, FZ_PREVIEW_H as usize],
            &pixels,
        );
        let texture = ctx.load_texture(
            format!("fz-preview-{}-{kind:?}", key.0),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.preview_cache.insert(key, texture.clone());
        Some(texture)
    }

    fn fz_preview(
        &mut self,
        ui: &mut egui::Ui,
        part: usize,
        kind: fritzing::PreviewKind,
        width: f32,
        height: f32,
    ) {
        let texture = self.preview_texture(ui.ctx(), part, kind);
        egui::Frame::new()
            .fill(Color32::from_rgb(247, 245, 239))
            .corner_radius(6.0)
            .inner_margin(3.0)
            .show(ui, |ui| {
                ui.set_width(width);
                if let Some(texture) = texture {
                    let response = ui.add(
                        egui::Image::new(&texture)
                            .fit_to_exact_size(egui::vec2(width, height))
                            .corner_radius(3.0)
                            .sense(egui::Sense::click()),
                    );
                    if response.clicked() {
                        self.preview_large = Some((part, kind));
                    }
                    response.on_hover_text("Clique para ampliar");
                } else {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "Sem imagem",
                        FontId::proportional(12.0),
                        Color32::from_gray(105),
                    );
                }
            });
    }

    fn preview_window(&mut self, ctx: &egui::Context) {
        let Some((part, mut kind)) = self.preview_large else {
            return;
        };
        let (title, available) = {
            let Some(p) = self.fz_index.parts.get(part) else {
                self.preview_large = None;
                return;
            };
            (
                p.title.clone(),
                fritzing::PreviewKind::ALL
                    .into_iter()
                    .filter(|&k| p.has_preview(k))
                    .collect::<Vec<_>>(),
            )
        };
        let mut open = true;
        let screen = ctx.content_rect();
        let default_w = (screen.width() - 40.0).clamp(320.0, 680.0);
        let default_h = (screen.height() - 40.0).clamp(300.0, 520.0);
        egui::Window::new(format!("Prévia — {title}"))
            .id(egui::Id::unique("preview_large"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([default_w, default_h])
            .max_width((screen.width() - 16.0).max(320.0))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in &available {
                        if ui.selectable_label(kind == *k, k.label()).clicked() {
                            kind = *k;
                            self.preview_large = Some((part, kind));
                        }
                    }
                });
                ui.small(kind.description());
                let avail_h = ui.available_height();
                let max_h = if avail_h.is_finite() && avail_h > 120.0 {
                    avail_h - 16.0
                } else {
                    560.0
                };
                let mut width = ui.available_width().max(200.0);
                let mut height = width / FZ_PREVIEW_ASPECT;
                if height > max_h {
                    height = max_h;
                    width = height * FZ_PREVIEW_ASPECT;
                }
                self.fz_preview(ui, part, kind, width, height);
            });
        if !open {
            self.preview_large = None;
        }
    }

    fn import_fz_project(&mut self) {
        match fritzing::import_fzz(&expand_path(&self.fz_proj), &self.fz_index) {
            Ok(mut imp) => {
                self.push_undo();
                if self.fz_replace {
                    self.molds.clear();
                    self.nets.clear();
                    for v in self
                        .sk
                        .views
                        .iter_mut()
                        .chain(self.other_sk.views.iter_mut())
                    {
                        v.retain(|s| !s.auto);
                    }
                }
                // Instâncias de projetos diferentes nunca devem compartilhar a mesma rede.
                let prefix = format!("{}:", self.history_epoch);
                for m in &mut imp.molds {
                    if !m.instance.is_empty() {
                        m.instance = format!("{prefix}{}", m.instance);
                    }
                }
                for n in &mut imp.nets {
                    for t in &mut n.terminals {
                        t.instance = format!("{prefix}{}", t.instance);
                    }
                }
                let n = imp.molds.len();
                self.molds.extend(imp.molds);
                let net_count = imp.nets.len();
                self.nets.extend(imp.nets);
                self.tool = Tool::Select;
                self.sel_mold = None;
                let mut msg = format!("Projeto importado: {n} componentes");
                if let Some((w, h)) = imp.board {
                    msg += &format!(", placa {w:.1}×{h:.1} mm, {} furos de fixação", imp.holes);
                } else {
                    msg += ", sem placa PCB (usei só as peças)";
                }
                msg += &format!(
                    ", {net_count} redes elétricas ({} segmentos de fio), {} itens gráficos omitidos",
                    imp.wires, imp.skipped
                );
                if !imp.missing.is_empty() {
                    msg += &format!(
                        ". Pegada desconhecida (bloco provisório 8×8 mm): {}",
                        imp.missing.join(", ")
                    );
                }
                self.import_report = msg.clone();
                self.status = msg;
                self.focus_content();
                if self.fz_make_box {
                    self.generate_enclosure(enclosure::Part::Base, false);
                    self.focus_content();
                }
            }
            Err(e) => self.status = format!("Erro ao importar: {e}"),
        }
    }

    fn tab_fritzing(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Componentes");
            if self.fz_rx.is_some() {
                ui.spinner();
            }
        });
        ui.small(
            "Busque, confira a aparência e o esquema elétrico, depois arraste para uma vista.",
        );
        ui.add_space(4.0);

        egui::CollapsingHeader::new("Abrir projeto Fritzing (.fzz)")
            .default_open(self.molds.is_empty() && self.fz_proj.is_empty())
            .show(ui, |ui| {
                ui.small("Traz a placa, as peças e as conexões elétricas de um projeto Fritzing.");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fz_proj)
                        .hint_text("caminho do projeto .fzz")
                        .desired_width(f32::INFINITY),
                );
                ui.checkbox(&mut self.fz_replace, "Substituir os moldes atuais");
                ui.checkbox(
                    &mut self.fz_make_box,
                    "Gerar a caixa ao redor automaticamente",
                );
                if ui
                    .add_enabled(
                        self.fz_rx.is_none(),
                        egui::Button::new("Importar projeto e montar"),
                    )
                    .clicked()
                {
                    self.import_fz_project();
                }
                ui.small("Exemplos em ~/.local/share/modelador3d/exemplos/sketches/core/");
            });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Buscar peça").strong());
            if self.fz_rx.is_some() {
                ui.small("indexando a biblioteca…");
            } else {
                ui.small(format!("{} peças disponíveis", self.fz_index.parts.len()));
            }
        });
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 62.0).max(120.0);
            let edit = ui.add_sized(
                [width, 24.0],
                egui::TextEdit::singleline(&mut self.fz_query).hint_text("ESP32, sensor, display…"),
            );
            if edit.changed() {
                self.fz_results = self.fz_index.search(&self.fz_query, 80);
            }
            if ui.button("Limpar").clicked() {
                self.fz_query.clear();
                self.fz_results = self.fz_index.search("", 80);
                self.fz_sel = None;
            }
        });
        if self.fz_query.is_empty() && self.fz_results.is_empty() && !self.fz_index.parts.is_empty()
        {
            self.fz_results = self.fz_index.search("", 80);
        }
        if self.fz_sel.is_none() {
            if let Some(&i) = self.fz_results.first() {
                self.select_fz_part(i);
            }
        }
        ui.small(format!(
            "{} resultado(s). Clique para ver a prévia; arraste a peça para uma vista.",
            self.fz_results.len()
        ));
        let rows: Vec<(usize, String, String)> = self
            .fz_results
            .iter()
            .map(|&i| {
                let p = &self.fz_index.parts[i];
                let (w, d) = p.size_mm.unwrap_or((0.0, 0.0));
                let detail = if p.family.is_empty() {
                    format!("{w:.1} × {d:.1} mm")
                } else {
                    format!("{} · {w:.1} × {d:.1} mm", p.family)
                };
                (i, p.title.clone(), detail)
            })
            .collect();
        let mut add_req: Option<usize> = None;
        let mut new_sel: Option<usize> = None;
        egui::Frame::new()
            .fill(Color32::from_gray(24))
            .corner_radius(6.0)
            .inner_margin(4.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(185.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, title, detail) in &rows {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("+")
                                    .on_hover_text("Adicionar ao projeto")
                                    .clicked()
                                {
                                    add_req = Some(*i);
                                }
                                let width = (ui.available_width() - 2.0).max(100.0);
                                let response = ui.add_sized(
                                    [width, 34.0],
                                    egui::Button::new(
                                        egui::RichText::new(format!("{title}\n{detail}"))
                                            .size(12.0),
                                    )
                                    .selected(self.fz_sel == Some(*i))
                                    .sense(Sense::click_and_drag()),
                                );
                                response.dnd_set_drag_payload(DragPayload::Fritzing(*i));
                                if response.clicked() {
                                    new_sel = Some(*i);
                                }
                            });
                        }
                    });
            });
        if let Some(i) = new_sel {
            self.select_fz_part(i);
        }
        if let Some(i) = add_req {
            self.add_fz_part(i, None, None);
        }

        if let Some(i) = self.fz_sel.filter(|&i| i < self.fz_index.parts.len()) {
            let p = self.fz_index.parts[i].clone();
            ui.add_space(6.0);
            let mut add = false;
            egui::Frame::new()
                .fill(Color32::from_gray(26))
                .corner_radius(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(&p.title).strong().size(15.0));
                    if !p.family.is_empty() || !p.package.is_empty() {
                        let sep = if p.family.is_empty() || p.package.is_empty() {
                            ""
                        } else {
                            " · "
                        };
                        ui.small(format!("{}{sep}{}", p.family, p.package));
                    }
                    ui.add_space(4.0);
                    let appearance = if p.has_preview(fritzing::PreviewKind::Breadboard) {
                        fritzing::PreviewKind::Breadboard
                    } else if p.has_preview(fritzing::PreviewKind::Icon) {
                        fritzing::PreviewKind::Icon
                    } else {
                        fritzing::PreviewKind::Pcb
                    };
                    let schematic = if p.has_preview(fritzing::PreviewKind::Schematic) {
                        fritzing::PreviewKind::Schematic
                    } else {
                        fritzing::PreviewKind::Pcb
                    };
                    let gap = 6.0;
                    // Cada prévia tem 3 px de margem interna em cada lado.
                    let width = ((ui.available_width() - gap - 12.0) / 2.0).max(80.0);
                    let preview_h = width / FZ_PREVIEW_ASPECT;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.vertical(|ui| {
                            ui.small("Aparência")
                                .on_hover_text(fritzing::PreviewKind::Breadboard.description());
                            self.fz_preview(ui, i, appearance, width, preview_h);
                        });
                        ui.vertical(|ui| {
                            ui.small("Esquema elétrico")
                                .on_hover_text(fritzing::PreviewKind::Schematic.description());
                            self.fz_preview(ui, i, schematic, width, preview_h);
                        });
                    });
                    if !p.has_preview(fritzing::PreviewKind::Breadboard)
                        && !p.has_preview(fritzing::PreviewKind::Icon)
                    {
                        ui.small("Sem imagem de aparência nesta peça; mostrando a pegada PCB.");
                    }
                    if !p.has_preview(fritzing::PreviewKind::Schematic) {
                        ui.small("Sem esquema elétrico nesta peça; mostrando a pegada PCB.");
                    }
                    if let Some((w, d)) = p.size_mm {
                        ui.label(format!("Pegada PCB: {w:.1} × {d:.1} mm"));
                    }
                    if !p.tags.is_empty() {
                        let tags = p.tags.iter().take(6).cloned().collect::<Vec<_>>();
                        ui.small(format!("Tags: {}", tags.join(", ")));
                    }
                    let pins = p.pin_labels();
                    if !pins.is_empty() {
                        egui::CollapsingHeader::new(format!("Pinos ({})", pins.len())).show(
                            ui,
                            |ui| {
                                ui.small(pins.join(" · "));
                            },
                        );
                    }
                    let guess = fritzing::guess_height(&p.title, &p.family, &p.package);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Altura:");
                        ui.add(
                            egui::DragValue::new(&mut self.fz_height)
                                .speed(0.1)
                                .range(0.1..=500.0)
                                .suffix(" mm"),
                        );
                        if (self.fz_height - guess).abs() < 0.05 {
                            ui.small("(estimada — confira no físico)");
                        }
                    });
                    ui.horizontal(|ui| {
                        let button =
                            egui::Button::new(egui::RichText::new("Adicionar ao projeto").strong())
                                .fill(Color32::from_rgb(46, 104, 74));
                        if ui.add(button).clicked() {
                            add = true;
                        }
                        let drag = ui
                            .add(egui::Label::new("↗ Arraste para uma vista").sense(Sense::drag()));
                        drag.dnd_set_drag_payload(DragPayload::Fritzing(i));
                    });
                });
            if add {
                let h = self.fz_height;
                self.add_fz_part(i, Some(h), None);
            }
        } else if !self.fz_results.is_empty() {
            ui.small("Selecione uma peça na lista para ver a prévia.");
        }

        if !self.import_report.is_empty() {
            ui.separator();
            ui.small("Última importação:");
            ui.label(&self.import_report);
        }

        ui.separator();
        egui::CollapsingHeader::new("Importar peça (.fzpz)").show(ui, |ui| {
            ui.small("Adiciona uma peça avulsa à biblioteca e a mantém para a próxima abertura.");
            ui.add(
                egui::TextEdit::singleline(&mut self.fz_path)
                    .hint_text("caminho do arquivo .fzpz")
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Importar peça").clicked() {
                self.import_fz_part_file();
            }
        });

        egui::CollapsingHeader::new("Biblioteca e conexões").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Pasta:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fz_dir)
                        .desired_width(f32::INFINITY),
                );
            });
            if ui.button("Reindexar pasta").clicked() {
                self.start_index();
            }
            ui.small("A pasta precisa ter core/ e contrib/. As prévias usam os SVGs de breadboard, schematic, icon e pcb.");
            ui.checkbox(
                &mut self.show_nets,
                "Mostrar conexões elétricas em 2D e 3D",
            );
            ui.small("As linhas amarelas são conectividade lógica, não o caminho físico dos cabos.");
        });
        ui.separator();
        ui.label(&self.status);
    }

    fn tab_enclosure(&mut self, ui: &mut egui::Ui) {
        fn dv(ui: &mut egui::Ui, v: &mut f32, label: &str, lo: f32, hi: f32) -> bool {
            ui.add(
                egui::DragValue::new(v)
                    .speed(0.1)
                    .range(lo..=hi)
                    .prefix(label)
                    .suffix(" mm"),
            )
            .changed()
        }
        ui.label("Caixa ao redor dos componentes (aba Moldes / Fritzing)");
        match enclosure::layout(&self.molds, &self.enc) {
            Ok(l) => {
                let d = l.out_max - l.out_min;
                let cv = l.cav_max - l.cav_min;
                ui.small(format!(
                    "Externa: {:.1} × {:.1} × {:.1} mm   Interna: {:.1} × {:.1} × {:.1} mm",
                    d.x, d.z, d.y, cv.x, cv.z, cv.y
                ));
            }
            Err(_) => {
                ui.small("Nenhum componente ainda.");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Gerar caixa").clicked() {
                self.generate_enclosure(enclosure::Part::Base, true);
                self.focus_content();
            }
            if ui.button("Gerar tampa").clicked() {
                self.generate_enclosure(enclosure::Part::Lid, true);
                self.focus_content();
            }
            if ui.button("Remover gerado").clicked() {
                self.clear_generated();
            }
        });
        ui.checkbox(
            &mut self.enc_auto,
            "Atualizar sozinha ao mover componentes ou mudar medidas",
        );
        ui.checkbox(&mut self.assembly, "Ver caixa e tampa montadas");
        if self.assembly {
            ui.add(
                egui::Slider::new(&mut self.explosion, 0.0..=80.0).text("Separação da tampa (mm)"),
            );
        }
        ui.small("Caixa e tampa têm desenhos separados. Exportação: peça ativa. Regenerar substitui as formas automáticas.");
        ui.separator();

        egui::CollapsingHeader::new("Paredes e folgas")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.wall, "Parede ", 0.8, 10.0);
                    dv(ui, &mut self.enc.floor, "Piso ", 0.8, 10.0);
                });
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.lid, "Tampa ", 0.8, 10.0);
                    dv(ui, &mut self.enc.corner_r, "Raio canto ", 0.0, 30.0);
                });
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.gap, "Folga lateral ", 0.0, 20.0);
                    dv(ui, &mut self.enc.gap_top, "Folga topo ", 0.0, 30.0);
                });
                dv(
                    ui,
                    &mut self.enc.standoff_h,
                    "Altura dos suportes ",
                    0.0,
                    30.0,
                );
                ui.small(format!(
                    "Parede mínima do perfil: {:.2} mm",
                    self.profile.min_wall
                ));
                if self.enc.wall < self.profile.min_wall {
                    ui.colored_label(
                        Color32::from_rgb(255, 170, 60),
                        "Parede abaixo da mínima recomendada para o bico/material",
                    );
                }
            });
        egui::CollapsingHeader::new("Borda da tampa").show(ui, |ui| {
            ui.horizontal(|ui| {
                dv(ui, &mut self.enc.lip_h, "Altura ", 0.5, 20.0);
                dv(ui, &mut self.enc.lip_w, "Espessura ", 0.4, 5.0);
            });
            dv(ui, &mut self.enc.fit, "Folga de encaixe ", 0.0, 1.0);
        });
        egui::CollapsingHeader::new("Parafusos")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (n, d) in [("M2", 2.0), ("M2.5", 2.5), ("M3", 3.0), ("M4", 4.0)] {
                        if ui
                            .selectable_label((self.enc.screw_d - d).abs() < 1e-3, n)
                            .clicked()
                        {
                            self.enc.screw_d = d;
                        }
                    }
                    dv(ui, &mut self.enc.screw_d, "Ø ", 1.0, 10.0);
                });
                egui::ComboBox::from_id_salt("screwmode")
                    .selected_text(self.enc.screw_mode.label())
                    .show_ui(ui, |ui| {
                        for m in [ScrewMode::SelfTap, ScrewMode::Clearance, ScrewMode::Insert] {
                            ui.selectable_value(&mut self.enc.screw_mode, m, m.label());
                        }
                    });
                ui.small(format!(
                    "Furo piloto: Ø {:.1} mm   passante: Ø {:.1} mm",
                    enclosure::hole_diameter(self.enc.screw_mode, self.enc.screw_d),
                    enclosure::hole_diameter(ScrewMode::Clearance, self.enc.screw_d)
                ));
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.post_wall, "Parede do poste ", 0.8, 6.0);
                    dv(ui, &mut self.enc.pilot_depth, "Profund. ", 2.0, 40.0);
                });
                ui.checkbox(
                    &mut self.enc.corner_posts,
                    "Postes de parafuso nos 4 cantos (tampa parafusada)",
                );
                ui.checkbox(
                    &mut self.enc.standoffs,
                    "Suportes sob a placa (nos furos de fixação, ou nervuras)",
                );
            });
        egui::CollapsingHeader::new("Recortes de conectores").show(ui, |ui| {
            ui.checkbox(
                &mut self.enc.cutouts,
                "Abrir paredes para conectores e portas (USB, jack...)",
            );
            dv(ui, &mut self.enc.cutout_margin, "Margem ", 0.0, 3.0);
        });
        egui::CollapsingHeader::new("Encaixes (sem parafuso)").show(ui, |ui| {
            egui::ComboBox::from_id_salt("snap")
                .selected_text(match self.enc.snap {
                    SnapKind::None => "Nenhum",
                    SnapKind::Bump => "Ressalto (pressão)",
                    SnapKind::Hook => "Gancho flexível",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.enc.snap, SnapKind::None, "Nenhum");
                    ui.selectable_value(&mut self.enc.snap, SnapKind::Bump, "Ressalto (pressão)");
                    ui.selectable_value(&mut self.enc.snap, SnapKind::Hook, "Gancho flexível");
                });
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.enc.snap_per_side).range(1..=4).prefix("Por lado "));
                dv(ui, &mut self.enc.snap_w, "Largura ", 2.0, 40.0);
            });
            dv(ui, &mut self.enc.snap_prot, "Saliência ", 0.2, 2.0);
            ui.small("Ressalto na borda da tampa + rebaixo na parede. Gancho: língua flexível cortada na borda.");
        });

        ui.separator();
        ui.label("Recursos avulsos (clique numa vista para colocar)");
        egui::ComboBox::from_id_salt("feature")
            .selected_text(self.feature.label())
            .show_ui(ui, |ui| {
                for f in Feature::ALL {
                    ui.selectable_value(&mut self.feature, f, f.label());
                }
            });
        if matches!(
            self.feature,
            Feature::ScrewPost
                | Feature::Support
                | Feature::Hook
                | Feature::FitPin
                | Feature::FitSocket
        ) {
            ui.horizontal(|ui| {
                dv(ui, &mut self.feat_post_h, "Altura ", 1.0, 100.0);
                dv(ui, &mut self.feat_base_y, "Base Y ", -50.0, 500.0);
            });
            if ui.small_button("Base = piso da caixa").clicked() {
                if let Ok(l) = enclosure::layout(&self.molds, &self.enc) {
                    self.feat_base_y = l.cav_min.y;
                }
            }
        }
        if ui
            .selectable_label(
                self.tool == Tool::Feature,
                "Colocar com o mouse (usa o parafuso acima)",
            )
            .clicked()
        {
            self.set_tool(Tool::Feature);
        }
        let handle = ui.add(
            egui::Label::new("↗ Arraste este recurso para o 2D ou uma face 3D")
                .sense(Sense::drag()),
        );
        handle.dnd_set_drag_payload(DragPayload::Feature(self.feature));
        ui.small("No 3D, o recurso acompanha a face clicada. Selecionar permite mover o grupo; botão direito move a câmera.");
        ui.separator();
        ui.label(&self.status);
    }
}

fn expand_path(p: &str) -> std::path::PathBuf {
    let p = p.trim();
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return std::path::PathBuf::from(h).join(rest);
        }
    }
    std::path::PathBuf::from(p)
}

impl App {
    fn draw_ui(&mut self, ui: &mut egui::Ui) {
        // Arrastar um arquivo do sistema para a janela: .fzz importa o projeto
        // inteiro; .fzpz acrescenta a peça à biblioteca.
        let dropped = ui.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let path = f.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            match ext.as_str() {
                "fzz" => {
                    self.fz_proj = path.to_string_lossy().to_string();
                    self.import_fz_project();
                }
                "fzpz" => {
                    self.fz_path = path.to_string_lossy().to_string();
                    self.import_fz_part_file();
                }
                _ => {}
            }
        }

        if !ui.ctx().egui_wants_keyboard_input() {
            let (del, undo, redo, enter, esc, save) = ui.input(|i| {
                let cmd = i.modifiers.command;
                (
                    i.key_pressed(egui::Key::Delete),
                    cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                    cmd && (i.key_pressed(egui::Key::Y)
                        || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    cmd && i.key_pressed(egui::Key::S),
                )
            });
            if undo {
                self.do_undo();
            } else if redo {
                self.do_redo();
            } else if del {
                self.delete_selected();
            }
            if enter {
                self.finish_poly();
            }
            if esc {
                self.poly = None;
                self.draft = None;
            }
            if save {
                self.save_project();
            }
        }

        // Em janelas estreitas (comum quando o gerenciador de janelas divide a
        // tela), o painel não pode engolir as quatro vistas.
        let screen_w = ui.available_width();
        let panel_default = (screen_w * 0.30).clamp(300.0, 370.0);
        let panel_max = (screen_w * 0.40).clamp(300.0, 440.0);
        egui::Panel::left("painel")
            .default_size(panel_default)
            .min_size(290.0)
            .max_size(panel_max)
            .resizable(true)
            .show(ui, |ui| self.side_panel(ui));

        egui::CentralPanel::default().show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let g = 3.0;
            let (w, h) = ((full.width() - g) / 2.0, (full.height() - g) / 2.0);
            let tl = Rect::from_min_size(full.min, egui::vec2(w, h));
            let tr = Rect::from_min_size(full.min + egui::vec2(w + g, 0.0), egui::vec2(w, h));
            let bl = Rect::from_min_size(full.min + egui::vec2(0.0, h + g), egui::vec2(w, h));
            let br = Rect::from_min_size(full.min + egui::vec2(w + g, h + g), egui::vec2(w, h));
            // Superior acima da Frontal (eixo X alinhado); Lateral à direita da Frontal
            self.view2d(ui, ViewKind::Top, tl);
            self.view3d(ui, tr);
            self.view2d(ui, ViewKind::Front, bl);
            self.view2d(ui, ViewKind::Right, br);
        });

        self.poll_index(ui.ctx());
        if self.enc_auto
            && self.enc_key != 0
            && !self.molds.is_empty()
            && self.enc_state_key() != self.enc_key
        {
            let part = self.enc_part;
            self.generate_enclosure(part, false);
        }
        if self.dirty {
            self.solid = solid::build(&self.sk, BuildOpts::default());
            self.solid_version += 1;
            self.dirty = false;
            ui.ctx().request_repaint();
            if self.solid.is_none() && self.sk.views.iter().any(|v| !v.is_empty()) {
                self.status = "Sem sólido: desenhe ao menos uma forma 'Base'.".into();
            }
        }
        let key = self.assembly_key;
        self.update_assembly();
        if self.assembly_key != key {
            ui.ctx().request_repaint();
        }
        self.preview_window(ui.ctx());
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_ui(ui);
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1500, 900].map(|v| v as f32)),
        ..Default::default()
    };
    eframe::run_native(
        "Modelador 3D",
        opts,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}
