use super::*;

impl App {
    pub(crate) fn side_panel(&mut self, ui: &mut egui::Ui) {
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

    pub(crate) fn tab_draw(&mut self, ui: &mut egui::Ui) {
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

    pub(crate) fn shape_props(&mut self, ui: &mut egui::Ui) {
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

    pub(crate) fn tab_print(&mut self, ui: &mut egui::Ui) {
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

    pub(crate) fn tab_enclosure(&mut self, ui: &mut egui::Ui) {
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
