use super::*;
use crate::app::*;
use crate::egui;
use crate::mold::{view_point, world_point};
use crate::sketch::{Op, Shape};
use eframe::egui::{Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::hash::{Hash, Hasher};

impl App {
    pub(crate) fn pan3d(&mut self, d: egui::Vec2) {
        let fwd = -self.cam_dir();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        self.view3d.target += (-right * d.x + up * d.y) * self.view3d.dist * 0.002;
    }

    pub(crate) fn view3d(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let resp = ui.interact(rect, egui::Id::unique("view3d"), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, crate::app::tema::FUNDO_VISTA_3D);

        if resp.hovered() && !resp.dragged() {
            ui.ctx().set_cursor_icon(crate::app::tool_cursor(self.tool));
        }
        let editing = self.interact_3d(ui, rect, &resp);
        if resp.dragged_by(PointerButton::Primary) && !editing {
            let d = resp.drag_delta();
            if ui.input(|i| i.modifiers.shift) {
                self.pan3d(d);
            } else {
                self.view3d.yaw -= d.x * 0.01;
                self.view3d.pitch = (self.view3d.pitch + d.y * 0.01).clamp(-1.55, 1.55);
                self.view3d.perspectiva = None; // girou à mão
            }
        }
        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            self.pan3d(resp.drag_delta());
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            self.view3d.dist = (self.view3d.dist * (1.0 - s * 0.002)).clamp(5.0, 5000.0);
        }

        let eye = self.view3d.target + self.view3d.dist * self.cam_dir();
        let view = glam::camera::rh::view::look_at_mat4(eye, self.view3d.target, Vec3::Y);
        let aspect = rect.width() / rect.height().max(1.0);
        let proj =
            glam::camera::rh::proj::opengl::perspective(45f32.to_radians(), aspect, 1.0, 20000.0);
        let vp: Mat4 = proj * view;
        let off = self.obj.box_offset;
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
        // Qualquer arrasto (câmera, componente em outra vista, valor no painel)
        // usa resolução simples; ao soltar o botão a imagem é refeita em 2x.
        let moving = resp.dragged()
            || ui.input(|i| i.pointer.any_down())
            || (resp.hovered() && ui.input(|i| i.smooth_scroll_delta.y.abs() > 0.5));
        let mut h = std::collections::hash_map::DefaultHasher::new();
        moving.hash(&mut h);
        self.view3d.hash_camera(&mut h);
        (
            pw,
            ph,
            self.solid_version,
            self.mold_key(),
            self.view3d.wireframe,
            self.view3d.assembly,
            self.view3d.assembly_key,
            self.view3d.explosion.to_bits(),
            self.show_nets,
            self.obj.visual_hash(),
            self.obj.combined_key,
        )
            .hash(&mut h);
        (
            self.obj.combined_stale,
            self.obj.box_offset.to_array().map(f32::to_bits),
        )
            .hash(&mut h);
        serde_json::to_string(&self.material)
            .unwrap_or_default()
            .hash(&mut h);
        serde_json::to_string(&self.nets)
            .unwrap_or_default()
            .hash(&mut h);
        let key = h.finish();
        if self.view3d.needs_redraw(key) {
            let ghosts = self.ghosts(moving);
            let img = self.view3d.renderer.render(&super::Frame {
                width: pw,
                height: ph,
                view_proj: vp,
                eye,
                solid: self.view_solid(),
                ghosts: &ghosts,
                wireframe: self.view3d.wireframe,
                material: &self.material,
                max_ss: if moving { 1 } else { 2 },
            });
            self.view3d.store_image(ui.ctx(), img, key);
            if moving {
                // garante o quadro final com suavização depois que o movimento parar
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        if let Some(t) = &self.view3d.tex {
            painter.image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // Pré-visualização do furo num objeto importado: no plano real da face,
        // com o eixo do furo mostrando a profundidade
        let amber = Color32::from_rgb(255, 200, 40);
        let obj_preview = match (self.tool, self.obj.hover_cut) {
            (Tool::Cut3d, Some((id, p, n))) => self.object_cut_preview(id, p, n),
            _ => None,
        };
        if let Some((ring, axis)) = &obj_preview {
            let pts: Vec<Pos2> = ring.iter().filter_map(|q| project(*q)).collect();
            if pts.len() >= 3 {
                painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, amber)));
            }
            if let (Some(a), Some(b)) = (project(axis[0]), project(axis[1])) {
                painter.line_segment([a, b], Stroke::new(1.2, amber.gamma_multiply(0.7)));
                painter.circle_filled(b, 2.5, amber);
            }
        }

        // Pré-visualização do recorte sob o mouse
        if let (true, true, Some((p, n))) = (
            obj_preview.is_none(),
            matches!(self.tool, Tool::Cut3d | Tool::Finish | Tool::Place),
            self.cut_hover,
        ) {
            let v = crate::picking::face_view(n);
            let depth = p[v.depth_axis()];
            let at = self.snap_pt(view_point(v, p));
            let geoms = if self.tool == Tool::Finish {
                self.finish.shapes(at, n[v.depth_axis()] < 0.0)
            } else if self.tool == Tool::Place {
                vec![self.prim.geometry(at)]
            } else {
                vec![self.cut_spec.geometry(at)]
            };
            let (color, width) = if self.tool == Tool::Place {
                (Color32::from_rgb(130, 230, 130), 2.0)
            } else if self.tool == Tool::Finish {
                (Color32::from_rgb(120, 220, 255), 1.0)
            } else {
                (Color32::from_rgb(255, 200, 40), 2.0)
            };
            for g in geoms {
                let pts: Vec<Pos2> = Shape::new(g, Op::Cut)
                    .outline()
                    .iter()
                    .filter_map(|q| project(world_point(v, *q, depth) + off))
                    .collect();
                if pts.len() >= 3 {
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(width, color)));
                }
            }
        }

        // Regiões de parede fina da última análise (só se o sólido não mudou)
        if let (true, true, Some((_, r))) = (
            self.print.show_thin,
            self.print.thick_is_current(self.solid_version),
            &self.print.thick,
        ) {
            for s in &r.thin {
                if let Some(p) = project(s.pos + off) {
                    let k = (s.thickness / r.limit.max(0.1)).clamp(0.0, 1.0);
                    let col = Color32::from_rgb(255, (60.0 + 160.0 * k) as u8, 40);
                    painter.circle_filled(p, 4.0, col);
                    painter.circle_stroke(p, 5.5, Stroke::new(1.0, Color32::BLACK));
                }
            }
        }

        // Regiões de balanço que precisam de apoio (verificação de impressão)
        if let (true, Some(r)) = (self.print.show_overhangs, &self.print.report)
            && self.print.report_is_current(self.check_stamp())
        {
            for x in r.overhang.regions.iter().filter(|x| x.needs_support) {
                if let Some(p) = project(x.center + if r.world { Vec3::ZERO } else { off }) {
                    let rad = (x.area.sqrt() * 0.25).clamp(5.0, 14.0);
                    painter.circle_stroke(
                        p,
                        rad,
                        Stroke::new(2.5, Color32::from_rgb(255, 160, 40)),
                    );
                    painter.circle_filled(p, 2.5, Color32::from_rgb(255, 160, 40));
                }
            }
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
            match self.view3d.perspectiva {
                Some(p) => format!("3D · {}", p.nome()),
                None => "3D".to_string(),
            },
            FontId::proportional(14.0),
            crate::app::tema::TEXTO_VISTA,
        );
        painter.text(
            rect.right_bottom() + egui::vec2(-6.0, -4.0),
            Align2::RIGHT_BOTTOM,
            "arrastar orbita · Shift move · roda zoom",
            FontId::proportional(crate::app::tema::TEXTO_MIN_PX),
            crate::app::tema::DICA_3D,
        );
        if self.solid.is_none()
            && self.molds.is_empty()
            && self.obj.list.is_empty()
            && rect.width() > 170.0
        {
            let width = (rect.width() - 30.0).clamp(150.0, 360.0);
            let title = painter.layout(
                "Comece pela aba Componentes".into(),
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
        self.view3d.cam_dir()
    }
}
