use crate::app::*;
use crate::egui;
use crate::enclosure;
use crate::fritzing;
use crate::mold::PlacedMold;
use eframe::egui::{Align2, Color32, FontId, Sense};
use glam::Vec3;
use std::sync::mpsc;

/// As prévias são rasterizadas uma única vez por peça/tipo e escaladas na tela.
/// Um tamanho fixo evita re-renderizar ao redimensionar o painel ou a janela.
const FZ_PREVIEW_W: u32 = 1024;
const FZ_PREVIEW_H: u32 = 640;
const FZ_PREVIEW_ASPECT: f32 = FZ_PREVIEW_W as f32 / FZ_PREVIEW_H as f32;

impl App {
    pub(crate) fn poll_index(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.fz.rx else { return };
        match rx.try_recv() {
            Ok(idx) => {
                if self.status == "Indexando a biblioteca Fritzing…"
                    || self.status == "A indexação da biblioteca já está em andamento."
                {
                    self.status = format!("Biblioteca Fritzing pronta: {} peças", idx.parts.len());
                }
                self.fz.index = idx;
                self.fz.preview_cache.clear();
                self.fz.preview_large = None;
                self.fz.results = self.fz.index.search(&self.fz.query, 80);
                self.fz.sel = None;
                self.fz.rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(150))
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.fz.rx = None;
                self.fz.preview_large = None;
                self.status = "Falha ao indexar a biblioteca Fritzing.".into();
            }
        }
    }

    pub(crate) fn start_index(&mut self) {
        if self.fz.rx.is_some() {
            self.status = "A indexação da biblioteca já está em andamento.".into();
            return;
        }
        let d = expand_path(&self.fz.dir);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fritzing::scan(&d));
        });
        self.fz.rx = Some(rx);
        // A lista antiga não pode continuar aceitando drops enquanto o índice
        // é substituído; o usuário escolheu limpar tudo ao reindexar.
        self.fz.index = fritzing::Index::default();
        self.fz.results.clear();
        self.fz.sel = None;
        self.fz.preview_large = None;
        self.fz.preview_cache.clear();
        self.status = "Indexando a biblioteca Fritzing…".into();
    }

    /// Adiciona uma peça do Fritzing ao projeto.
    ///
    /// `at` é a posição do canto mínimo do molde no espaço do modelo. Quando
    /// vem de um drop numa vista, a posição já chega centralizada no cursor;
    /// sem posição, a peça entra ao lado do conteúdo existente.
    pub(crate) fn add_fz_part(
        &mut self,
        i: usize,
        height: Option<f32>,
        at: Option<Vec3>,
    ) -> Option<usize> {
        let Some(part) = self.fz.index.parts.get(i) else {
            self.status = "Peça Fritzing não encontrada na biblioteca.".into();
            return None;
        };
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
        // Registra o undo somente depois de validar a peça. O chamador não
        // precisa mais fazer isso, evitando entradas vazias em caso de falha.
        self.push_undo_named("Adicionar peça Fritzing");
        self.status = format!(
            "Adicionado: {} ({:.1} × {:.1} × {:.1} mm)",
            m.comp.name, m.comp.size.x, m.comp.size.z, m.comp.size.y
        );
        self.molds.push(m);
        self.tool = Tool::Select;
        self.sel_mold = Some(self.molds.len() - 1);
        self.sel_guide = None;
        if at.is_none() {
            self.focus_content();
        }
        Some(self.molds.len() - 1)
    }

    /// Importa um `.fzpz` avulso para a biblioteca, mantendo o pacote para a
    /// próxima abertura. Usado pelo botão e pelo drop externo de arquivos.
    pub(crate) fn import_fz_part_file(&mut self) {
        match fritzing::load_fzpz(&expand_path(&self.fz.path)) {
            Ok(parts) => {
                if parts.is_empty() {
                    self.status = "Nenhuma peça encontrada no .fzpz".into();
                    return;
                }
                let n = parts.len();
                let first = parts[0].title.clone();
                for p in parts {
                    self.fz.index.add(p);
                }
                self.fz.preview_cache.clear();
                self.fz.query = first;
                self.fz.results = self.fz.index.search(&self.fz.query, 80);
                self.fz.sel = None;
                self.status = format!("{n} peça(s) importada(s) do .fzpz");
                if let Err(e) =
                    fritzing::keep_package(&expand_path(&self.fz.path), &expand_path(&self.fz.dir))
                {
                    self.status += &format!("; não foi possível guardar o pacote: {e}");
                }
            }
            Err(e) => self.status = format!("Erro: {e}"),
        }
    }

    pub(crate) fn content_box_molds(&self) -> Option<(Vec3, Vec3)> {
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

    pub(crate) fn select_fz_part(&mut self, i: usize) {
        if let Some(p) = self.fz.index.parts.get(i) {
            self.fz.sel = Some(i);
            self.fz.height = fritzing::guess_height(&p.title, &p.family, &p.package);
        }
    }

    pub(crate) fn preview_texture(
        &mut self,
        ctx: &egui::Context,
        part: usize,
        kind: fritzing::PreviewKind,
    ) -> Option<egui::TextureHandle> {
        let (key, svg) = {
            let p = self.fz.index.parts.get(part)?;
            ((p.id.clone(), kind), p.preview_svg(kind))
        };
        if let Some(texture) = self.fz.preview_cache.get(&key) {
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
        self.fz.preview_cache.insert(key, texture.clone());
        Some(texture)
    }

    pub(crate) fn fz_preview(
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
                        self.fz.preview_large = Some((part, kind));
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

    pub(crate) fn preview_window(&mut self, ctx: &egui::Context) {
        let Some((part, mut kind)) = self.fz.preview_large else {
            return;
        };
        let (title, available) = {
            let Some(p) = self.fz.index.parts.get(part) else {
                self.fz.preview_large = None;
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
                            self.fz.preview_large = Some((part, kind));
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
            self.fz.preview_large = None;
        }
    }

    pub(crate) fn import_fz_project(&mut self) {
        match fritzing::import_fzz(&expand_path(&self.fz.proj), &self.fz.index) {
            Ok(imp) => self.aplicar_importacao(imp, ""),
            Err(e) => self.status = format!("Erro ao importar: {e}"),
        }
    }

    /// Projeto KiCad (`.kicad_pcb`): placa com contorno real, furos e componentes.
    pub(crate) fn import_kicad_project(&mut self, path: &str) {
        match fritzing::kicad::import_kicad_pcb(&expand_path(path)) {
            Ok(imp) => self.aplicar_importacao(imp, " (KiCad)"),
            Err(e) => self.status = format!("Erro ao importar o KiCad: {e}"),
        }
    }

    /// Coloca no projeto o que veio de um importador de ECAD (Fritzing, KiCad).
    fn aplicar_importacao(&mut self, mut imp: fritzing::Imported, origem: &str) {
        self.push_undo_named("Importar projeto Fritzing");
        if self.fz.replace {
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
        let prefix = format!("{}:", self.history.epoch);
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
        self.sel_guide = None;
        let mut msg = format!("Projeto importado{origem}: {n} componentes");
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
        self.fz.import_report = msg.clone();
        self.status = msg;
        self.focus_content();
        if self.fz.make_box {
            self.generate_enclosure(enclosure::Part::Base, false);
            self.focus_content();
        }
    }

    pub(crate) fn tab_fritzing(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Componentes");
            if self.fz.rx.is_some() {
                ui.spinner();
            }
        });
        ui.small(
            "Busque, confira a aparência e o esquema elétrico, depois arraste para uma vista.",
        );
        ui.add_space(4.0);

        egui::CollapsingHeader::new("Abrir projeto Fritzing (.fzz)")
            .default_open(self.molds.is_empty() && self.fz.proj.is_empty())
            .show(ui, |ui| {
                ui.small("Traz a placa, as peças e as conexões elétricas de um projeto Fritzing.");
                if ui
                    .add_enabled(
                        self.dialog.is_none() && self.fz.rx.is_none(),
                        egui::Button::new("Escolher projeto…"),
                    )
                    .on_hover_text("Abre o gerenciador de arquivos e já importa o projeto")
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx, DialogTarget::FzProject);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.fz.proj)
                        .hint_text("ou cole o caminho do projeto .fzz")
                        .desired_width(f32::INFINITY),
                );
                ui.checkbox(&mut self.fz.replace, "Substituir os moldes atuais");
                ui.checkbox(
                    &mut self.fz.make_box,
                    "Gerar a caixa ao redor automaticamente",
                );
                if ui
                    .add_enabled(
                        self.fz.rx.is_none(),
                        egui::Button::new("Importar projeto e montar"),
                    )
                    .clicked()
                {
                    self.import_fz_project();
                }
                ui.small("Exemplos em ~/.local/share/modelador3d/exemplos/sketches/core/");
                ui.separator();
                ui.small("Ou use uma placa do KiCad: traz o contorno real, os furos de fixação e os componentes.");
                if ui
                    .add_enabled(
                        self.dialog.is_none(),
                        egui::Button::new("Abrir placa do KiCad (.kicad_pcb)…"),
                    )
                    .on_hover_text("Também dá para arrastar o arquivo para a janela")
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx, DialogTarget::KicadPcb);
                }
            });

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Buscar peça").strong());
            if self.fz.rx.is_some() {
                ui.small("indexando a biblioteca…");
            } else {
                ui.small(format!("{} peças disponíveis", self.fz.index.parts.len()));
            }
        });
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - 62.0).max(120.0);
            let edit = ui.add_sized(
                [width, 24.0],
                egui::TextEdit::singleline(&mut self.fz.query).hint_text("ESP32, sensor, display…"),
            );
            if edit.changed() {
                self.fz.results = self.fz.index.search(&self.fz.query, 80);
            }
            if ui.button("Limpar").clicked() {
                self.fz.query.clear();
                self.fz.results = self.fz.index.search("", 80);
                self.fz.sel = None;
            }
        });
        if self.fz.query.is_empty() && self.fz.results.is_empty() && !self.fz.index.parts.is_empty()
        {
            self.fz.results = self.fz.index.search("", 80);
        }
        if self.fz.sel.is_none()
            && let Some(&i) = self.fz.results.first()
        {
            self.select_fz_part(i);
        }
        ui.small(format!(
            "{} resultado(s). Clique para ver a prévia; arraste a peça para uma vista.",
            self.fz.results.len()
        ));
        let rows: Vec<(usize, String, String)> = self
            .fz
            .results
            .iter()
            .map(|&i| {
                let p = &self.fz.index.parts[i];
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
                            ui.horizontal_wrapped(|ui| {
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
                                    .selected(self.fz.sel == Some(*i))
                                    .sense(Sense::click_and_drag()),
                                );
                                response.dnd_set_drag_payload(DragPayload::Fritzing(*i));
                                if response.clicked() {
                                    if self.fz.sel == Some(*i) {
                                        self.fz.sel = None;
                                    } else {
                                        new_sel = Some(*i);
                                    }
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

        if let Some(i) = self.fz.sel.filter(|&i| i < self.fz.index.parts.len()) {
            let p = self.fz.index.parts[i].clone();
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
                    ui.horizontal_wrapped(|ui| {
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
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Altura:");
                        ui.add(
                            egui::DragValue::new(&mut self.fz.height)
                                .speed(0.1)
                                .range(0.1..=500.0)
                                .suffix(" mm"),
                        );
                        if (self.fz.height - guess).abs() < 0.05 {
                            ui.small("(estimada — confira no físico)");
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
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
                let h = self.fz.height;
                self.add_fz_part(i, Some(h), None);
            }
        } else if !self.fz.results.is_empty() {
            ui.small("Selecione uma peça na lista para ver a prévia.");
        }

        if !self.fz.import_report.is_empty() {
            ui.separator();
            ui.small("Última importação:");
            ui.label(&self.fz.import_report);
        }

        ui.separator();
        egui::CollapsingHeader::new("Importar peça (.fzpz)").show(ui, |ui| {
            ui.small("Adiciona uma peça avulsa à biblioteca e a mantém para a próxima abertura.");
            if ui
                .add_enabled(self.dialog.is_none(), egui::Button::new("Escolher peça…"))
                .on_hover_text("Abre o gerenciador de arquivos e já importa a peça")
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.browse(&ctx, DialogTarget::FzPart);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.fz.path)
                    .hint_text("ou cole o caminho do arquivo .fzpz")
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Importar peça").clicked() {
                self.import_fz_part_file();
            }
        });

        egui::CollapsingHeader::new("Biblioteca e conexões").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Pasta:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fz.dir)
                        .desired_width(f32::INFINITY),
                );
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.dialog.is_none(), egui::Button::new("Escolher pasta…"))
                    .on_hover_text("Abre o gerenciador de arquivos e indexa a pasta escolhida")
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx, DialogTarget::FzLibraryDir);
                }
                if ui.button("Reindexar pasta").clicked() {
                    self.start_index();
                }
            });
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
}
