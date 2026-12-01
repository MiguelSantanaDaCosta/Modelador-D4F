use super::*;

impl App {
    pub(crate) fn side_panel(&mut self, ui: &mut egui::Ui) {
        // Só serializa o projeto quando há entrada capaz de editar o painel
        // (clique, arrasto, teclado); em repouso o quadro não paga esse custo.
        let may_edit = ui.input(|i| {
            i.pointer.any_down()
                || i.pointer.any_released()
                || i.events
                    .iter()
                    .any(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone))
        });
        let before = may_edit.then(|| self.project());
        let before_bytes = before.as_ref().and_then(|b| serde_json::to_vec(b).ok());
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
            ui.selectable_value(&mut self.tab, Tab::Finish, "Acabamentos");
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
        ui.horizontal(|ui| {
            ui.small("Peça ativa:");
            if ui
                .selectable_label(self.enc_part == enclosure::Part::Base, "Caixa")
                .clicked()
            {
                self.set_active_part(enclosure::Part::Base);
            }
            if ui
                .selectable_label(self.enc_part == enclosure::Part::Lid, "Tampa")
                .clicked()
            {
                self.set_active_part(enclosure::Part::Lid);
            }
            ui.small("(recebe recortes manuais e exportação)");
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(self.tab)
            .show(ui, |ui| match self.tab {
                Tab::Draw => self.tab_draw(ui),
                Tab::Molds => self.tab_molds(ui),
                Tab::Finish => self.tab_finish(ui),
                Tab::Fritz => self.tab_fritzing(ui),
                Tab::Enc => self.tab_enclosure(ui),
                Tab::Print => self.tab_print(ui),
            });
        // Um gesto de edição no painel também inclui moldes, conexões e parâmetros.
        if let Some(before) = before
            && epoch == self.history_epoch
            && before_bytes != serde_json::to_vec(&self.project()).ok()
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

    pub(crate) fn tab_draw(&mut self, ui: &mut egui::Ui) {
        ui.label("Ferramenta");
        for (t, n) in [
            (Tool::Select, "Selecionar / mover"),
            (Tool::Rect, "Retângulo"),
            (Tool::Circle, "Círculo"),
            (Tool::Slot, "Slot / oblongo"),
            (Tool::Polygon, "Polígono regular"),
            (Tool::Poly, "Linha / polígono livre"),
            (Tool::Guide, "Linha-guia avulsa"),
            (Tool::Cut3d, "Corte na face (clicar no 3D)"),
        ] {
            if ui.selectable_label(self.tool == t, n).clicked() {
                self.set_tool(t);
            }
        }
        if self.tool == Tool::Cut3d {
            self.cut3d_controls(ui);
        }
        ui.add_space(4.0);
        ui.label("Novas formas");
        ui.horizontal(|ui| {
            for op in [Op::Add, Op::Join, Op::Cut] {
                ui.selectable_value(&mut self.new_op, op, op.label());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Slot");
            ui.add(
                egui::DragValue::new(&mut self.slot_width)
                    .speed(0.1)
                    .range(0.1..=500.0)
                    .suffix(" mm"),
            );
            ui.label("Lados");
            ui.add(egui::DragValue::new(&mut self.poly_sides).range(3..=64));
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
        ui.small("Retângulo, círculo e slot: arrastar. Polígono regular: arraste do centro ao vértice. Linha livre: clique nos pontos; duplo clique, Enter ou clicar no 1º ponto fecha; Esc cancela. Linha-guia: arraste; Del apaga.");
        ui.small(
            "2D: scroll = zoom, botão direito/meio = pan. 3D: arrastar = orbitar, Shift = pan.",
        );
        ui.small("Ctrl+Z desfaz, Ctrl+Y refaz, Del exclui, Ctrl+S salva.");
        ui.separator();
        ui.checkbox(&mut self.wireframe, "Wireframe no 3D");
        ui.checkbox(&mut self.show_projections, "Linhas-guia das outras vistas");
        ui.small("Projeções em linha fina; a selecionada ou sob o mouse fica em negrito. O snap usa as bordas.");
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

    /// Acabamentos: texto, ventilação e textura aplicados numa face do 3D.
    pub(crate) fn tab_finish(&mut self, ui: &mut egui::Ui) {
        use finish::{FinishKind, FinishSpec};
        ui.label("Acabamentos");
        ui.small("Escolha o estilo, ajuste as medidas e clique numa face no 3D. Tudo vira geometria real (entra no STL) na peça ativa.");
        ui.separator();
        ui.label("Estilos prontos");
        ui.horizontal_wrapped(|ui| {
            for (name, preset) in FinishSpec::presets() {
                if ui.button(name).clicked() {
                    self.finish = preset;
                    self.set_tool(Tool::Finish);
                }
            }
        });
        ui.separator();
        let mut kind = self.finish.kind;
        egui::ComboBox::from_id_salt("finish_kind")
            .selected_text(kind.label())
            .show_ui(ui, |ui| {
                for k in FinishKind::ALL {
                    ui.selectable_value(&mut kind, k, k.label());
                }
            });
        if kind != self.finish.kind {
            self.finish.set_kind(kind);
        }
        let f = &mut self.finish;
        match f.kind {
            FinishKind::Text => {
                ui.text_edit_singleline(&mut f.text);
                ui.add(
                    egui::DragValue::new(&mut f.text_h)
                        .speed(0.1)
                        .range(2.0..=60.0)
                        .prefix("Altura ")
                        .suffix(" mm"),
                );
                ui.small("Letras A–Z (acentos viram a letra base), números e - _ . : + / ! ?");
            }
            FinishKind::Slots | FinishKind::Dots => {
                let dots = f.kind == FinishKind::Dots;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut f.cols)
                            .range(1..=40)
                            .prefix("Colunas "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut f.rows)
                            .range(1..=40)
                            .prefix("Linhas "),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut f.size_a)
                            .speed(0.1)
                            .range(0.3..=100.0)
                            .prefix(if dots { "Ø " } else { "Comprimento " })
                            .suffix(" mm"),
                    );
                    if !dots {
                        ui.add(
                            egui::DragValue::new(&mut f.size_b)
                                .speed(0.1)
                                .range(0.3..=30.0)
                                .prefix("Largura ")
                                .suffix(" mm"),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut f.pitch_x)
                            .speed(0.1)
                            .range(0.3..=100.0)
                            .prefix("Passo X ")
                            .suffix(" mm"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut f.pitch_y)
                            .speed(0.1)
                            .range(0.3..=100.0)
                            .prefix("Passo Y ")
                            .suffix(" mm"),
                    );
                });
                if !dots {
                    ui.checkbox(&mut f.vertical, "Fendas na vertical");
                }
            }
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut f.emboss, false, "Gravado (corta)");
            ui.selectable_value(&mut f.emboss, true, "Relevo (une)");
        });
        ui.add(
            egui::DragValue::new(&mut f.depth)
                .speed(0.05)
                .range(0.1..=20.0)
                .prefix(if f.emboss {
                    "Altura do relevo "
                } else {
                    "Profundidade "
                })
                .suffix(" mm"),
        );
        if f.kind == FinishKind::Slots && !f.emboss {
            ui.small("Para ventilar, a profundidade deve ser maior que a espessura da parede.");
        }
        if ui
            .selectable_label(self.tool == Tool::Finish, "Colocar na face (clicar no 3D)")
            .clicked()
        {
            self.set_tool(Tool::Finish);
        }
        ui.separator();
        ui.label("Aparência no 3D (só visual)");
        ui.horizontal_wrapped(|ui| {
            for (name, color) in render::COLORS {
                let on = self.material.color == color;
                let dark = color.iter().map(|c| *c as u32).sum::<u32>() < 330;
                let text = if dark { Color32::WHITE } else { Color32::BLACK };
                let swatch = egui::Button::new(egui::RichText::new(name).color(text))
                    .fill(Color32::from_rgb(color[0], color[1], color[2]))
                    .selected(on);
                if ui.add(swatch).clicked() {
                    self.material.color = color;
                }
            }
        });
        let mut rgb = self.material.color.map(|c| c as f32 / 255.0);
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            self.material.color = rgb.map(|c| (c * 255.0).round() as u8);
        }
        egui::ComboBox::from_id_salt("material_pattern")
            .selected_text(self.material.pattern.label())
            .show_ui(ui, |ui| {
                for pt in render::Pattern::ALL {
                    ui.selectable_value(&mut self.material.pattern, pt, pt.label());
                }
            });
        if self.material.is_textured() {
            ui.add(
                egui::DragValue::new(&mut self.material.scale)
                    .speed(0.02)
                    .range(0.1..=5.0)
                    .prefix("Tamanho ")
                    .suffix(" mm"),
            );
            ui.add(egui::Slider::new(&mut self.material.strength, 0.0..=1.0).text("Contraste"));
        }
        ui.small("A textura é apenas visual: não altera a malha nem o STL exportado.");
        ui.separator();
        ui.label("Bordas da caixa");
        ui.add(
            egui::DragValue::new(&mut self.enc.corner_r)
                .speed(0.1)
                .range(0.0..=30.0)
                .prefix("Raio dos cantos ")
                .suffix(" mm"),
        );
        ui.add(
            egui::DragValue::new(&mut self.enc.edge_r)
                .speed(0.05)
                .range(0.0..=10.0)
                .prefix("Arestas horizontais ")
                .suffix(" mm"),
        );
        ui.checkbox(&mut self.enc.edge_chamfer, "Chanfro em vez de arredondado");
        ui.small("O raio das arestas é limitado pela espessura da parede, do piso ou da tampa. A caixa é regerada se a atualização automática estiver ligada.");
        ui.separator();
        ui.label(&self.status);
    }

    /// Tipo e medidas do recorte feito clicando numa face no 3D.
    fn cut3d_controls(&mut self, ui: &mut egui::Ui) {
        use cuts::CutKind;
        ui.group(|ui| {
            ui.label("Corte na face");
            let mut kinds = vec![CutKind::Round, CutKind::Rect, CutKind::Slot];
            kinds.extend(
                ports::PortKind::ALL
                    .iter()
                    .filter(|k| !matches!(k, PortKind::Auto | PortKind::Generic))
                    .map(|k| CutKind::Port(*k)),
            );
            let mut chosen = self.cut_spec.kind;
            egui::ComboBox::from_id_salt("cut3d_kind")
                .selected_text(chosen.label())
                .show_ui(ui, |ui| {
                    for k in kinds {
                        ui.selectable_value(&mut chosen, k, k.label());
                    }
                });
            if chosen != self.cut_spec.kind {
                self.cut_spec.set_kind(chosen);
            }
            ui.horizontal(|ui| {
                let spec = &mut self.cut_spec;
                if spec.kind == CutKind::Round {
                    ui.add(
                        egui::DragValue::new(&mut spec.diameter)
                            .speed(0.1)
                            .range(0.5..=200.0)
                            .prefix("Ø ")
                            .suffix(" mm"),
                    );
                } else {
                    ui.add(
                        egui::DragValue::new(&mut spec.width)
                            .speed(0.1)
                            .range(0.5..=300.0)
                            .prefix("L ")
                            .suffix(" mm"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut spec.height)
                            .speed(0.1)
                            .range(0.5..=300.0)
                            .prefix("A ")
                            .suffix(" mm"),
                    );
                }
            });
            ui.add(
                egui::DragValue::new(&mut self.cut_depth)
                    .speed(0.1)
                    .range(1.0..=50.0)
                    .prefix("Profundidade ")
                    .suffix(" mm"),
            );
            ui.small("Passe o mouse sobre uma face do 3D para ver o contorno e clique para cortar. O recorte vai para a peça ativa (Caixa/Tampa) e aparece nas vistas 2D, onde pode ser editado.");
        });
    }

    pub(crate) fn shape_props(&mut self, ui: &mut egui::Ui) {
        if let Some((gk, gi)) = self.sel_guide {
            ui.label("Linha-guia selecionada");
            if let Some((a, b)) = self.guides.view(gk).get(gi) {
                ui.small(format!("{} · {:.1} mm", gk.name(), a.distance(*b)));
            }
            if ui.button("Excluir linha-guia (Del)").clicked() {
                self.delete_selected();
            }
            return;
        }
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
        let mut rotate = false;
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
            Geometry::Slot {
                center,
                length,
                width,
                angle,
            } => {
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(&mut center.x).speed(0.1).prefix("X "))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut center.y).speed(0.1).prefix("Y "))
                        .changed();
                });
                let (mut l, mut w) = (*length, *width);
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut l)
                                .speed(0.1)
                                .range(0.1..=5000.0)
                                .prefix("Comprimento "),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut w)
                                .speed(0.1)
                                .range(0.1..=500.0)
                                .prefix("Largura "),
                        )
                        .changed();
                });
                if l != *length || w != *width {
                    *length = l.max(w);
                    *width = w;
                    changed = true;
                }
                let mut deg = angle.to_degrees().rem_euclid(180.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut deg)
                            .speed(1.0)
                            .range(0.0..=180.0)
                            .prefix("Ângulo ")
                            .suffix("°"),
                    )
                    .changed()
                {
                    *angle = deg.to_radians().rem_euclid(std::f32::consts::PI);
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
        ui.horizontal(|ui| {
            rotate |= ui.button("Girar 90° (R)").clicked();
            delete |= ui.button("Excluir (Del)").clicked();
        });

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
            self.sel_guide = None;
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
            self.sel_guide = None;
            self.dirty = true;
        }
        if rotate {
            self.rotate_selected();
        }
        if delete {
            self.delete_selected();
        }
    }

    pub(crate) fn tab_molds(&mut self, ui: &mut egui::Ui) {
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
                    self.sel_guide = None;
                }
            }
            if ui.button("Componente em branco").clicked() {
                self.molds.push(PlacedMold::new(mold::custom_component(
                    "Novo componente",
                    Vec3::new(40.0, 10.0, 30.0),
                )));
                self.sel_mold = Some(self.molds.len() - 1);
                self.sel_guide = None;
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
                        self.sel_guide = None;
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
                self.sel_guide = None;
            }
        }
        let Some(mi) = self.sel_mold.filter(|&i| i < self.molds.len()) else {
            ui.separator();
            ui.label(&self.status);
            return;
        };
        ui.separator();
        let mut remove = false;
        let mark_box;
        let mut cut_requests: Vec<(ViewKind, Geometry, (f32, f32))> = vec![];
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
            mark_box = ui
                .button("Marcar na caixa e na tampa")
                .on_hover_text("Gera caixa e tampa com os itens marcados abaixo")
                .clicked();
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
            ui.separator();
            ui.label("Marcar na caixa");
            ui.small("Portas e telas viram recortes; parafusos viram suporte com furo piloto (ou furo no piso se a placa já encosta).");
            for g in MarkGroup::ALL {
                let (on, total) = m.comp.mark_count(g);
                if total == 0 {
                    continue;
                }
                ui.horizontal(|ui| {
                    let mut all = on == total;
                    if ui
                        .checkbox(&mut all, format!("{} ({on}/{total})", g.label()))
                        .changed()
                    {
                        m.comp.set_marks(g, all);
                    }
                });
            }
            if m.comp.connectors.is_empty() && m.comp.holes.is_empty() {
                ui.small("Este componente não tem portas, telas ou parafusos cadastrados.");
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
                ui.small("O recorte é cego: 4 mm para fora e a profundidade acima para dentro da face do conector. O perfil Automático é descoberto pelo nome.");
                for ci in 0..m.comp.connectors.len() {
                    let view = m.connector_view(&m.comp.connectors[ci]);
                    let (lo, hi) =
                        m.world_box(m.comp.connectors[ci].min, m.comp.connectors[ci].max);
                    let (a, b) = view_rect(view, lo, hi);
                    let ax = view.depth_axis();
                    let dir = {
                        let mut d = m.comp.connectors[ci].face.dir();
                        for _ in 0..m.rot % 4 {
                            d = Vec3::new(d.z, d.y, -d.x);
                        }
                        d[ax]
                    };
                    let cname = m.comp.connectors[ci].name.clone();
                    let current = m.comp.connectors[ci].kind;
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut m.comp.connectors[ci].mark, "")
                            .on_hover_text("Marcar este item na caixa");
                        ui.label(&cname);
                        egui::ComboBox::from_id_salt(("connkind", mi, ci))
                            .width(150.0)
                            .selected_text(current.label())
                            .show_ui(ui, |ui| {
                                for k in PortKind::ALL {
                                    ui.selectable_value(
                                        &mut m.comp.connectors[ci].kind,
                                        k,
                                        k.label(),
                                    );
                                }
                            });
                    });
                    if ui.button(format!("Recorte: {cname}")).clicked() {
                        let kind = ports::resolve_connector(
                            m.comp.connectors[ci].kind,
                            &m.comp.connectors[ci].name,
                        );
                        let span = if dir > 0.0 {
                            (hi[ax] - wall, hi[ax] + 4.0)
                        } else {
                            (lo[ax] - 4.0, lo[ax] + wall)
                        };
                        let size = (b - a).abs();
                        cut_requests.push((
                            view,
                            ports::profile(kind, (a + b) / 2.0, size.x, size.y),
                            span,
                        ));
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
        for (view, geom, span) in cut_requests {
            let mut s = Shape::new(geom, Op::Cut);
            s.span = Some(span);
            self.add_shape(view, s);
        }
        if mark_box {
            self.mark_on_box();
        }
        if remove {
            self.molds.remove(mi);
            self.sel_mold = None;
        }
        ui.separator();
        ui.label(&self.status);
    }
}
