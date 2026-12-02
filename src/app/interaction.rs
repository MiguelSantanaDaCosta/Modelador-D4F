use super::*;
use picking::Ray;

pub(crate) enum Drag3D {
    Mold {
        index: usize,
        original: Vec3,
        start: Vec3,
    },
    Group {
        shapes: Vec<(ViewKind, usize, Shape)>,
        start: Vec3,
        view: ViewKind,
    },
    /// Arrasta a caixa inteira (e seus componentes) pelo mundo.
    Box { original: Vec3, start: Vec3 },
}

impl App {
    pub(super) fn project(&self) -> Project {
        Project {
            sk: self.sk.clone(),
            molds: self.molds.clone(),
            objects: self.objects.clone(),
            box_offset: self.box_offset,
            export_scope: self.export_scope,
            profile: self.profile.clone(),
            enc: self.enc.clone(),
            other_sk: self.other_sk.clone(),
            guides: self.guides.clone(),
            enc_part: self.enc_part,
            flip_print: self.flip_print,
            print_face: self.print_face,
            nets: self.nets.clone(),
            material: self.material,
        }
    }

    pub(super) fn restore_project(&mut self, p: Project) {
        self.next_group =
            p.sk.views
                .iter()
                .chain(p.other_sk.views.iter())
                .flatten()
                .map(|s| s.group)
                .max()
                .unwrap_or(0);
        self.sk = p.sk;
        self.other_sk = p.other_sk;
        self.guides = p.guides;
        self.molds = p.molds;
        self.box_offset = p.box_offset;
        self.export_scope = p.export_scope;
        let old = std::mem::replace(&mut self.objects, p.objects);
        self.attach_meshes(&old);
        self.drag_obj = None;
        self.nets = p.nets;
        self.material = p.material;
        self.profile = p.profile;
        self.enc = p.enc;
        self.enc_part = p.enc_part;
        self.flip_print = p.flip_print;
        self.print_face = p.print_face;
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.drag = None;
        self.drag_mold = None;
        self.drag_guide = None;
        self.drag3d = None;
        self.poly = None;
        self.draft = None;
        self.enc_key = if self.sk.views.iter().flatten().any(|s| s.auto) {
            self.enc_state_key()
        } else {
            0
        };
        self.history_epoch += 1;
        self.panel_edit_active = false;
        self.sidebar_edit = false;
        self.dirty = true;
        self.assembly_key = 0;
    }

    pub(super) fn group_shapes(
        &self,
        view: ViewKind,
        index: usize,
    ) -> Vec<(ViewKind, usize, Shape)> {
        let group = self.sk.view(view)[index].group;
        ViewKind::ALL
            .into_iter()
            .flat_map(|v| {
                self.sk
                    .view(v)
                    .iter()
                    .enumerate()
                    .filter(move |(i, s)| {
                        if group == 0 {
                            v == view && *i == index
                        } else {
                            s.group == group
                        }
                    })
                    .map(move |(i, s)| (v, i, s.clone()))
            })
            .collect()
    }

    pub(super) fn move_shapes(&mut self, shapes: &[(ViewKind, usize, Shape)], delta: Vec3) {
        for (v, index, original) in shapes {
            if let Some(s) = self.sk.view_mut(*v).get_mut(*index) {
                *s = original.clone();
                s.translate(view_point(*v, delta));
                if let Some((a, b)) = &mut s.span {
                    *a += delta[v.depth_axis()];
                    *b += delta[v.depth_axis()];
                }
            }
        }
        self.dirty = true;
    }

    /// Trecho cego a partir de uma face: `depth` é a coordenada da face clicada
    /// (3D); sem ela, usa a face mais afastada do conteúdo da vista (2D).
    pub(crate) fn blind_span(&self, view: ViewKind, depth: Option<f32>, sign: f32) -> (f32, f32) {
        let axis = view.depth_axis();
        let anchor = match depth {
            Some(d) => d,
            None => {
                let (lo, hi) = self
                    .solid
                    .as_ref()
                    .map(|s| s.bounds())
                    .or_else(|| self.content_box())
                    .unwrap_or((Vec3::ZERO, Vec3::ZERO));
                if sign >= 0.0 { hi[axis] } else { lo[axis] }
            }
        };
        if sign >= 0.0 {
            (anchor - self.cut_depth, anchor + 1.0)
        } else {
            (anchor - 1.0, anchor + self.cut_depth)
        }
    }

    /// Recorte de uma saída da paleta, com as medidas nominais do perfil.
    pub(crate) fn place_port_cut(
        &mut self,
        kind: PortKind,
        view: ViewKind,
        at: Vec2,
        depth: Option<f32>,
        sign: f32,
    ) {
        let (w, h) = kind.nominal_size();
        let mut s = Shape::new(ports::profile(kind, self.snap_pt(at), w, h), Op::Cut);
        s.span = Some(self.blind_span(view, depth, sign));
        s.name = format!("Saída {}", kind.label());
        let span = s.span.unwrap();
        self.add_shape(view, s);
        self.status = format!(
            "Recorte de {} na peça ativa: {:.1} × {:.1} mm, cego {:.0}→{:.0} mm",
            kind.label(),
            w,
            h,
            span.0,
            span.1
        );
    }

    pub(crate) fn drop_payload(
        &mut self,
        payload: DragPayload,
        view: ViewKind,
        at: Vec2,
        depth: f32,
    ) {
        // Peças do Fritzing entram pelo mesmo caminho do botão "Adicionar ao
        // projeto", mas com a posição do cursor em vez de "ao lado do conteúdo".
        if let DragPayload::Fritzing(i) = payload {
            let Some(c) = self.fz_index.parts.get(i).and_then(fritzing::to_component) else {
                return;
            };
            let mut pos = world_point(view, at, depth);
            match view {
                ViewKind::Top => {
                    pos.x -= c.size.x / 2.0;
                    pos.z -= c.size.z / 2.0;
                }
                ViewKind::Front => {
                    pos.x -= c.size.x / 2.0;
                    pos.y -= c.size.y / 2.0;
                }
                ViewKind::Right => {
                    pos.z -= c.size.z / 2.0;
                    pos.y -= c.size.y / 2.0;
                }
            }
            // Se a peça arrastada é a que está selecionada no painel, respeita
            // a altura editada ali; senão usa a estimativa da própria peça.
            let height = (self.fz_sel == Some(i)).then_some(self.fz_height);
            self.add_fz_part(i, height, Some(pos));
            self.selected = None;
            self.sel_guide = None;
            return;
        }

        if let DragPayload::Shape(k) = payload {
            self.prim.kind = k;
            self.place_primitive(view, at, None);
            return;
        }

        let comp = match payload {
            DragPayload::Library(i) => self.library.get(i).cloned(),
            DragPayload::Feature(f) => {
                self.feature = f;
                self.place_surface_feature(view, at, depth, 1.0);
                return;
            }
            DragPayload::Port(kind) => {
                self.place_port_cut(kind, view, at, None, 1.0);
                return;
            }
            DragPayload::Fritzing(_) | DragPayload::Shape(_) => unreachable!(),
        };
        if let Some(c) = comp {
            self.push_undo();
            let mut m = PlacedMold::new(c);
            m.pos = world_point(view, at, depth);
            match view {
                ViewKind::Top => {
                    m.pos.x -= m.comp.size.x / 2.0;
                    m.pos.z -= m.comp.size.z / 2.0;
                }
                ViewKind::Front => {
                    m.pos.x -= m.comp.size.x / 2.0;
                    m.pos.y -= m.comp.size.y / 2.0;
                }
                ViewKind::Right => {
                    m.pos.z -= m.comp.size.z / 2.0;
                    m.pos.y -= m.comp.size.y / 2.0;
                }
            }
            self.molds.push(m);
            self.sel_mold = Some(self.molds.len() - 1);
            self.selected = None;
            self.sel_guide = None;
            self.tool = Tool::Select;
        }
    }

    /// Coloca a forma pronta escolhida. Numa vista 2D (`face` = None) usa a
    /// operação atual; numa face do 3D, corta (furo) ou une (relevo) a partir
    /// da face, com a profundidade do painel de formas.
    pub(crate) fn place_primitive(&mut self, view: ViewKind, at: Vec2, face: Option<(f32, f32)>) {
        let at = self.snap_pt(at);
        let mut op = self.new_op;
        let mut shape = Shape::new(self.prim.geometry(at), op);
        match face {
            None => match op {
                Op::Cut => shape.span = Some(self.blind_span(view, None, 1.0)),
                Op::Join => {
                    let (_, m) = self.near_face_span(view);
                    shape.span = Some((m - self.prim.depth.abs().max(0.1), m));
                }
                Op::Add => {}
            },
            Some((depth, sign)) => {
                if op == Op::Add {
                    // Base extrudada só existe nas vistas 2D; na face vira saliência.
                    op = Op::Join;
                    shape.op = op;
                }
                shape.span = Some(self.prim.span(op == Op::Cut, depth, sign));
            }
        }
        if !shape.is_valid() {
            return;
        }
        shape.name = self.prim.kind.label().to_string();
        self.add_shape(view, shape);
        self.status = format!(
            "{} ({}) colocado na vista {}. Ctrl+Z desfaz.",
            self.prim.kind.label(),
            op.short(),
            view.name()
        );
    }

    /// Aplica o acabamento (texto, ventilação, textura) na face clicada.
    pub(crate) fn place_finish_3d(&mut self, view: ViewKind, at: Vec2, depth: f32, sign: f32) {
        let at = self.snap_pt(at);
        // Faces voltadas para trás/baixo/esquerda são vistas de dentro da
        // projeção; espelha o texto para ler certo de fora.
        let geoms = self.finish.shapes(at, sign < 0.0);
        let span = self.finish.span(depth, sign);
        let op = self.finish.op();
        let shapes: Vec<Shape> = geoms
            .into_iter()
            .map(|g| {
                let mut s = Shape::new(g, op);
                s.span = Some(span);
                s
            })
            .filter(Shape::is_valid)
            .collect();
        if shapes.is_empty() {
            self.status = "Nada para aplicar: confira o texto e as medidas.".into();
            return;
        }
        self.push_undo();
        self.next_group += 1;
        let n = shapes.len();
        let name = match self.finish.kind {
            finish::FinishKind::Text => {
                let t: String = self.finish.text.chars().take(18).collect();
                format!("Texto \"{t}\"")
            }
            other => other.label().to_string(),
        };
        for mut s in shapes {
            s.group = self.next_group;
            s.name = name.clone();
            self.sk.view_mut(view).push(s);
        }
        self.selected = Some((view, self.sk.view(view).len() - 1));
        self.sel_guide = None;
        self.dirty = true;
        self.status = format!(
            "{} aplicado na face {} ({n} formas, {}). Ctrl+Z desfaz.",
            self.finish.kind.label(),
            view.name(),
            if self.finish.emboss {
                "relevo"
            } else {
                "gravado"
            }
        );
    }

    /// Recorte cego na peça ativa, na face clicada do sólido no 3D.
    pub(crate) fn place_cut_3d(&mut self, view: ViewKind, at: Vec2, depth: f32, sign: f32) {
        let at = self.snap_pt(at);
        let mut s = Shape::new(self.cut_spec.geometry(at), Op::Cut);
        let span = self.blind_span(view, Some(depth), sign);
        s.span = Some(span);
        s.name = self.cut_spec.kind.label().to_string();
        if !s.is_valid() {
            return;
        }
        self.add_shape(view, s);
        self.status = format!(
            "{} na face {}: cego {:.0}→{:.0} mm. Ctrl+Z desfaz.",
            self.cut_spec.kind.label(),
            view.name(),
            span.0,
            span.1
        );
    }

    fn place_surface_feature(&mut self, view: ViewKind, at: Vec2, depth: f32, sign: f32) {
        let fp = enclosure::FeatureParams {
            screw_d: self.enc.screw_d,
            mode: self.enc.screw_mode,
            post_wall: self.enc.post_wall,
            post_h: self.feat_post_h,
            pilot_depth: self.enc.pilot_depth,
            base_y: depth,
            near: depth,
        };
        self.next_group += 1;
        match enclosure::place_feature(view, self.snap_pt(at), self.feature, &fp, self.next_group) {
            Ok(mut shapes) => {
                self.push_undo();
                if sign < 0.0 {
                    for s in &mut shapes {
                        s.span = s.span.map(|(a, b)| (2.0 * depth - b, 2.0 * depth - a));
                    }
                }
                for s in &mut shapes {
                    s.name = self.feature.label().to_string();
                }
                self.sk.view_mut(view).extend(shapes);
                self.selected = Some((view, self.sk.view(view).len() - 1));
                self.sel_guide = None;
                self.dirty = true;
                self.status = format!("{} ligado à face {}", self.feature.label(), view.name());
            }
            Err(e) => self.status = e,
        }
    }

    /// Retorna true quando o gesto é de edição (e não de câmera).
    pub(crate) fn interact_3d(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        resp: &egui::Response,
    ) -> bool {
        let eye = self.target + self.dist * self.cam_dir();
        let view = glam::camera::rh::view::look_at_mat4(eye, self.target, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            (rect.width() / rect.height().max(1.0)).max(0.01),
            1.0,
            20000.0,
        );
        let ray_at = |p: Pos2| {
            Ray::from_ndc(
                proj * view,
                Vec2::new(
                    (p.x - rect.center().x) * 2.0 / rect.width().max(1.0),
                    (rect.center().y - p.y) * 2.0 / rect.height().max(1.0),
                ),
            )
        };
        let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
            return false;
        };
        // `wray` está no mundo (objetos); `ray` no referencial da caixa, que pode
        // estar deslocada (esboços, componentes e o sólido da caixa).
        let off = self.box_offset;
        let in_box = |r: Ray| Ray {
            origin: r.origin - off,
            dir: r.dir,
        };
        let wray = ray_at(pos);
        let ray = in_box(wray);
        let surface = self
            .solid
            .as_ref()
            .and_then(|s| ray.solid(s))
            .or_else(|| ray.plane(1, self.feat_base_y).map(|p| (p, Vec3::Y)));
        if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
            if let Some((p, n)) = surface {
                let v = picking::face_view(n);
                match *payload {
                    DragPayload::Feature(f) => {
                        self.feature = f;
                        self.place_surface_feature(
                            v,
                            view_point(v, p),
                            p[v.depth_axis()],
                            n[v.depth_axis()].signum(),
                        );
                    }
                    DragPayload::Port(kind) => {
                        self.place_port_cut(
                            kind,
                            v,
                            view_point(v, p),
                            Some(p[v.depth_axis()]),
                            n[v.depth_axis()].signum(),
                        );
                    }
                    DragPayload::Shape(k) => {
                        self.prim.kind = k;
                        self.place_primitive(
                            v,
                            view_point(v, p),
                            Some((p[v.depth_axis()], n[v.depth_axis()].signum())),
                        );
                    }
                    other => {
                        self.drop_payload(other, ViewKind::Top, view_point(ViewKind::Top, p), p.y)
                    }
                }
            }
            return true;
        }
        self.cut_hover = None;
        if self.tool == Tool::LidScrew && resp.clicked_by(PointerButton::Primary) {
            if let Some((p, _)) = surface {
                self.add_lid_screw(p.x, p.z);
            }
            return true;
        }
        if matches!(self.tool, Tool::Cut3d | Tool::Finish | Tool::Place) {
            let hit = self.solid.as_ref().and_then(|s| ray.solid(s));
            // com o Corte 3D, um objeto importado mais perto que o sólido vira o alvo
            let obj = if self.tool == Tool::Cut3d {
                self.pick_object_hit(&wray).filter(|(_, p, _)| {
                    hit.is_none_or(|(hp, _)| {
                        (*p - wray.origin).length() < (hp + off - wray.origin).length()
                    })
                })
            } else {
                None
            };
            self.cut_hover = obj
                .map(|(_, p, n)| (p - off, n))
                .or(hit)
                .filter(|_| resp.hovered());
            if resp.clicked_by(PointerButton::Primary) {
                if let Some((id, p, n)) = obj {
                    self.cut_object_face(id, p, n);
                    return true;
                }
                if let Some((p, n)) = hit {
                    let v = picking::face_view(n);
                    let (at, depth, sign) = (
                        view_point(v, p),
                        p[v.depth_axis()],
                        n[v.depth_axis()].signum(),
                    );
                    if self.tool == Tool::Finish {
                        self.place_finish_3d(v, at, depth, sign);
                    } else if self.tool == Tool::Place {
                        self.place_primitive(v, at, Some((depth, sign)));
                    } else {
                        self.place_cut_3d(v, at, depth, sign);
                    }
                } else {
                    self.status = "Clique sobre uma face do sólido para cortar.".into();
                }
                return true;
            }
        }
        if self.tool == Tool::Feature && resp.clicked_by(PointerButton::Primary) {
            if let Some((p, n)) = surface {
                let v = picking::face_view(n);
                self.place_surface_feature(
                    v,
                    view_point(v, p),
                    p[v.depth_axis()],
                    n[v.depth_axis()].signum(),
                );
            }
            return true;
        }
        if self.tool == Tool::Select
            && (resp.drag_started_by(PointerButton::Primary)
                || resp.clicked_by(PointerButton::Primary))
        {
            let start_pos = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let wstart = ray_at(start_pos);
            let start_ray = in_box(wstart);
            // Nas abas de componentes a caixa funciona como referência, não bloqueia a seleção.
            let mold_hit = self
                .molds
                .iter()
                .enumerate()
                .filter(|(_, m)| m.visible)
                .filter_map(|(i, m)| {
                    let (a, b) = m.body_box();
                    start_ray.bounds(a, b).map(|t| (i, t))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let group_hit = ViewKind::ALL
                .into_iter()
                .flat_map(|v| {
                    self.sk
                        .view(v)
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.group != 0)
                        .filter_map(move |(i, s)| start_ray.shape(v, s).map(|t| (v, i, t)))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let prefer_mold = matches!(self.tab, Tab::Molds | Tab::Fritz) || group_hit.is_none();
            let obj_hit = self.pick_object(&wstart);
            // com "Arrastar a caixa", pegar o sólido da caixa (mais perto que um objeto) a move
            let box_hit = if self.move_box && resp.drag_started() {
                self.solid
                    .as_ref()
                    .and_then(|s| start_ray.solid(s))
                    .map(|(p, _)| p + off)
                    .filter(|p| obj_hit.is_none_or(|(_, t)| (*p - wstart.origin).length() < t))
            } else {
                None
            };
            let nearest = [mold_hit.map(|m| m.1), group_hit.map(|g| g.2)]
                .into_iter()
                .flatten()
                .reduce(f32::min);
            if let Some(p) = box_hit {
                self.push_undo();
                self.drag3d = Some(Drag3D::Box {
                    original: off,
                    start: p,
                });
            } else if let Some((id, t)) =
                obj_hit.filter(|(_, t)| self.tab == Tab::Objects || nearest.is_none_or(|n| *t < n))
            {
                let ctrl = ui.input(|i| i.modifiers.command);
                if ctrl {
                    if resp.clicked_by(PointerButton::Primary) {
                        self.select_object(id, true);
                    }
                } else if !self.is_object_selected(id) {
                    self.select_object(id, false);
                }
                if resp.drag_started() && self.is_object_selected(id) {
                    self.begin_object_drag(wstart.origin + wstart.dir * t);
                }
            } else if let Some((i, t)) =
                mold_hit.filter(|(_, t)| prefer_mold || group_hit.is_none_or(|g| *t < g.2))
            {
                self.sel_mold = Some(i);
                self.selected = None;
                self.sel_guide = None;
                if resp.drag_started() {
                    self.push_undo();
                    let p = start_ray.origin + start_ray.dir * t;
                    self.drag3d = Some(Drag3D::Mold {
                        index: i,
                        original: self.molds[i].pos,
                        start: p,
                    });
                }
            } else if let Some((v, i, t)) = group_hit {
                self.selected = Some((v, i));
                self.sel_mold = None;
                self.sel_guide = None;
                if resp.drag_started() {
                    self.push_undo();
                    self.drag3d = Some(Drag3D::Group {
                        shapes: self.group_shapes(v, i),
                        start: start_ray.origin + start_ray.dir * t,
                        view: v,
                    });
                }
            }
        }
        if let Some(d) = &self.drag_obj {
            let start = d.start;
            if resp.dragged_by(PointerButton::Primary) {
                if let Some(p) = wray.plane(1, start.y) {
                    let delta = self.snap_pt(Vec2::new(p.x - start.x, p.z - start.z));
                    self.drag_objects_to(delta);
                }
            }
            if resp.drag_stopped() {
                self.drag_obj = None;
            }
        }
        let mut edited = false;
        if let Some(drag) = self.drag3d.take() {
            if resp.dragged_by(PointerButton::Primary) {
                match &drag {
                    Drag3D::Mold {
                        index,
                        original,
                        start,
                    } => {
                        if let Some(p) = ray.plane(1, start.y) {
                            let delta = self.snap_pt(Vec2::new(p.x - start.x, p.z - start.z));
                            self.molds[*index].pos = *original + Vec3::new(delta.x, 0.0, delta.y);
                        }
                    }
                    Drag3D::Box { original, start } => {
                        if let Some(p) = wray.plane(1, start.y) {
                            let delta = self.snap_pt(Vec2::new(p.x - start.x, p.z - start.z));
                            self.box_offset = *original + Vec3::new(delta.x, 0.0, delta.y);
                        }
                    }
                    Drag3D::Group {
                        shapes,
                        start,
                        view,
                    } => {
                        if let Some(p) = ray.plane(view.depth_axis(), start[view.depth_axis()]) {
                            let d = self.snap_pt(view_point(*view, p - *start));
                            self.move_shapes(shapes, world_point(*view, d, 0.0));
                        }
                    }
                }
                edited = true;
            }
            if !resp.drag_stopped() {
                self.drag3d = Some(drag);
            }
        }
        edited
    }

    pub(super) fn update_assembly(&mut self) {
        if !self.assembly {
            return;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.enc_state_key().hash(&mut hash);
        self.solid_version.hash(&mut hash);
        serde_json::to_string(&self.other_sk)
            .unwrap_or_default()
            .hash(&mut hash);
        let key = hash.finish();
        if key == self.assembly_key {
            return;
        }
        let other = if self.enc_part == enclosure::Part::Base {
            enclosure::Part::Lid
        } else {
            enclosure::Part::Base
        };
        let mut sk = self.other_sk.clone();
        if self.enc_auto || sk.views.iter().all(Vec::is_empty) {
            if let Ok(g) = enclosure::generate(&self.molds, &self.enc, other, self.next_group) {
                for v in &mut sk.views {
                    v.retain(|s| !s.auto);
                }
                for (v, s) in g.shapes {
                    sk.view_mut(v).push(s);
                }
            }
        }
        self.assembly_solid = solid::build(&sk, BuildOpts::default());
        self.assembly_key = key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.fz_rx = None;
        app.molds.push(PlacedMold::new(mold::custom_component(
            "Placa teste",
            Vec3::new(40.0, 12.0, 25.0),
        )));
        app
    }

    /// Simula um arrasto primário entre dois pontos do mundo em uma vista.
    fn drag_in_view(
        a: &mut App,
        ctx: &egui::Context,
        kind: ViewKind,
        rect: Rect,
        from: Vec2,
        to: Vec2,
    ) {
        let vw = a.views[kind.index()];
        let p0 = to_screen(rect, vw, from);
        let p1 = to_screen(rect, vw, to);
        let mut frame = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 500.0))),
                    events,
                    ..Default::default()
                },
                |ui| a.view2d(ui, kind, rect),
            );
            out.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![
            egui::Event::PointerMoved(p0),
            egui::Event::PointerButton {
                pos: p0,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        frame(vec![egui::Event::PointerMoved(p1)]);
        frame(vec![egui::Event::PointerButton {
            pos: p1,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
    }

    #[test]
    fn slot_e_poligono_regular_sao_criados_pelo_arrasto() {
        let mut a = app();
        a.views[1] = View2D {
            pan: Vec2::new(30.0, -15.0),
            zoom: 5.0,
        };
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(500.0, 400.0));
        let ctx = egui::Context::default();

        a.tool = Tool::Slot;
        a.slot_width = 6.0;
        a.new_op = Op::Join;
        drag_in_view(
            &mut a,
            &ctx,
            ViewKind::Top,
            rect,
            Vec2::new(20.0, -15.0),
            Vec2::new(40.0, -15.0),
        );
        assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
        let s = &a.sk.view(ViewKind::Top)[0];
        assert_eq!(s.op, Op::Join);
        match &s.geom {
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            } => {
                assert!((*center - Vec2::new(30.0, -15.0)).length() < 1e-4);
                assert!(
                    (*length - 26.0).abs() < 1e-4,
                    "comprimento = centro a centro + largura"
                );
                assert!((*width - 6.0).abs() < 1e-4);
                assert!(angle.abs() < 1e-4);
            }
            _ => panic!("slot deveria ser Geometry::Slot"),
        }
        assert_eq!(a.selected, Some((ViewKind::Top, 0)));

        a.tool = Tool::Polygon;
        a.poly_sides = 5;
        drag_in_view(
            &mut a,
            &ctx,
            ViewKind::Top,
            rect,
            Vec2::new(20.0, -15.0),
            Vec2::new(25.0, -15.0),
        );
        assert_eq!(a.sk.view(ViewKind::Top).len(), 2);
        let s = &a.sk.view(ViewKind::Top)[1];
        match &s.geom {
            Geometry::Poly { pts, .. } => {
                assert_eq!(pts.len(), 5);
                for p in pts {
                    assert!((p.distance(Vec2::new(20.0, -15.0)) - 5.0).abs() < 1e-4);
                }
            }
            _ => panic!("polígono regular deveria ser Geometry::Poly"),
        }
        assert_eq!(a.selected, Some((ViewKind::Top, 1)));

        a.do_undo();
        assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
        a.do_undo();
        assert!(a.sk.view(ViewKind::Top).is_empty());
    }

    #[test]
    fn girar_90_em_volta_do_centro_e_desfaz() {
        let mut a = app();
        a.add_shape(
            ViewKind::Front,
            Shape::new(
                Geometry::Rect {
                    min: Vec2::ZERO,
                    max: Vec2::new(20.0, 10.0),
                    corner: Corner::default(),
                },
                Op::Add,
            ),
        );
        a.rotate_selected();
        match &a.sk.view(ViewKind::Front)[0].geom {
            Geometry::Rect { min, max, .. } => {
                assert!((*min - Vec2::new(5.0, -5.0)).length() < 1e-4, "{min:?}");
                assert!((*max - Vec2::new(15.0, 15.0)).length() < 1e-4, "{max:?}");
            }
            _ => panic!("retângulo virou outra geometria"),
        }
        a.do_undo();
        match &a.sk.view(ViewKind::Front)[0].geom {
            Geometry::Rect { min, max, .. } => {
                assert!(min.length() < 1e-4);
                assert!((*max - Vec2::new(20.0, 10.0)).length() < 1e-4);
            }
            _ => panic!("retângulo virou outra geometria"),
        }
    }

    #[test]
    fn linha_guia_avulsa_tem_snap_e_apaga_com_desfazer() {
        let mut a = app();
        a.views[1] = View2D {
            pan: Vec2::new(110.0, 5.0),
            zoom: 5.0,
        };
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(500.0, 400.0));
        let ctx = egui::Context::default();
        a.tool = Tool::Guide;
        drag_in_view(
            &mut a,
            &ctx,
            ViewKind::Top,
            rect,
            Vec2::new(100.0, 0.0),
            Vec2::new(120.0, 10.0),
        );
        assert_eq!(a.guides.view(ViewKind::Top).len(), 1);
        let (g0, g1) = a.guides.view(ViewKind::Top)[0];
        assert!((g0 - Vec2::new(100.0, 0.0)).length() < 1e-4);
        assert!((g1 - Vec2::new(120.0, 10.0)).length() < 1e-4);
        assert_eq!(a.sel_guide, Some((ViewKind::Top, 0)));

        // Qualquer ponto da guia serve de snap.
        let near = Vec2::new(110.4, 5.4);
        let screen = to_screen(rect, a.views[1], near);
        let snapped = a.snap_world(ViewKind::Top, rect, a.views[1], screen);
        let on_line = projections::nearest_on_segment(g0, g1, near);
        assert!(
            (snapped - on_line).length() < 1e-4,
            "snap {snapped:?}, guia {on_line:?}"
        );

        // A guia entra no projeto salvo e no desfazer.
        let json = serde_json::to_string(&a.project()).unwrap();
        let mut b = app();
        b.restore_project(serde_json::from_str(&json).unwrap());
        assert_eq!(b.guides.view(ViewKind::Top).len(), 1);

        a.delete_selected();
        assert!(a.guides.view(ViewKind::Top).is_empty());
        a.do_undo();
        assert_eq!(a.guides.view(ViewKind::Top).len(), 1);
    }

    #[test]
    fn projecoes_mostram_so_formas_manuais_das_outras_vistas() {
        let mut a = app();
        let mut s = Shape::new(
            Geometry::Rect {
                min: Vec2::new(10.0, 0.0),
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Join,
        );
        s.span = Some((0.0, 10.0));
        a.sk.view_mut(ViewKind::Front).push(s);

        let projs = a.projections(ViewKind::Top);
        assert_eq!(projs.len(), 1);
        assert_eq!(projs[0].0, ViewKind::Front);
        assert_eq!(projs[0].1, 0);

        let mut auto = Shape::new(
            Geometry::Circle {
                center: Vec2::ZERO,
                radius: 2.0,
            },
            Op::Cut,
        );
        auto.auto = true;
        a.sk.view_mut(ViewKind::Right).push(auto);
        assert_eq!(
            a.projections(ViewKind::Top).len(),
            1,
            "formas automáticas não geram guias"
        );

        a.show_projections = false;
        assert!(a.projections(ViewKind::Top).is_empty());
    }

    #[test]
    fn interface_desenha_projecoes_com_selecao_e_hover() {
        let mut a = app();
        let mut s = Shape::new(
            Geometry::Circle {
                center: Vec2::new(10.0, 5.0),
                radius: 3.0,
            },
            Op::Join,
        );
        s.span = Some((0.0, 10.0));
        a.sk.view_mut(ViewKind::Front).push(s);
        a.selected = Some((ViewKind::Front, 0));
        a.views[1] = View2D {
            pan: Vec2::new(10.0, -5.0),
            zoom: 10.0,
        };
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(400.0, 300.0));
        let hover = to_screen(rect, a.views[1], Vec2::new(10.0, -0.2));
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| a.view2d(ui, ViewKind::Top, rect),
            );
            out.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(hover)]);
    }

    #[test]
    fn snap_usa_as_bordas_das_projecoes() {
        let mut a = app();
        let mut s = Shape::new(
            Geometry::Rect {
                min: Vec2::new(10.0, 0.0),
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Join,
        );
        s.span = Some((0.0, 10.0));
        a.sk.view_mut(ViewKind::Front).push(s);
        a.snap = 1.0;
        a.obj_snap = true;
        let vw = View2D {
            pan: Vec2::new(15.0, -5.0),
            zoom: 10.0,
        };
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(400.0, 300.0));
        // 0,6 mm à esquerda da borda x = 10 da projeção (6 px)
        let screen = to_screen(rect, vw, Vec2::new(10.6, -5.0));
        let snapped = a.snap_world(ViewKind::Top, rect, vw, screen);
        assert!(
            (snapped.x - 10.0).abs() < 1e-4 && (snapped.y + 5.0).abs() < 1e-4,
            "sem a guia seria (11, -5): {snapped:?}"
        );
    }

    #[test]
    fn paleta_de_saida_corta_a_peca_ativa_com_medida_nominal_e_desfaz() {
        let mut a = app();
        let before = serde_json::to_string(&a.project()).unwrap();
        a.drop_payload(
            DragPayload::Port(PortKind::UsbC),
            ViewKind::Front,
            Vec2::new(15.0, 6.0),
            0.0,
        );
        let (v, i) = a.selected.expect("recorte selecionado");
        assert_eq!(v, ViewKind::Front);
        let s = &a.sk.view(v)[i];
        assert_eq!(s.op, Op::Cut);
        match &s.geom {
            Geometry::Rect { min, max, corner } => {
                assert!((max.x - min.x - 9.0).abs() < 1e-4, "largura nominal");
                assert!((max.y - min.y - 3.4).abs() < 1e-4, "altura nominal");
                assert!((corner.size - 1.7).abs() < 1e-4, "raio USB-C");
            }
            _ => panic!("USB-C deveria ser retângulo arredondado"),
        }
        let (a0, b0) = s.span.expect("recorte cego");
        assert!((b0 - a0 - (a.cut_depth + 1.0)).abs() < 1e-4);
        assert!(a.other_sk.views.iter().all(Vec::is_empty), "tampa intocada");
        a.do_undo();
        assert_eq!(serde_json::to_string(&a.project()).unwrap(), before);
    }

    #[test]
    fn troca_de_peca_ativa_recebe_o_recorte_e_volta_com_desfazer() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        a.set_active_part(enclosure::Part::Lid);
        assert_eq!(a.enc_part, enclosure::Part::Lid);
        assert!(a.flip_print);
        let base = serde_json::to_string(&a.other_sk).unwrap();
        a.drop_payload(
            DragPayload::Port(PortKind::Screen),
            ViewKind::Top,
            Vec2::new(10.0, -10.0),
            0.0,
        );
        assert!(
            a.sk.view(ViewKind::Top).iter().any(|s| s.op == Op::Cut),
            "a tela entra no desenho da tampa"
        );
        assert_eq!(
            serde_json::to_string(&a.other_sk).unwrap(),
            base,
            "a caixa não muda"
        );
        a.do_undo();
        assert_eq!(a.enc_part, enclosure::Part::Lid);
        assert!(!a.sk.view(ViewKind::Top).iter().any(|s| s.op == Op::Cut));
        a.do_undo();
        assert_eq!(a.enc_part, enclosure::Part::Base);
        assert!(!a.flip_print);
    }

    #[test]
    fn historico_restaura_molde_caixa_e_orientacao_da_tampa() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, true);
        let original = serde_json::to_string(&a.project()).unwrap();
        a.push_undo();
        a.molds[0].pos.x = 70.0;
        a.generate_enclosure(enclosure::Part::Lid, false);
        assert!(a.flip_print);
        a.do_undo();
        assert_eq!(serde_json::to_string(&a.project()).unwrap(), original);
        a.do_redo();
        assert_eq!(a.molds[0].pos.x, 70.0);
        assert!(a.flip_print);
        let data = serde_json::to_string(&a.project()).unwrap();
        let loaded: Project = serde_json::from_str(&data).unwrap();
        let mut b = app();
        b.restore_project(loaded);
        assert_eq!(b.enc_part, enclosure::Part::Lid);
        assert!(b.flip_print);
        assert!(!b.other_sk.views[0].is_empty());
    }

    #[test]
    fn mover_grupo_em_3d_preserva_furo_e_poste_e_desfaz() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        let l = enclosure::layout(&a.molds, &a.enc).unwrap();
        a.place_surface_feature(ViewKind::Top, Vec2::new(15.0, -12.0), l.cav_min.y, 1.0);
        let (v, i) = a.selected.unwrap();
        let group = a.group_shapes(v, i);
        assert_eq!(group.len(), 2);
        let original = serde_json::to_string(&a.sk).unwrap();
        a.push_undo();
        a.move_shapes(&group, Vec3::new(5.0, 2.0, -4.0));
        for (view, i, old) in group {
            let new = &a.sk.view(view)[i];
            assert!((new.center() - old.center() - Vec2::new(5.0, 4.0)).length() < 0.001);
            assert!((new.span.unwrap().0 - old.span.unwrap().0 - 2.0).abs() < 0.001);
        }
        a.do_undo();
        assert_eq!(serde_json::to_string(&a.sk).unwrap(), original);
    }

    #[test]
    fn interface_com_caixa_e_tampa_em_todas_as_abas() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.assembly = true;
        let ctx = egui::Context::default();
        for tab in [
            Tab::Draw,
            Tab::Molds,
            Tab::Finish,
            Tab::Fritz,
            Tab::Enc,
            Tab::Print,
        ] {
            a.tab = tab;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    ..Default::default()
                },
                |ui| a.draw_ui(ui),
            );
            assert!(!out.shapes.is_empty());
            out.textures_delta.clear();
        }
        assert!(a.assembly_solid.is_some());
    }

    #[test]
    fn corte_na_face_do_3d_remove_material_e_desfaz() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        let before = a.solid.as_ref().unwrap().volume();
        let (lo, hi) = a.solid.as_ref().unwrap().bounds();
        let face = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z);
        let ray = Ray {
            origin: face + Vec3::new(0.0, 0.0, 50.0),
            dir: -Vec3::Z,
        };
        let (p, n) = ray.solid(a.solid.as_ref().unwrap()).expect("acerta a face");
        let v = picking::face_view(n);
        assert_eq!(v, ViewKind::Front);

        a.cut_spec.kind = cuts::CutKind::Round;
        a.cut_spec.diameter = 6.0;
        let count = a.sk.view(v).len();
        a.place_cut_3d(
            v,
            view_point(v, p),
            p[v.depth_axis()],
            n[v.depth_axis()].signum(),
        );
        assert_eq!(a.sk.view(v).len(), count + 1);
        let s = a.sk.view(v).last().unwrap();
        assert_eq!(s.op, Op::Cut);
        let (s0, s1) = s.span.expect("recorte cego");
        assert!(
            s0 < p.z && s1 > p.z,
            "{s0}..{s1} deve cruzar a face {}",
            p.z
        );
        a.dirty = true;
        a.solid = solid::build(&a.sk, BuildOpts::default());
        assert!(a.solid.as_ref().unwrap().volume() < before - 1.0);

        a.do_undo();
        assert_eq!(a.sk.view(v).len(), count);
    }

    #[test]
    fn analise_de_espessura_mede_marca_e_fica_obsoleta_ao_mudar() {
        let mut a = app();
        a.run_thickness();
        assert!(a.thick.is_none(), "sem sólido não há análise");
        a.generate_enclosure(enclosure::Part::Base, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.solid_version += 1;
        a.thick_limit = 50.0; // tudo é "fino": garante marcas para desenhar
        a.run_thickness();
        let (v, r) = a.thick.as_ref().unwrap();
        assert_eq!(*v, a.solid_version);
        assert!(r.samples > 50 && !r.thin.is_empty());
        let min = r.min.unwrap();
        assert!(min > 0.3 && min <= 2.1, "parede/poste de ~1,6–2 mm: {min}");
        // desenha com as marcas e com a aba Imprimir
        let ctx = egui::Context::default();
        a.tab = Tab::Print;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        assert!(!out.shapes.is_empty());
        out.textures_delta.clear();
        // mudar o sólido invalida a marcação
        a.solid_version += 1;
        assert_ne!(a.thick.as_ref().unwrap().0, a.solid_version);
    }

    #[test]
    fn material_vai_para_o_projeto_salvo_e_projetos_antigos_abrem() {
        let mut a = app();
        a.material.pattern = render::Pattern::Brushed;
        a.material.color = [10, 20, 30];
        let json = serde_json::to_string(&a.project()).unwrap();
        let mut b = app();
        b.restore_project(serde_json::from_str(&json).unwrap());
        assert_eq!(b.material, a.material);
        // projeto sem o campo continua abrindo com a aparência padrão
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("material");
        let mut c = app();
        c.restore_project(serde_json::from_value(v).unwrap());
        assert_eq!(c.material, render::Material::default());
    }

    #[test]
    fn acabamentos_gravam_em_relevo_ventilam_e_desfazem() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        let vol = |a: &App| solid::build(&a.sk, BuildOpts::default()).unwrap().volume();
        let base = vol(&a);
        let (lo, hi) = a.solid.as_ref().unwrap().bounds();
        let ray = Ray {
            origin: Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z + 50.0),
            dir: -Vec3::Z,
        };
        let (p, n) = ray.solid(a.solid.as_ref().unwrap()).unwrap();
        let v = picking::face_view(n);
        let (at, depth, sign) = (
            view_point(v, p),
            p[v.depth_axis()],
            n[v.depth_axis()].signum(),
        );

        // gravado: remove material
        a.finish.text = "OK".into();
        a.place_finish_3d(v, at, depth, sign);
        let gravado = vol(&a);
        assert!(gravado < base - 0.5, "{base} -> {gravado}");
        let group = a.sk.view(v).last().unwrap().group;
        assert!(group != 0);
        assert!(a.sk.view(v).iter().filter(|s| s.group == group).count() > 3);

        // relevo: acrescenta material
        a.do_undo();
        assert!((vol(&a) - base).abs() < 1e-3);
        a.finish.emboss = true;
        a.place_finish_3d(v, at, depth, sign);
        assert!(vol(&a) > base + 0.5);

        // ventilação atravessa a parede
        a.do_undo();
        a.finish.set_kind(finish::FinishKind::Slots);
        a.finish.depth = 8.0;
        a.place_finish_3d(v, at, depth, sign);
        assert!(vol(&a) < base - 5.0);
        a.do_undo();
        assert!((vol(&a) - base).abs() < 1e-3);
    }

    #[test]
    fn interface_renderiza_com_foco_e_ordem_trocada() {
        let mut a = app();
        let ctx = egui::Context::default();
        let draw = |a: &mut App| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    ..Default::default()
                },
                |ui| a.draw_ui(ui),
            );
            assert!(!out.shapes.is_empty());
            out.textures_delta.clear();
        };
        a.layout.swap(Pane::Iso, Pane::Flat(ViewKind::Front));
        draw(&mut a);
        for pane in layout::PANES {
            a.layout.focus = Some(pane);
            draw(&mut a);
        }
        a.layout.focus = None;
        draw(&mut a);
        a.layout.dock(
            Pane::Iso,
            Pane::Flat(ViewKind::Front),
            layout::DockZone::Left,
        );
        draw(&mut a);
        a.layout.hide(Pane::Flat(ViewKind::Right));
        draw(&mut a);
        a.layout.preset_main_3d();
        draw(&mut a);
        a.layout.reset();
        draw(&mut a);
        // Painel e contorno de pré-visualização do corte 3D.
        a.generate_enclosure(enclosure::Part::Base, false);
        a.set_tool(Tool::Cut3d);
        a.cut_hover = Some((Vec3::new(20.0, 10.0, 30.0), Vec3::Z));
        draw(&mut a);
        a.set_tool(Tool::Finish);
        a.cut_hover = Some((Vec3::new(20.0, 10.0, 30.0), Vec3::Z));
        draw(&mut a);
    }

    #[test]
    fn mouse_move_molde_mesmo_com_cavidade_por_cima_no_2d() {
        let mut a = app();
        a.generate_enclosure(enclosure::Part::Base, false);
        a.tab = Tab::Molds;
        a.tool = Tool::Select;
        a.views[1] = View2D {
            pan: Vec2::new(20.0, -12.5),
            zoom: 5.0,
        };
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(400.0, 300.0));
        let p = to_screen(rect, a.views[1], Vec2::new(20.0, -12.0));
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| a.view2d(ui, ViewKind::Top, rect),
            );
            out.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        frame(vec![egui::Event::PointerMoved(p + egui::vec2(20.0, 0.0))]);
        frame(vec![egui::Event::PointerMoved(p + egui::vec2(45.0, 0.0))]);
        frame(vec![egui::Event::PointerButton {
            pos: p + egui::vec2(45.0, 0.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(a.molds[0].pos.x > 0.0);
        a.do_undo();
        assert_eq!(a.molds[0].pos, Vec3::ZERO);
    }
}
