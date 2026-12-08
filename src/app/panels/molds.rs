//! Aba Moldes: posição, medidas e conectores dos componentes.

use super::*;

impl App {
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
        ui.horizontal_wrapped(|ui| {
            if ui.button("Adicionar ao projeto").clicked()
                && let Some(c) = self.library.get(self.lib_idx).cloned()
            {
                self.molds.push(PlacedMold::new(c));
                self.sel_mold = Some(self.molds.len() - 1);
                self.sel_guide = None;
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
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.dialog.is_none(),
                    egui::Button::new("Escolher arquivo…"),
                )
                .on_hover_text("Abre o gerenciador de arquivos")
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.browse(&ctx, DialogTarget::MoldStl);
            }
            ui.text_edit_singleline(&mut self.stl_path);
            if ui
                .button("Importar")
                .on_hover_text("Importar o caminho digitado")
                .clicked()
            {
                self.import_stl_mold();
            }
        });
        ui.separator();
        ui.label("No projeto");
        for i in 0..self.molds.len() {
            let n = self.molds[i].comp.name.clone();
            if ui.selectable_label(self.sel_mold == Some(i), n).clicked() {
                // clicar de novo no selecionado tira a seleção
                self.sel_mold = if self.sel_mold == Some(i) {
                    None
                } else {
                    Some(i)
                };
                self.sel_guide = None;
            }
        }
        let Some(mi) = self.sel_mold.filter(|&i| i < self.molds.len()) else {
            ui.separator();
            ui.label(&self.status);
            return;
        };
        ui.separator();
        // Contorno da placa: a caixa acompanha a forma real (não só o retângulo)
        ui.label(egui::RichText::new("Contorno da placa").strong());
        let pontos = self.molds[mi].comp.outline.len();
        ui.small(if pontos >= 3 {
            format!("{pontos} pontos: a caixa e a tampa acompanham este contorno.")
        } else {
            "Sem contorno: a caixa segue o retângulo do corpo. Desenhe a forma da placa com a polilinha (vista Superior), selecione-a e use o botão abaixo.".to_string()
        });
        let (mut definir, mut tirar) = (false, false);
        ui.horizontal_wrapped(|ui| {
            definir = ui
                .button("Usar a forma selecionada")
                .on_hover_text("Usa o contorno da forma (polilinha, retângulo...) selecionada na vista Superior.")
                .clicked();
            tirar = pontos >= 3 && ui.button("Remover contorno").clicked();
        });
        if definir {
            match self.selected {
                Some((ViewKind::Top, i)) if i < self.sk.view(ViewKind::Top).len() => {
                    let pts = self.sk.view(ViewKind::Top)[i].outline();
                    self.push_undo_named("Contorno da placa");
                    self.molds[mi].set_outline_from_top(&pts);
                    self.dirty = true;
                    self.status = format!(
                        "Contorno da placa definido ({} pontos). Gere a caixa de novo.",
                        pts.len()
                    );
                }
                _ => self.status = "Selecione uma forma na vista Superior primeiro.".into(),
            }
        }
        if tirar {
            self.push_undo_named("Contorno da placa");
            self.molds[mi].comp.outline.clear();
            self.dirty = true;
            self.status = "Contorno removido: a caixa volta a seguir o retângulo.".into();
        }
        ui.separator();
        let mut remove = false;
        let mark_box;
        let mut cut_requests: Vec<(ViewKind, Geometry, (f32, f32))> = vec![];
        {
            let wall = self.cut_depth;
            let m = &mut self.molds[mi];
            ui.text_edit_singleline(&mut m.comp.name);
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::DragValue::new(&mut m.pos.x).speed(0.2).prefix("X "));
                ui.add(egui::DragValue::new(&mut m.pos.y).speed(0.2).prefix("Y "));
                ui.add(egui::DragValue::new(&mut m.pos.z).speed(0.2).prefix("Z "));
            });
            ui.small("Posição = canto mínimo do corpo (Y = altura, Z = profundidade)");
            ui.horizontal_wrapped(|ui| {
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
                ui.horizontal_wrapped(|ui| {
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
                ui.horizontal_wrapped(|ui| {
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
                ui.label("Conectores: criar recorte");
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
                    ui.horizontal_wrapped(|ui| {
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
            if ui
                .button("Salvar na biblioteca de moldes")
                .on_hover_text(crate::caminhos::moldes().to_string_lossy().to_string())
                .clicked()
            {
                let dir = crate::caminhos::moldes();
                let _ = std::fs::create_dir_all(&dir);
                let file = dir
                    .join(format!(
                        "{}.json",
                        m.comp
                            .name
                            .replace(['/', '\\', ' ', '"', ':', '*', '?', '<', '>', '|'], "_")
                    ))
                    .to_string_lossy()
                    .to_string();
                self.status = match serde_json::to_string_pretty(&m.comp)
                    .map_err(|e| e.to_string())
                    .and_then(|s| std::fs::write(&file, s).map_err(|e| e.to_string()))
                {
                    Ok(_) => format!("Salvo em {file} (aparece na biblioteca na próxima abertura)"),
                    Err(e) => format!("Erro: {e}"),
                };
            }
        }
        if let Some(source) = self.molds[mi].comp.source.clone()
            && ui.button("Ver aparência e esquema no Fritzing").clicked()
        {
            if let Some(i) = self.fz.index.parts.iter().position(|p| p.id == source) {
                self.select_fz_part(i);
                self.fz.query = self.fz.index.parts[i].title.clone();
                self.fz.results = self.fz.index.search(&self.fz.query, 80);
                self.tab = Tab::Fritz;
                self.status = format!("Prévia de {}", self.fz.index.parts[i].title);
            } else {
                self.status = "A peça original não está na biblioteca Fritzing indexada.".into();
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

    /// Importa o STL do campo de caminho como molde de referência.
    pub(crate) fn import_stl_mold(&mut self) {
        match mold::load_stl(&self.stl_path) {
            Ok((size, mesh)) => {
                let name = std::path::Path::new(&self.stl_path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or("STL".into());
                let mut c = mold::custom_component(&name, size);
                c.stl_path = Some(self.stl_path.clone());
                c.mesh = Some(std::sync::Arc::new(mesh));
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
}
