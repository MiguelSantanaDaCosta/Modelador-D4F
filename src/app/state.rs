use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tool {
    Select,
    Rect,
    Circle,
    Slot,
    Polygon,
    Poly,
    Guide,
    Feature,
    /// Recorte clicando numa face do sólido na vista 3D.
    Cut3d,
    /// Texto, ventilação e textura aplicados clicando numa face do 3D.
    Finish,
    /// Coloca a forma pronta escolhida onde o usuário clicar.
    Place,
    /// Posiciona um parafuso livre da tampa (poste na caixa, furo na tampa).
    LidScrew,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Tab {
    Draw,
    Molds,
    Fritz,
    Enc,
    Print,
    Finish,
    Objects,
}

#[derive(Clone, Copy)]
pub(crate) enum DragPayload {
    Library(usize),
    Fritzing(usize),
    Feature(Feature),
    /// Saída pronta da paleta (medida nominal, recorte cego na peça ativa).
    Port(PortKind),
    /// Forma pronta da biblioteca de formas.
    Shape(primitives::PrimKind),
}

#[derive(Clone, Copy)]
pub(crate) struct View2D {
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32, // pixels por mm
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub(crate) struct Project {
    #[serde(default)]
    pub(crate) sk: Sketches,
    #[serde(default)]
    pub(crate) molds: Vec<PlacedMold>,
    #[serde(default)]
    pub(crate) objects: Vec<crate::objects::Object3D>,
    /// Onde a caixa (com seus componentes) está no mundo, em mm.
    #[serde(default)]
    pub(crate) box_offset: Vec3,
    #[serde(default)]
    pub(crate) export_scope: ExportScope,
    #[serde(default)]
    pub(crate) profile: Profile,
    #[serde(default)]
    pub(crate) enc: EncParams,
    #[serde(default)]
    pub(crate) other_sk: Sketches,
    #[serde(default)]
    pub(crate) guides: Guides,
    #[serde(default)]
    pub(crate) enc_part: enclosure::Part,
    #[serde(default)]
    pub(crate) flip_print: bool,
    /// Face apoiada na mesa ao imprimir (Automática segue `flip_print`).
    #[serde(default)]
    pub(crate) print_face: printcheck::PrintFace,
    #[serde(default)]
    pub(crate) nets: Vec<circuit::Net>,
    #[serde(default)]
    pub(crate) material: render::Material,
}

pub(crate) struct App {
    pub(crate) sk: Sketches,
    pub(crate) guides: Guides,
    pub(crate) undo: Vec<Project>,
    pub(crate) redo: Vec<Project>,
    pub(crate) panel_edit_active: bool,
    pub(crate) solid: Option<Solid>,
    pub(crate) solid_version: u64,
    pub(crate) dirty: bool,
    pub(crate) views: [View2D; 3],
    pub(crate) tool: Tool,
    pub(crate) tab: Tab,
    pub(crate) layout: Layout,
    pub(crate) ribbon: RibbonTab,
    /// Área central ocupada pelas vistas no último quadro.
    pub(crate) layout_area: Rect,
    pub(crate) new_op: Op,
    pub(crate) snap: f32,
    pub(crate) obj_snap: bool,
    pub(crate) slot_width: f32,
    pub(crate) poly_sides: u32,
    pub(crate) selected: Option<(ViewKind, usize)>,
    pub(crate) sel_guide: Option<(ViewKind, usize)>,
    pub(crate) draft: Option<(ViewKind, Vec2)>,
    pub(crate) poly: Option<(ViewKind, Vec<Vec2>)>,
    pub(crate) drag: Option<(Vec<(ViewKind, usize, Shape)>, Vec2)>,
    pub(crate) drag_mold: Option<(usize, Vec3, Vec2)>,
    pub(crate) drag_guide: Option<(ViewKind, usize, Vec2, Vec2, Vec2)>,
    // cópias / espelho
    pub(crate) copy_dx: f32,
    pub(crate) copy_dy: f32,
    pub(crate) copy_n: u32,
    pub(crate) mirror_vertical: bool,
    pub(crate) mirror_at: f32,
    // objetos 3D importados
    pub(crate) objects: Vec<crate::objects::Object3D>,
    pub(crate) sel_objects: Vec<u32>,
    pub(crate) box_offset: Vec3,
    pub(crate) move_box: bool,
    pub(crate) combined: crate::combine::Combined,
    pub(crate) combined_key: u64,
    /// Durante o arrasto a combinação exata é adiada (prévia simplificada).
    pub(crate) combined_stale: bool,
    pub(crate) stale_box: Option<Solid>,
    pub(crate) next_object_id: u32,
    pub(crate) obj_path: String,
    pub(crate) obj_move: Vec3,
    /// Profundidade dos furos feitos em objetos (0 = passante).
    pub(crate) obj_cut_depth: f32,
    pub(crate) obj_plane_axis: usize,
    pub(crate) obj_plane_at: f32,
    pub(crate) obj_plane_flip: bool,
    pub(crate) obj_scale_pct: f32,
    pub(crate) drag_obj: Option<super::objects_ui::ObjDrag>,
    // moldes
    pub(crate) molds: Vec<PlacedMold>,
    pub(crate) library: Vec<Component>,
    pub(crate) lib_idx: usize,
    pub(crate) sel_mold: Option<usize>,
    pub(crate) stl_path: String,
    pub(crate) cut_depth: f32,
    // impressão
    pub(crate) profile: Profile,
    // câmera 3D
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) dist: f32,
    pub(crate) target: Vec3,
    pub(crate) wireframe: bool,
    pub(crate) material: render::Material,
    /// Última análise de espessura e a versão do sólido em que foi feita.
    pub(crate) thick: Option<(u64, thickness::Report)>,
    pub(crate) thick_limit: f32,
    pub(crate) show_thin: bool,
    pub(crate) tex: Option<egui::TextureHandle>,
    pub(crate) tex_key: u64,
    // arquivos
    pub(crate) file: String,
    pub(crate) project_path: String,
    pub(crate) status: String,
    // caixa e recursos
    pub(crate) next_group: u32,
    pub(crate) enc: EncParams,
    pub(crate) enc_part: enclosure::Part,
    pub(crate) enc_auto: bool,
    pub(crate) enc_key: u64,
    pub(crate) feature: Feature,
    pub(crate) feat_post_h: f32,
    pub(crate) feat_base_y: f32,
    pub(crate) cut_spec: cuts::CutSpec,
    pub(crate) prim: primitives::PrimSpec,
    pub(crate) show_shapes: bool,
    pub(crate) style_ready: bool,
    /// Permite editar nas propriedades uma peça gerada automaticamente.
    pub(crate) edit_auto: Option<(ViewKind, usize)>,
    /// Alça de redimensionar sendo arrastada (vista, índice da forma, alça).
    pub(crate) drag_handle: Option<(ViewKind, usize, crate::handles::Handle)>,
    pub(crate) nudge_since: f64,
    pub(crate) show_help: bool,
    /// Versão do sólido na última exportação (para a etapa Imprimir).
    pub(crate) exported_version: Option<u64>,
    pub(crate) status_seen: String,
    pub(crate) status_since: f64,
    pub(crate) toast_text: String,
    pub(crate) toast_since: f64,
    pub(crate) dim_edit: bool,
    pub(crate) finish: finish::FinishSpec,
    /// Ponto e normal da face sob o mouse na vista 3D (pré-visualização).
    pub(crate) cut_hover: Option<(Vec3, Vec3)>,
    pub(crate) flip_print: bool,
    pub(crate) print_face: printcheck::PrintFace,
    /// Inclui a cor da aparência no 3MF.
    pub(crate) export_color: bool,
    pub(crate) export_scope: ExportScope,
    /// Última verificação de impressão (vale enquanto o sólido não muda).
    pub(crate) print_report: Option<check::PrintReport>,
    pub(crate) show_overhangs: bool,
    pub(crate) focus: [bool; 3],
    /// Linhas-guia das formas manuais das outras vistas.
    pub(crate) show_projections: bool,
    // Fritzing
    pub(crate) fz_index: fritzing::Index,
    pub(crate) fz_rx: Option<mpsc::Receiver<fritzing::Index>>,
    pub(crate) fz_dir: String,
    pub(crate) fz_query: String,
    pub(crate) fz_results: Vec<usize>,
    pub(crate) fz_sel: Option<usize>,
    pub(crate) fz_height: f32,
    pub(crate) fz_path: String,
    pub(crate) fz_proj: String,
    pub(crate) fz_replace: bool,
    pub(crate) fz_make_box: bool,
    pub(crate) preview_cache: HashMap<(String, fritzing::PreviewKind), egui::TextureHandle>,
    pub(crate) preview_large: Option<(usize, fritzing::PreviewKind)>,
    pub(crate) nets: Vec<circuit::Net>,
    pub(crate) show_nets: bool,
    pub(crate) import_report: String,
    pub(crate) other_sk: Sketches,
    pub(crate) assembly: bool,
    pub(crate) explosion: f32,
    pub(crate) assembly_solid: Option<Solid>,
    pub(crate) assembly_key: u64,
    pub(crate) drag3d: Option<interaction::Drag3D>,
    pub(crate) history_epoch: u64,
    pub(crate) sidebar_edit: bool,
}

/// Acima disto (triângulos) o objeto vira caixa envolvente enquanto algo se move.
pub(crate) const HEAVY_MESH_TRIS: usize = 8000;

impl App {
    pub(crate) fn new() -> Self {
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
            guides: Guides::default(),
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
            layout: Layout::default(),
            ribbon: RibbonTab::Sketch,
            layout_area: Rect::NOTHING,
            tab: Tab::Draw,
            new_op: Op::Add,
            snap: 1.0,
            obj_snap: true,
            slot_width: 6.0,
            poly_sides: 6,
            selected: None,
            sel_guide: None,
            draft: None,
            poly: None,
            drag: None,
            drag_mold: None,
            drag_guide: None,
            copy_dx: 10.0,
            copy_dy: 0.0,
            copy_n: 1,
            mirror_vertical: true,
            mirror_at: 0.0,
            objects: vec![],
            sel_objects: vec![],
            box_offset: Vec3::ZERO,
            move_box: false,
            combined: Default::default(),
            combined_key: 0,
            combined_stale: false,
            stale_box: None,
            next_object_id: 0,
            obj_path: String::new(),
            obj_move: Vec3::ZERO,
            obj_cut_depth: 0.0,
            obj_plane_axis: 1,
            obj_plane_at: 0.0,
            obj_plane_flip: false,
            obj_scale_pct: 100.0,
            drag_obj: None,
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
            material: render::Material::default(),
            thick: None,
            thick_limit: 1.2,
            show_thin: true,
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
            cut_spec: cuts::CutSpec::default(),
            prim: primitives::PrimSpec::default(),
            show_shapes: true,
            style_ready: false,
            edit_auto: None,
            drag_handle: None,
            nudge_since: -100.0,
            show_help: false,
            exported_version: None,
            status_seen: String::new(),
            status_since: -1.0,
            toast_text: String::new(),
            toast_since: -100.0,
            dim_edit: false,
            finish: finish::FinishSpec::default(),
            cut_hover: None,
            flip_print: false,
            print_face: printcheck::PrintFace::Auto,
            export_color: true,
            export_scope: ExportScope::Box,
            print_report: None,
            show_overhangs: true,
            focus: [false; 3],
            show_projections: true,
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

    pub(crate) fn snap_pt(&self, p: Vec2) -> Vec2 {
        if self.snap > 0.0 {
            (p / self.snap).round() * self.snap
        } else {
            p
        }
    }

    /// Snap em pontos de objetos (cantos, centros, moldes) e, se não houver, na grade.
    pub(crate) fn snap_world(&self, kind: ViewKind, rect: Rect, vw: View2D, screen: Pos2) -> Vec2 {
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
        // A forma cuja alça está sendo arrastada não serve de alvo do próprio
        // snap: senão o canto "gruda" na posição antiga e a forma fica atrás do mouse.
        let editing = self
            .drag_handle
            .filter(|(k, _, _)| *k == kind)
            .map(|(_, i, _)| i);
        for (si, s) in self.sk.view(kind).iter().enumerate() {
            if editing == Some(si) {
                continue;
            }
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
                Geometry::Slot {
                    center,
                    length,
                    width,
                    angle,
                } => {
                    consider(*center);
                    let dir = Vec2::new(angle.cos(), angle.sin());
                    let half = (length.abs() - width.abs()).max(0.0) / 2.0;
                    let tip = length.abs() / 2.0;
                    for d in [-dir, dir] {
                        consider(*center + d * half);
                        consider(*center + d * tip);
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
        // Linhas-guia das outras vistas: qualquer ponto da borda serve de snap.
        for (_, _, (a, b)) in self.projections(kind) {
            consider(projections::nearest_edge_point(a, b, w));
        }
        // Linhas-guia avulsas: snap em qualquer ponto do segmento.
        for (a, b) in self.guides.view(kind) {
            consider(projections::nearest_on_segment(*a, *b, w));
        }
        best.map(|b| b.1).unwrap_or_else(|| self.snap_pt(w))
    }

    pub(crate) fn push_undo(&mut self) {
        self.undo.push(self.project());
        self.history_epoch += 1;
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub(crate) fn do_undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.project());
            self.restore_project(s);
        }
    }

    pub(crate) fn do_redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.project());
            self.restore_project(s);
        }
    }

    pub(crate) fn delete_selected(&mut self) {
        if self.sel_guide.is_none()
            && self.selected.is_none()
            && self.sel_mold.is_none()
            && self.delete_objects()
        {
            return;
        }
        if let Some((k, i)) = self.sel_guide.take() {
            if i < self.guides.view(k).len() {
                self.push_undo();
                self.guides.view_mut(k).remove(i);
                self.dirty = true;
                self.status = "Linha-guia excluída".into();
            }
            return;
        }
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

    pub(crate) fn set_tool(&mut self, t: Tool) {
        self.tool = t;
        self.draft = None;
        self.poly = None;
        self.drag_guide = None;
        self.cut_hover = None;
    }

    pub(crate) fn add_shape(&mut self, k: ViewKind, mut shape: Shape) {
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
        self.sel_guide = None;
        self.dirty = true;
    }

    /// Trecho padrão de 5 mm junto à face próxima (a que aparece de frente na vista).
    pub(crate) fn near_face_span(&self, k: ViewKind) -> (f32, f32) {
        match &self.solid {
            Some(s) => {
                let m = s.bounds().1[k.depth_axis()];
                (m - 5.0, m)
            }
            None => (0.0, 5.0),
        }
    }

    pub(crate) fn finish_poly(&mut self) {
        if let Some((k, mut pts)) = self.poly.take() {
            pts.dedup_by(|a, b| a.distance(*b) < 1e-4);
            if pts.len() > 1 && pts.first().unwrap().distance(*pts.last().unwrap()) < 1e-4 {
                pts.pop();
            }
            let corners = vec![Corner::default(); pts.len()];
            self.add_shape(k, Shape::new(Geometry::Poly { pts, corners }, self.new_op));
        }
    }

    /// Slot desenhado entre os centros das duas pontas.
    pub(crate) fn slot_geometry(&self, a: Vec2, b: Vec2) -> Geometry {
        let width = self.slot_width.clamp(0.1, 500.0);
        let axis = b - a;
        Geometry::Slot {
            center: (a + b) / 2.0,
            length: axis.length() + width,
            width,
            angle: if axis.length_squared() > 1e-8 {
                axis.to_angle().rem_euclid(std::f32::consts::PI)
            } else {
                0.0
            },
        }
    }

    /// Polígono regular com centro no início do arrasto e um vértice no fim.
    pub(crate) fn regular_geometry(&self, center: Vec2, vertex: Vec2) -> Geometry {
        let axis = vertex - center;
        regular_polygon(
            center,
            axis.length(),
            self.poly_sides as usize,
            axis.to_angle(),
        )
    }

    pub(crate) fn guide_hit(&self, k: ViewKind, p: Vec2, tol: f32) -> Option<usize> {
        self.guides
            .view(k)
            .iter()
            .rposition(|(a, b)| projections::nearest_on_segment(*a, *b, p).distance(p) <= tol)
    }

    pub(crate) fn add_guide(&mut self, k: ViewKind, a: Vec2, b: Vec2) {
        if a.distance(b) < 1e-3 {
            return;
        }
        self.push_undo();
        self.guides.view_mut(k).push((a, b));
        self.sel_guide = Some((k, self.guides.view(k).len() - 1));
        self.selected = None;
        self.sel_mold = None;
        self.dirty = true;
        self.status = format!("Linha-guia em {}: {:.1} mm", k.name(), a.distance(b));
    }

    /// Gira 90° cada forma do grupo em torno do próprio centro.
    pub(crate) fn rotate_selected(&mut self) {
        if self.sel_guide.is_some() {
            return;
        }
        let Some((k, i)) = self.selected else {
            self.status = "Selecione uma forma para girar".into();
            return;
        };
        if i >= self.sk.view(k).len() {
            return;
        }
        // cada forma gira em torno do próprio centro: num recurso agrupado isso
        // embaralharia as peças (ex.: as letras de um texto)
        if self.sk.view(k)[i].group != 0 && self.group_shapes(k, i).len() > 1 {
            self.status =
                "Girar não se aplica a recursos agrupados (texto, ventilação, postes).".into();
            return;
        }
        self.push_undo();
        for (view, index, _) in self.group_shapes(k, i) {
            if let Some(s) = self.sk.view_mut(view).get_mut(index) {
                s.rotate90();
            }
        }
        self.dirty = true;
        self.status = format!("Forma girada 90° em {}", k.name());
    }

    pub(crate) fn mold_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&self.molds)
            .unwrap_or_default()
            .hash(&mut h);
        h.finish()
    }

    /// Fantasmas da cena. Com `simple` (câmera ou objeto em movimento), objetos
    /// com malha pesada aparecem só como a caixa envolvente, para o quadro fluir.
    pub(crate) fn ghosts(&self, simple: bool) -> Vec<render::Ghost> {
        let mut out = vec![];
        let off = self.box_offset;
        for o in self
            .objects
            .iter()
            .filter(|o| o.visible && !self.combined.merged.contains(&o.id))
        {
            if let Some(mesh) = &o.mesh {
                let sel = self.sel_objects.contains(&o.id);
                // objeto cortado pela caixa aparece já com o corte
                let cut = self.combined.cut_objects.get(&o.id);
                let n_tris = cut.map_or(mesh.tris.len(), |s| s.tris.len());
                if simple && n_tris > HEAVY_MESH_TRIS {
                    let (lo, hi) = o.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
                    let cor = if sel { [255, 190, 90] } else { [205, 170, 130] };
                    out.push(render::Ghost::cuboid(lo, hi, cor, 0.6));
                    continue;
                }
                let (verts, tris) = match cut {
                    Some(s) => (s.verts.clone(), s.tris.clone()),
                    None => (o.world_verts(), mesh.tris.clone()),
                };
                out.push(render::Ghost {
                    verts,
                    tris,
                    edges: vec![],
                    color: if sel { [255, 190, 90] } else { [205, 170, 130] },
                    alpha: 0.9,
                    shade: true,
                });
            }
        }
        for m in self.molds.iter().filter(|m| m.visible) {
            if let Some(mesh) = &m.comp.mesh {
                out.push(render::Ghost {
                    verts: mesh.verts.iter().map(|v| m.to_world(*v) + off).collect(),
                    tris: mesh.tris.clone(),
                    edges: vec![],
                    color: [150, 190, 150],
                    alpha: 0.35,
                    shade: true,
                });
            } else {
                // componente fora da caixa aparece em cinza-azulado
                let cor = if m.in_box {
                    [110, 190, 120]
                } else {
                    [140, 150, 175]
                };
                let mut ghost = render::Ghost::cuboid(Vec3::ZERO, m.comp.size, cor, 0.16);
                for v in &mut ghost.verts {
                    *v = m.to_world(*v) + off;
                }
                out.push(ghost);
            }
            for c in &m.comp.connectors {
                let (lo, hi) = m.world_box(c.min, c.max);
                let (lo, hi) = (lo + off, hi + off);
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
                    verts: s
                        .verts
                        .iter()
                        .map(|v| *v + Vec3::Y * offset + off)
                        .collect(),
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

    pub(crate) fn build_opts(&self) -> BuildOpts {
        if self.profile.apply_on_export {
            BuildOpts {
                clearance: self.profile.clearance,
                scale: 1.0 + self.profile.shrink_pct / 100.0,
                flip: self.flip_print && self.print_face == printcheck::PrintFace::Auto,
            }
        } else {
            BuildOpts {
                flip: self.flip_print && self.print_face == printcheck::PrintFace::Auto,
                ..BuildOpts::default()
            }
        }
    }

    pub(crate) fn content_box(&self) -> Option<(Vec3, Vec3)> {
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

    /// Trecho de profundidade usado por formas que atravessam tudo (Base ou
    /// corte passante) ao serem projetadas em outra vista.
    pub(crate) fn projection_depth(&self, view: ViewKind) -> (f32, f32) {
        let axis = view.depth_axis();
        if let Some(s) = &self.solid {
            let (lo, hi) = s.bounds();
            (lo[axis], hi[axis])
        } else if let Some((lo, hi)) = self.content_box() {
            (lo[axis], hi[axis])
        } else {
            (0.0, 0.0)
        }
    }

    /// Retângulos das formas manuais das outras vistas, em coordenadas de
    /// `target`. Formas automáticas do gerador ficam de fora.
    pub(crate) fn projections(&self, target: ViewKind) -> Vec<(ViewKind, usize, (Vec2, Vec2))> {
        let mut out = vec![];
        if !self.show_projections {
            return out;
        }
        for source in ViewKind::ALL {
            if source == target {
                continue;
            }
            let depth = self.projection_depth(source);
            for (i, s) in self.sk.view(source).iter().enumerate() {
                if s.auto {
                    continue;
                }
                if let Some(r) = projections::rect(source, s, target, depth) {
                    out.push((source, i, r));
                }
            }
        }
        out
    }

    pub(crate) fn focus_content(&mut self) {
        self.focus = [true; 3];
        if let Some((lo, hi)) = self.content_box() {
            self.target = (lo + hi) / 2.0;
            self.dist = ((hi - lo).length() * 2.0).max(60.0);
        }
    }

    pub(crate) fn enc_state_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.mold_key().hash(&mut h);
        serde_json::to_string(&self.enc)
            .unwrap_or_default()
            .hash(&mut h);
        (self.enc_part as u8).hash(&mut h);
        h.finish().max(1)
    }
}
