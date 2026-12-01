use super::*;

pub(crate) fn to_screen(rect: Rect, vw: View2D, p: Vec2) -> Pos2 {
    Pos2::new(
        rect.center().x + (p.x - vw.pan.x) * vw.zoom,
        rect.center().y - (p.y - vw.pan.y) * vw.zoom,
    )
}

pub(crate) fn to_world(rect: Rect, vw: View2D, s: Pos2) -> Vec2 {
    Vec2::new(
        vw.pan.x + (s.x - rect.center().x) / vw.zoom,
        vw.pan.y - (s.y - rect.center().y) / vw.zoom,
    )
}

impl App {
    pub(crate) fn view2d(&mut self, ui: &mut egui::Ui, kind: ViewKind, rect: Rect) {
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

    pub(crate) fn pan3d(&mut self, d: egui::Vec2) {
        let fwd = -self.cam_dir();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        self.target += (-right * d.x + up * d.y) * self.dist * 0.002;
    }

    pub(crate) fn view3d(&mut self, ui: &mut egui::Ui, rect: Rect) {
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

    pub(crate) fn cam_dir(&self) -> Vec3 {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        )
    }
}
