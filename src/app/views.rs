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
    /// Rascunho de uma forma, como no AutoCAD: ou arrasta (pressiona, move,
    /// solta) ou clica o primeiro ponto, move o mouse e clica o segundo.
    /// Devolve `true` quando o segundo ponto foi dado e a forma deve ser criada.
    fn draft_step(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        kind: ViewKind,
        rect: Rect,
        vw: View2D,
        hover: Option<Vec2>,
    ) -> bool {
        let here = matches!(self.draft, Some((k, _)) if k == kind);
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(h) = resp.interact_pointer_pos()
        {
            // início do arrasto: usa a posição de origem do clique
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(h);
            self.draft = Some((kind, self.snap_world(kind, rect, vw, origin)));
            return false;
        }
        if resp.clicked_by(PointerButton::Primary) {
            if here {
                return true;
            }
            if let Some(p) = hover {
                self.draft = Some((kind, p));
            }
            return false;
        }
        here && resp.drag_stopped()
    }

    pub(crate) fn view2d(&mut self, ui: &mut egui::Ui, kind: ViewKind, rect: Rect) {
        let i = kind.index();
        let resp = ui.interact(
            rect,
            egui::Id::unique(("view2d", i)),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, super::tema::FUNDO_VISTA_2D);
        let mut vw = self.views[i];

        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            let d = resp.drag_delta();
            vw.pan.x -= d.x / vw.zoom;
            vw.pan.y += d.y / vw.zoom;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        // duplo clique no botão do meio: enquadrar tudo (zoom extents do AutoCAD)
        if resp.double_clicked_by(PointerButton::Middle) {
            self.focus_box = None;
            self.focus[i] = true;
        }
        // Zoom janela (comando ZW): arrasta um retângulo e a vista enquadra a área
        let mut zoom_rect: Option<Rect> = None;
        if self.chrome.cmd.zoom_window {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ZoomIn);
            if resp.drag_started_by(PointerButton::Primary)
                && let Some(o) = ui.input(|i| i.pointer.press_origin())
            {
                self.chrome.cmd.zoom_start = Some((kind, to_world(rect, vw, o)));
            }
            if let Some((k, start)) = self.chrome.cmd.zoom_start
                && k == kind
                && let Some(p) = ui.input(|i| i.pointer.latest_pos())
            {
                let end = to_world(rect, vw, p);
                zoom_rect = Some(Rect::from_two_pos(
                    to_screen(rect, vw, start),
                    to_screen(rect, vw, end),
                ));
                if resp.drag_stopped() {
                    let (a, b) = (start.min(end), start.max(end));
                    let size = b - a;
                    if size.x > 1e-3 && size.y > 1e-3 {
                        vw.zoom = (rect.width() / size.x)
                            .min(rect.height() / size.y)
                            .clamp(0.01, 200.0)
                            * 0.95;
                        vw.pan = (a + b) / 2.0;
                    }
                    self.chrome.cmd.zoom_window = false;
                    self.chrome.cmd.zoom_start = None;
                    zoom_rect = None;
                }
            }
        }
        if let (true, Some(h)) = (resp.hovered(), resp.hover_pos()) {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 {
                let anchor = to_world(rect, vw, h);
                vw.zoom = (vw.zoom * (1.0 + s * 0.002)).clamp(0.01, 200.0);
                vw.pan.x = anchor.x - (h.x - rect.center().x) / vw.zoom;
                vw.pan.y = anchor.y + (h.y - rect.center().y) / vw.zoom;
            }
        }
        if self.focus[i] {
            if let Some((lo, hi)) = self.focus_box.or_else(|| self.content_box()) {
                let (a, b) = view_rect(kind, lo, hi);
                let size = (b - a).max(Vec2::splat(1.0));
                vw.zoom = (rect.width() / (size.x * 1.4))
                    .min(rect.height() / (size.y * 1.4))
                    .clamp(0.01, 80.0);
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
            super::tema::EIXO_X,
        );
        line(
            to_screen(rect, vw, Vec2::new(0.0, w0.y)),
            to_screen(rect, vw, Vec2::new(0.0, w1.y)),
            super::tema::EIXO_Y,
        );

        // Objetos 3D importados (caixa envolvente)
        for o in self.obj.list.iter().filter(|o| o.visible) {
            let Some((lo, hi)) = o.bounds() else { continue };
            // as vistas mostram a caixa parada: os objetos entram no referencial dela
            let (a, b) = view_rect(kind, lo - self.obj.box_offset, hi - self.obj.box_offset);
            let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
            let cor = if self.obj.selected.contains(&o.id) {
                Color32::from_rgb(255, 190, 90)
            } else {
                Color32::from_rgb(190, 160, 120)
            };
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(205, 170, 130, 30));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, cor), StrokeKind::Middle);
            painter.text(
                r.left_top() + egui::vec2(3.0, 2.0),
                Align2::LEFT_TOP,
                &o.name,
                FontId::proportional(super::tema::TEXTO_MIN_PX),
                cor,
            );
        }

        // Moldes (referência)
        for (mi, m) in self.molds.iter().enumerate().filter(|(_, m)| m.visible) {
            let sel = self.sel_mold == Some(mi);
            let (lo, hi) = m.body_box();
            let (a, b) = view_rect(kind, lo, hi);
            let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
            let green = if sel {
                Color32::from_rgb(160, 230, 160)
            } else {
                legend_color(4)
            };
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(120, 170, 120, 26));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, green), StrokeKind::Middle);
            painter.text(
                r.left_top() + egui::vec2(3.0, 2.0),
                Align2::LEFT_TOP,
                &m.comp.name,
                FontId::proportional(super::tema::TEXTO_MIN_PX),
                green,
            );
            for c in &m.comp.connectors {
                let (clo, chi) = m.world_box(c.min, c.max);
                let (a, b) = view_rect(kind, clo, chi);
                if m.connector_view(c) == kind {
                    // Na vista em que a face aparece de frente, desenha o perfil real.
                    let pk = ports::resolve_connector(c.kind, &c.name);
                    let size = (b - a).abs();
                    let geom = ports::profile(pk, (a + b) / 2.0, size.x, size.y);
                    let pts: Vec<Pos2> = Shape::new(geom, Op::Cut)
                        .outline()
                        .iter()
                        .map(|p| to_screen(rect, vw, *p))
                        .collect();
                    if pts.len() >= 3 {
                        painter.add(egui::Shape::closed_line(
                            pts,
                            Stroke::new(1.0, legend_color(5)),
                        ));
                    }
                } else {
                    let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 170, 60, 40));
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(1.0, legend_color(5)),
                        StrokeKind::Middle,
                    );
                }
            }
            if kind == ViewKind::Top {
                for h in &m.comp.holes {
                    let c = view_point(kind, m.to_world(Vec3::new(h.x, 0.0, h.z)));
                    painter.circle_stroke(
                        to_screen(rect, vw, c),
                        h.diameter / 2.0 * vw.zoom,
                        Stroke::new(1.0, legend_color(5)),
                    );
                }
                for pin in &m.comp.pins {
                    let c = view_point(kind, m.to_world(Vec3::new(pin.x, 0.0, pin.z)));
                    painter.circle_filled(
                        to_screen(rect, vw, c),
                        (pin.d / 2.0 * vw.zoom).max(1.0),
                        legend_color(6).gamma_multiply(0.6),
                    );
                }
            }
        }

        // Projeções das formas manuais das outras vistas (linhas-guia)
        // `hover_sim` só existe nas capturas de documentação (cenários): finge o mouse.
        let hover_pos = resp.hover_pos().or_else(|| {
            self.chrome
                .hover_sim
                .filter(|(k, _)| *k == kind)
                .map(|(_, p)| to_screen(rect, vw, p))
        });
        let hover_world = hover_pos.map(|h| to_world(rect, vw, h));
        for (source, si, (a, b)) in self.projections(kind) {
            let r = Rect::from_two_pos(to_screen(rect, vw, a), to_screen(rect, vw, b));
            let selected = self.selected == Some((source, si));
            let hovered = hover_world.is_some_and(|h| {
                projections::nearest_edge_point(a, b, h).distance(h) * vw.zoom <= 6.0
            });
            let stroke = if selected || hovered {
                Stroke::new(2.0, legend_color(3))
            } else {
                Stroke::new(1.0, legend_color(8))
            };
            painter.rect_stroke(r, 0.0, stroke, StrokeKind::Middle);
        }

        // Formas
        let todas_sel = self.todas_selecionadas();
        for (si, s) in self.sk.view(kind).iter().enumerate() {
            if !self.sk.is_visible(s) {
                continue;
            }
            let travada = self.sk.is_locked(s);
            let world = s.outline();
            let pts: Vec<Pos2> = world.iter().map(|p| to_screen(rect, vw, *p)).collect();
            let base = match s.op {
                Op::Add => legend_color(0),
                Op::Join => legend_color(1),
                Op::Cut => legend_color(2),
            };
            // camada travada: aparece apagada, sem reagir ao mouse
            let base = if travada {
                Color32::from_gray(150).gamma_multiply(0.7)
            } else {
                base
            };
            let sel = self.selected == Some((kind, si)) || todas_sel.contains(&(kind, si));
            let stroke = Stroke::new(
                if sel { 2.5 } else { 1.5 },
                if sel { legend_color(3) } else { base },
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
            // forma oca: mostra a espessura da parede com o contorno interno tracejado
            if s.wall > 0.0 {
                for inner in crate::solid::wall_inner(s) {
                    let mut pts: Vec<Pos2> =
                        inner.iter().map(|p| to_screen(rect, vw, *p)).collect();
                    if let Some(&first) = pts.first() {
                        pts.push(first);
                    }
                    painter.extend(egui::Shape::dashed_line(
                        &pts,
                        Stroke::new(1.0, base.gamma_multiply(0.8)),
                        4.0,
                        3.0,
                    ));
                }
            }
            // O rótulo de profundidade só aparece na forma selecionada ou sob o
            // mouse; escrever um por forma virava um borrão (ex.: texto gravado).
            let hovered_shape = !sel && !travada && hover_world.is_some_and(|h| s.contains(h));
            if let (true, Op::Cut | Op::Join, Some((a, b))) = (sel || hovered_shape, s.op, s.span) {
                painter.text(
                    to_screen(rect, vw, s.center()),
                    Align2::CENTER_CENTER,
                    format!(
                        "{} {} {:.0} a {:.0}",
                        if s.op == Op::Cut { "cego" } else { "une" },
                        kind.depth_axis_name(),
                        a,
                        b
                    ),
                    FontId::proportional(super::tema::TEXTO_MIN_PX),
                    base,
                );
            }
        }

        // Alças de redimensionar da forma selecionada (formas simples)
        if self.tool == Tool::Select
            && let Some((sk, si)) = self.selected.filter(|(k, _)| *k == kind)
            && self.can_handle(sk, si)
        {
            let over = hover_world.and_then(|h| self.handle_at(kind, h, vw.zoom));
            let active = self.drag_handle.map(|(_, _, h)| h);
            for (h, pos) in crate::handles::handles(&self.sk.view(sk)[si]) {
                let c = to_screen(rect, vw, pos);
                let hot = over == Some(h) || active == Some(h);
                let r = Rect::from_center_size(c, egui::Vec2::splat(if hot { 10.0 } else { 8.0 }));
                painter.rect(
                    r,
                    1.0,
                    if hot { legend_color(3) } else { Color32::WHITE },
                    Stroke::new(1.5, Color32::from_rgb(40, 90, 170)),
                    StrokeKind::Middle,
                );
            }
        }

        // Linhas-guia avulsas (por cima das formas, pois são anotações)
        for (gi, (a, b)) in self.guides.view(kind).iter().enumerate() {
            let sp = to_screen(rect, vw, *a);
            let ep = to_screen(rect, vw, *b);
            let selected = self.sel_guide == Some((kind, gi));
            let hovered = hover_world.is_some_and(|h| {
                projections::nearest_on_segment(*a, *b, h).distance(h) * vw.zoom <= 6.0
            });
            let (color, width) = if selected || hovered {
                (legend_color(3), 2.0)
            } else {
                (legend_color(7), 1.0)
            };
            painter.extend(egui::Shape::dashed_line(
                &[sp, ep],
                Stroke::new(width, color),
                7.0,
                5.0,
            ));
            for p in [sp, ep] {
                painter.circle_filled(p, width + 1.0, color);
            }
        }

        // Parafusos livres da tampa (marcadores na vista Superior)
        if kind == ViewKind::Top {
            let r = enclosure::post_diameter(&self.enc) / 2.0 * vw.zoom;
            for [x, z] in &self.enc.lid_screws {
                let c = to_screen(rect, vw, Vec2::new(*x, -*z));
                let col = Color32::from_rgb(120, 200, 255);
                painter.circle_stroke(c, r, Stroke::new(1.5, col));
                painter.line_segment(
                    [c - egui::vec2(4.0, 0.0), c + egui::vec2(4.0, 0.0)],
                    Stroke::new(1.0, col),
                );
                painter.line_segment(
                    [c - egui::vec2(0.0, 4.0), c + egui::vec2(0.0, 4.0)],
                    Stroke::new(1.0, col),
                );
            }
        }

        if resp.hovered() {
            ui.ctx().set_cursor_icon(flow::tool_cursor(self.tool));
        }
        // sobre uma alça de redimensionar o cursor muda (vale mais que o da ferramenta)
        if self.tool == Tool::Select {
            let over = hover_world.and_then(|h| self.handle_at(kind, h, vw.zoom));
            if let Some(h) = over.or(self.drag_handle.map(|(_, _, h)| h)) {
                ui.ctx().set_cursor_icon(editing::handle_cursor(h));
            }
        }

        // Entrada do mouse
        let mut hover_hit = hover_pos.map(|h| self.snap_hit(kind, rect, vw, h));
        // Polilinha: o próximo ponto é puxado para 90° (ou para os eixos), exceto
        // quando um snap de objeto (ponto final, centro...) já o capturou.
        // (Linha de construção e ranhura também: a partir do ponto inicial, sem segmento anterior.)
        let mut polar: Option<polar::Polar> = None;
        let origem_polar: Option<(Vec2, Option<Vec2>)> = match self.tool {
            Tool::Poly => match &self.poly {
                Some((k, pts)) if *k == kind => pts
                    .last()
                    .map(|&u| (u, pts.len().checked_sub(2).map(|i| pts[i]))),
                _ => None,
            },
            Tool::Guide | Tool::Slot => match self.draft {
                Some((k, ini)) if k == kind => Some((ini, None)),
                _ => None,
            },
            _ => None,
        };
        let tol_polar = if ui.input(|i| i.modifiers.shift) {
            polar::TOL_ORTO
        } else {
            polar::TOL
        };
        if let (Some((ultimo, anterior)), Some(h)) = (origem_polar, hover_hit)
            && h.kind.is_none()
        {
            let r = polar::ajustar(anterior, ultimo, h.p, tol_polar, self.snap);
            if r.trava.is_some() {
                hover_hit = Some(snap::SnapHit { p: r.p, kind: None });
                polar = Some(r);
            }
        }
        let hover_w = hover_hit.map(|h| h.p);
        if let Some(p) = hover_w {
            self.chrome.cmd.view = kind;
            self.chrome.cmd.cursor = p;
        }
        let press_w = resp.interact_pointer_pos().map(|h| {
            let hit = self.snap_hit(kind, rect, vw, h);
            match origem_polar {
                // o ponto clicado também é puxado para 90°/eixos, como o da prévia
                Some((ultimo, anterior)) if hit.kind.is_none() => {
                    let r = polar::ajustar(anterior, ultimo, hit.p, tol_polar, self.snap);
                    if r.trava.is_some() { r.p } else { hit.p }
                }
                _ => hit.p,
            }
        });
        let press_raw = resp.interact_pointer_pos().map(|h| to_world(rect, vw, h));
        let preview = Stroke::new(1.5, Color32::from_rgb(255, 255, 120));
        if let Some(payload) = resp.dnd_release_payload::<DragPayload>()
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
        {
            let at = self.snap_world(kind, rect, vw, pos);
            self.drop_payload(*payload, kind, at, 0.0);
        }

        // Menu de botão direito: seleciona o que está sob o mouse e oferece ações.
        // (arrastar com o botão direito continua deslocando a vista)
        if resp.secondary_clicked()
            && let Some(p) = resp.interact_pointer_pos().map(|h| to_world(rect, vw, h))
        {
            self.select_at(kind, p, vw.zoom);
        }
        resp.context_menu(|ui| self.view_context_menu(ui));

        // durante o zoom janela o arrasto não desenha nem seleciona
        let ferramenta = if self.chrome.cmd.zoom_window || self.editando() {
            Tool::Cut3d
        } else {
            self.tool
        };
        match ferramenta {
            // O corte por face acontece só na vista 3D.
            Tool::Cut3d | Tool::Finish => {}
            Tool::LidScrew => {
                if let Some(p) = hover_w {
                    if kind == ViewKind::Top {
                        let r = enclosure::post_diameter(&self.enc) / 2.0 * vw.zoom;
                        painter.circle_stroke(to_screen(rect, vw, p), r, preview);
                        if resp.clicked_by(PointerButton::Primary) {
                            self.add_lid_screw(p.x, -p.y);
                        }
                    } else if resp.clicked_by(PointerButton::Primary) {
                        self.status = "Posicione parafusos livres na vista Superior.".into();
                    }
                }
            }
            Tool::Place => {
                if let Some(p) = hover_w {
                    let pts: Vec<Pos2> = Shape::new(self.prim.geometry(p), self.new_op)
                        .outline()
                        .iter()
                        .map(|q| to_screen(rect, vw, *q))
                        .collect();
                    painter.add(egui::Shape::closed_line(pts, preview));
                    if resp.clicked_by(PointerButton::Primary) {
                        self.place_primitive(kind, p, None);
                    }
                }
            }
            Tool::Feature => {
                if resp.clicked_by(PointerButton::Primary)
                    && let Some(p) = hover_w
                {
                    self.place_feature_at(kind, p);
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
                let grab = if resp.drag_started_by(PointerButton::Primary) {
                    // a alça é pega onde o botão foi pressionado (o arrasto só começa
                    // alguns pixels depois, com o ponteiro já fora da alça)
                    ui.input(|i| i.pointer.press_origin())
                        .map(|o| to_world(rect, vw, o))
                        .and_then(|p| self.handle_at(kind, p, vw.zoom))
                } else {
                    None
                };
                if let (Some(h), Some((_, si))) = (grab, self.selected) {
                    self.push_undo_named("Editar na vista");
                    self.drag_handle = Some((kind, si, h));
                    self.drag = None;
                    self.drag_mold = None;
                    self.drag_guide = None;
                } else if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(p) = press_raw {
                        let mi = if matches!(self.tab, Tab::Molds | Tab::Fritz) {
                            hit_mold(self, p)
                        } else {
                            None
                        };
                        let hit = if mi.is_some() {
                            None
                        } else {
                            self.sk
                                .view(kind)
                                .iter()
                                .rposition(|s| self.sk.is_pickable(s) && s.contains(p))
                        };
                        let gh = if mi.is_some() || hit.is_some() {
                            None
                        } else {
                            self.guide_hit(kind, p, 6.0 / vw.zoom.max(0.001))
                        };
                        // arrastar uma forma que já está numa seleção múltipla move todas
                        let na_multipla = hit.is_some_and(|h| {
                            let t = self.todas_selecionadas();
                            t.len() > 1 && t.contains(&(kind, h))
                        });
                        if !na_multipla {
                            self.selected = hit.map(|h| (kind, h));
                            self.limpar_extras();
                        }
                        self.sel_guide = gh.map(|g| (kind, g));
                        if let Some(h) = hit {
                            self.push_undo_named("Editar na vista");
                            self.drag = Some((
                                if na_multipla {
                                    self.itens_da_selecao()
                                } else {
                                    self.group_shapes(kind, h)
                                },
                                p,
                            ));
                            self.drag_mold = None;
                            self.drag_guide = None;
                            self.sel_mold = None;
                        } else if let Some(gi) = gh {
                            self.push_undo_named("Editar na vista");
                            let (a, b) = self.guides.view(kind)[gi];
                            self.drag_guide = Some((kind, gi, p, a, b));
                            self.drag = None;
                            self.drag_mold = None;
                            self.sel_mold = None;
                        } else {
                            let mi = hit_mold(self, p);
                            if mi.is_some() {
                                self.push_undo_named("Editar na vista");
                            }
                            self.sel_mold = mi;
                            self.drag_mold = mi.map(|i| (i, self.molds[i].pos, p));
                            self.drag = None;
                            self.drag_guide = None;
                            if mi.is_none() {
                                // arrasto no vazio: seleção por janela
                                self.chrome.multi.janela = Some((kind, p));
                            }
                        }
                    }
                } else if resp.dragged_by(PointerButton::Primary) {
                    if let (Some((hk, hi, h)), Some(p)) = (self.drag_handle, press_w) {
                        if hk == kind {
                            if let Some(shape) = self.sk.view_mut(hk).get_mut(hi) {
                                crate::handles::resize(shape, h, p);
                                if let Some((w, hh)) = shape.size() {
                                    self.status = format!("{w:.1} × {hh:.1} mm");
                                }
                            }
                            self.dirty = true;
                        }
                    } else if let (Some((items, start)), Some(p)) = (self.drag.clone(), press_raw) {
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
                    } else if let (Some((gk, gi, start, a0, b0)), Some(p)) =
                        (self.drag_guide, press_raw)
                    {
                        let d = self.snap_pt(p - start);
                        if let Some(g) = self.guides.view_mut(gk).get_mut(gi) {
                            *g = (a0 + d, b0 + d);
                        }
                        self.dirty = true;
                    }
                } else if resp.clicked_by(PointerButton::Primary)
                    && let Some(p) = press_raw
                {
                    let mi = if matches!(self.tab, Tab::Molds | Tab::Fritz) {
                        hit_mold(self, p)
                    } else {
                        None
                    };
                    let hit = if mi.is_some() {
                        None
                    } else {
                        self.sk
                            .view(kind)
                            .iter()
                            .rposition(|s| self.sk.is_pickable(s) && s.contains(p))
                    };
                    let gh = if mi.is_some() || hit.is_some() {
                        None
                    } else {
                        self.guide_hit(kind, p, 6.0 / vw.zoom.max(0.001))
                    };
                    let ctrl = ui.input(|i| i.modifiers.command);
                    if let (true, Some(h)) = (ctrl, hit) {
                        // Ctrl+clique soma ou tira a forma da seleção
                        self.alternar_selecao(kind, h);
                    } else {
                        // clicar de novo no que já está selecionado tira a seleção
                        let (prev, prev_guide, prev_mold) =
                            (self.selected, self.sel_guide, self.sel_mold);
                        let era_multipla = self.todas_selecionadas().len() > 1;
                        self.selected = hit.map(|h| (kind, h));
                        self.limpar_extras();
                        self.sel_guide = gh.map(|g| (kind, g));
                        self.sel_mold = if hit.is_none() && gh.is_none() {
                            hit_mold(self, p)
                        } else {
                            None
                        };
                        if self.selected.is_some() && self.selected == prev && !era_multipla {
                            self.selected = None;
                        }
                        if self.sel_guide.is_some() && self.sel_guide == prev_guide {
                            self.sel_guide = None;
                        }
                        if self.sel_mold.is_some() && self.sel_mold == prev_mold {
                            self.sel_mold = None;
                        }
                    }
                }
                if resp.drag_stopped() {
                    // aplica a posição em que o botão foi solto (o egui atrasa a
                    // resposta de arrasto em um quadro)
                    if let Some((hk, hi, h)) = self.drag_handle {
                        let last = ui.input(|i| i.pointer.latest_pos());
                        if let (true, Some(pos)) = (hk == kind, last) {
                            let p = self.snap_world(kind, rect, vw, pos);
                            if let Some(shape) = self.sk.view_mut(hk).get_mut(hi) {
                                crate::handles::resize(shape, h, p);
                            }
                            self.dirty = true;
                        }
                    }
                    self.drag = None;
                    self.drag_mold = None;
                    self.drag_guide = None;
                    self.drag_handle = None;
                }
                // duplo clique abre as propriedades do que está sob o mouse
                if resp.double_clicked_by(PointerButton::Primary)
                    && let Some(p) = press_raw
                {
                    self.select_at(kind, p, vw.zoom);
                    if self.selected.is_some() {
                        self.select_ribbon_tab(RibbonTab::Sketch);
                    } else if self.sel_mold.is_some() {
                        self.tab = Tab::Molds;
                    }
                }
            }
            Tool::Rect | Tool::Circle | Tool::Slot | Tool::Polygon => {
                let commit = self.draft_step(ui, &resp, kind, rect, vw, hover_w);
                if let (Some((k, start)), Some(end)) = (self.draft, press_w.or(hover_w))
                    && k == kind
                {
                    let sp = to_screen(rect, vw, start);
                    let ep = to_screen(rect, vw, end);
                    let geom = match self.tool {
                        Tool::Rect => {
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
                        }
                        Tool::Circle => {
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
                        }
                        Tool::Slot => {
                            let geom = self.slot_geometry(start, end);
                            painter.line_segment(
                                [sp, ep],
                                Stroke::new(1.0, Color32::from_white_alpha(120)),
                            );
                            let pts: Vec<Pos2> = Shape::new(geom.clone(), self.new_op)
                                .outline()
                                .iter()
                                .map(|p| to_screen(rect, vw, *p))
                                .collect();
                            painter.add(egui::Shape::closed_line(pts, preview));
                            if let Geometry::Slot { length, width, .. } = &geom {
                                painter.text(
                                    ep + egui::vec2(8.0, 8.0),
                                    Align2::LEFT_TOP,
                                    format!("{length:.1} × {width:.1}"),
                                    FontId::proportional(12.0),
                                    Color32::WHITE,
                                );
                            }
                            geom
                        }
                        Tool::Polygon => {
                            let geom = self.regular_geometry(start, end);
                            let pts: Vec<Pos2> = Shape::new(geom.clone(), self.new_op)
                                .outline()
                                .iter()
                                .map(|p| to_screen(rect, vw, *p))
                                .collect();
                            painter.add(egui::Shape::closed_line(pts, preview));
                            painter.text(
                                ep + egui::vec2(8.0, 8.0),
                                Align2::LEFT_TOP,
                                format!("{} lados  r {:.1}", self.poly_sides, start.distance(end)),
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            geom
                        }
                        _ => unreachable!(),
                    };
                    if commit {
                        self.draft = None;
                        self.add_shape(kind, Shape::new(geom, self.new_op));
                    }
                }
                if resp.drag_stopped() {
                    self.draft = None;
                }
            }
            Tool::Guide => {
                let commit = self.draft_step(ui, &resp, kind, rect, vw, hover_w);
                if let (Some((k, start)), Some(end)) = (self.draft, press_w.or(hover_w))
                    && k == kind
                {
                    let sp = to_screen(rect, vw, start);
                    let ep = to_screen(rect, vw, end);
                    painter.extend(egui::Shape::dashed_line(&[sp, ep], preview, 7.0, 5.0));
                    painter.text(
                        ep + egui::vec2(8.0, 8.0),
                        Align2::LEFT_TOP,
                        format!("guia {:.1} mm", start.distance(end)),
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    );
                    if commit {
                        self.draft = None;
                        self.add_guide(kind, start, end);
                    }
                }
                if resp.drag_stopped() {
                    self.draft = None;
                }
            }
            Tool::Poly => {
                if (resp.clicked_by(PointerButton::Primary) || resp.double_clicked())
                    && let Some(p) = hover_w
                {
                    if !matches!(&self.poly, Some((k, _)) if *k == kind) {
                        self.poly = Some((kind, vec![]));
                    }
                    let close_to_first = self.poly.as_ref().is_some_and(|(_, pts)| {
                        pts.len() >= 3
                            && to_screen(rect, vw, pts[0]).distance(to_screen(rect, vw, p)) < 8.0
                    });
                    if close_to_first || resp.double_clicked() {
                        self.finish_poly();
                    } else if let Some((_, pts)) = &mut self.poly {
                        pts.push(p);
                    }
                }
                if let Some((k, pts)) = &self.poly
                    && *k == kind
                {
                    let mut sp: Vec<Pos2> = pts.iter().map(|p| to_screen(rect, vw, *p)).collect();
                    if let Some(h) = hover_w {
                        if let Some(last) = pts.last() {
                            let anterior = pts.len().checked_sub(2).map(|i| pts[i]);
                            draw_polar_info(&painter, rect, vw, anterior, *last, h, polar);
                        }
                        sp.push(to_screen(rect, vw, h));
                    }
                    painter.add(egui::Shape::line(sp, preview));
                }
            }
        }

        // linha de construção e ranhura: ângulo e guia de 90°/eixos durante o desenho
        if matches!(self.tool, Tool::Guide | Tool::Slot)
            && let (Some((ultimo, anterior)), Some(p)) = (origem_polar, press_w.or(hover_w))
        {
            draw_polar_info(&painter, rect, vw, anterior, ultimo, p, polar);
        }
        // comandos de edição (M, CO, MI, O, F, CHA, TR, EX): cliques e pré-visualização
        if self.editando() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if let Some(h) = hover_w {
                self.edicao_previa(&painter, rect, vw, kind, h);
            }
            if resp.clicked_by(PointerButton::Primary)
                && let Some(p) = press_w
            {
                self.edicao_clique(kind, p, vw.zoom);
            }
        }
        if let Some((jk, ini)) = self.chrome.multi.janela
            && jk == kind
        {
            if let Some(fim) = press_raw.or(hover_world) {
                let r = Rect::from_two_pos(to_screen(rect, vw, ini), to_screen(rect, vw, fim));
                let cruzando = fim.x < ini.x;
                let cor = if cruzando {
                    Color32::from_rgb(110, 230, 140)
                } else {
                    Color32::from_rgb(80, 160, 255)
                };
                painter.rect(
                    r,
                    0.0,
                    cor.gamma_multiply(0.12),
                    Stroke::new(1.0, cor),
                    StrokeKind::Middle,
                );
                if resp.drag_stopped() {
                    self.chrome.multi.janela = None;
                    let ctrl = ui.input(|i| i.modifiers.command);
                    self.selecionar_janela(kind, ini, fim, ctrl);
                }
            } else if resp.drag_stopped() {
                self.chrome.multi.janela = None;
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
        if let Some(r) = zoom_rect {
            painter.rect(
                r,
                0.0,
                Color32::from_rgba_unmultiplied(80, 160, 255, 40),
                Stroke::new(1.5, Color32::from_rgb(80, 160, 255)),
                StrokeKind::Middle,
            );
        }
        // Texto digitado (linha de comando / medida), junto ao cursor
        if !self.chrome.cmd.buf.is_empty()
            && self.chrome.cmd.view == kind
            && let Some(h) = hover_w
        {
            let at = to_screen(rect, vw, h) + egui::vec2(14.0, 14.0);
            let txt = format!("{}▏", self.chrome.cmd.buf);
            let r = painter.text(
                at,
                Align2::LEFT_TOP,
                &txt,
                FontId::monospace(14.0),
                Color32::BLACK,
            );
            painter.rect_filled(r.expand(3.0), 3.0, Color32::from_rgb(255, 235, 60));
            painter.text(
                at,
                Align2::LEFT_TOP,
                txt,
                FontId::monospace(14.0),
                Color32::BLACK,
            );
        }
        // Marcador do ponto de snap
        if let Some(h) = hover_hit {
            snap::desenhar_marcador(&painter, to_screen(rect, vw, h.p), h.kind);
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
            super::tema::TEXTO_VISTA,
        );
        if let Some(h) = hover_w {
            painter.text(
                rect.left_bottom() + egui::vec2(6.0, -4.0),
                Align2::LEFT_BOTTOM,
                format!("{:.1}, {:.1} mm", h.x, h.y),
                FontId::monospace(12.0),
                super::tema::TEXTO_VISTA_FRACO,
            );
        }
    }
}

/// Ângulo, comprimento e guias de 90° da polilinha em desenho.
fn draw_polar_info(
    painter: &egui::Painter,
    rect: Rect,
    vw: View2D,
    anterior: Option<Vec2>,
    ultimo: Vec2,
    p: Vec2,
    polar: Option<polar::Polar>,
) {
    let len = ultimo.distance(p);
    let verde = Color32::from_rgb(110, 230, 140);
    let travado = polar.and_then(|r| r.trava);
    let cor = if travado.is_some() {
        verde
    } else {
        Color32::WHITE
    };
    // guia tracejada ao longo da direção travada
    if let Some(r) = polar.filter(|r| r.trava.is_some()) {
        let ponta = ultimo + r.dir * (len + 4000.0 / vw.zoom.max(0.01));
        painter.extend(egui::Shape::dashed_line(
            &[to_screen(rect, vw, ultimo), to_screen(rect, vw, ponta)],
            Stroke::new(1.0, verde.gamma_multiply(0.7)),
            6.0,
            4.0,
        ));
    }
    let mut texto = format!("{len:.1} mm");
    if let Some(a) = anterior {
        let interno = polar::angulo_interno(a, ultimo, p);
        texto += &format!("  ∠ {interno:.0}°");
        // arco do ângulo interno
        let (u0, u1) = (
            (a - ultimo).try_normalize().unwrap_or(Vec2::X),
            (p - ultimo).try_normalize().unwrap_or(Vec2::X),
        );
        let r = 22.0 / vw.zoom.max(0.01);
        let (a0, a1) = (u0.to_angle(), u1.to_angle());
        let mut d = (a1 - a0).rem_euclid(std::f32::consts::TAU);
        if d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        if (interno - 90.0).abs() < 0.6 {
            // ângulo reto: quadradinho no canto, como nos desenhos técnicos
            let s = 12.0 / vw.zoom.max(0.01);
            painter.add(egui::Shape::line(
                vec![
                    to_screen(rect, vw, ultimo + u0 * s),
                    to_screen(rect, vw, ultimo + (u0 + u1) * s),
                    to_screen(rect, vw, ultimo + u1 * s),
                ],
                Stroke::new(1.5, verde),
            ));
            texto += " (reto)";
        } else {
            let arco: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let t = a0 + d * (i as f32 / 16.0);
                    to_screen(rect, vw, ultimo + Vec2::from_angle(t) * r)
                })
                .collect();
            painter.add(egui::Shape::line(
                arco,
                Stroke::new(1.0, cor.gamma_multiply(0.8)),
            ));
        }
    } else {
        texto += &format!(
            "  {:.0}°",
            (p - ultimo).to_angle().to_degrees().rem_euclid(360.0)
        );
    }
    if travado.is_some() {
        texto += "  (travado)";
    }
    let at = to_screen(rect, vw, p) + egui::vec2(8.0, 8.0);
    painter.text(at, Align2::LEFT_TOP, texto, FontId::proportional(12.0), cor);
}
