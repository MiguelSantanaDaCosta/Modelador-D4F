//! Mouse na vista 3D: seleção, arrasto, corte por clique e mover a caixa.

use super::*;

impl App {
    /// Retorna true quando o gesto é de edição (e não de câmera).
    pub(crate) fn interact_3d(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        resp: &egui::Response,
    ) -> bool {
        let eye = self.view3d.target + self.view3d.dist * self.cam_dir();
        let view = glam::camera::rh::view::look_at_mat4(eye, self.view3d.target, Vec3::Y);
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
        let off = self.obj.box_offset;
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
        self.obj.hover_cut = None;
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
            self.obj.hover_cut = obj.filter(|_| resp.hovered());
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
            let box_hit = if self.obj.move_box && resp.drag_started() {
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
                self.push_undo_named("Editar no 3D");
                self.drag3d = Some(Drag3D::Box {
                    original: off,
                    start: p,
                });
            } else if let Some((id, t)) =
                obj_hit.filter(|(_, t)| self.tab == Tab::Objects || nearest.is_none_or(|n| *t < n))
            {
                let ctrl = ui.input(|i| i.modifiers.command);
                if ui.input(|i| i.pointer.primary_pressed()) {
                    self.chrome.obj_was_selected = self.is_object_selected(id);
                }
                if ctrl {
                    if resp.clicked_by(PointerButton::Primary) {
                        self.select_object(id, true);
                    }
                } else if !self.is_object_selected(id) {
                    self.select_object(id, false);
                } else if resp.clicked_by(PointerButton::Primary) && self.chrome.obj_was_selected {
                    // clicar de novo no objeto já selecionado tira a seleção
                    self.obj.selected.retain(|x| *x != id);
                    self.chrome.obj_was_selected = false;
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
                    self.push_undo_named("Editar no 3D");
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
                    self.push_undo_named("Editar no 3D");
                    self.drag3d = Some(Drag3D::Group {
                        shapes: self.group_shapes(v, i),
                        start: start_ray.origin + start_ray.dir * t,
                        view: v,
                    });
                }
            }
        }
        if let Some(d) = &self.obj.drag {
            let start = d.start;
            if resp.dragged_by(PointerButton::Primary)
                && let Some(p) = wray.plane(1, start.y)
            {
                let delta = self.snap_pt(Vec2::new(p.x - start.x, p.z - start.z));
                self.drag_objects_to(delta);
            }
            if resp.drag_stopped() {
                self.obj.drag = None;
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
                            self.obj.box_offset = *original + Vec3::new(delta.x, 0.0, delta.y);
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
}
