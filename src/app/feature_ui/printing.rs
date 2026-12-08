use crate::app::{App, DialogTarget};
use crate::check::{self, PrintReport};
use crate::egui;
use crate::export::{self, ExportScope};
use crate::printcheck::PrintFace;
use crate::profile::{Material, NOZZLES, Printer};
use crate::solid::{self, BuildOpts};
use crate::thickness;
use eframe::egui::Color32;

impl App {
    /// Roda todas as verificações de impressão no sólido atual: balanços na
    /// orientação escolhida, detalhes pequenos, folgas, interferência entre
    /// caixa e tampa, orientação sugerida e espessura de parede.
    pub(crate) fn run_print_check(&mut self) {
        if self.solid.is_none() {
            self.status = "Sem sólido para verificar: desenhe ou gere a caixa primeiro.".into();
            return;
        }
        // a análise roda numa cópia de trabalho, fora da thread da interface
        let stamp = self.check_stamp();
        let versao = self.solid_version;
        let limite = self.print.thick_limit;
        self.executar_em_copia(
            "Verificando impressão",
            move |w| w.calcular_verificacao(stamp, limite),
            move |app, r| app.concluir_verificacao(versao, r),
        );
    }

    /// Calcula o relatório de impressão e a espessura sobre o estado deste `App`.
    /// Não altera nada: devolve os resultados para quem chamou aplicar.
    pub(crate) fn calcular_verificacao(
        &self,
        stamp: u64,
        limite_espessura: f32,
    ) -> Result<(PrintReport, thickness::Report), String> {
        // fora do escopo "só a caixa", analisa o conjunto como será exportado
        let merged = if self.print.scope == ExportScope::Box {
            None
        } else {
            let p = self.export_pieces(BuildOpts::default(), false)?;
            let refs: Vec<&solid::Solid> = p.iter().map(|x| &x.solid).collect();
            Some(export::merge(&refs))
        };
        let solid = merged
            .as_ref()
            .or(self.solid.as_ref())
            .ok_or("Sem sólido para verificar: desenhe ou gere a caixa primeiro.")?;
        // a outra peça serve para medir a interferência da montagem
        let other = if self.other_sk.views.iter().flatten().next().is_some() {
            solid::build_defined(&self.other_sk, BuildOpts::default())
        } else {
            None
        };
        let own = self.solid.as_ref();
        let (base, lid) = match self.enc_part {
            crate::enclosure::Part::Base => (own, other.as_ref()),
            crate::enclosure::Part::Lid => (other.as_ref(), own),
        };
        let mut report = check::run(
            stamp,
            solid,
            self.print.face,
            self.print.flip,
            base,
            lid,
            [&self.sk, &self.other_sk],
            &self.enc,
            &self.profile,
        );
        report.world = merged.is_some();
        let espessura = thickness::analyze(
            self.solid.as_ref().ok_or("Sem sólido para analisar.")?,
            limite_espessura,
            3000,
        );
        Ok((report, espessura))
    }

    /// Guarda o resultado da verificação (roda na interface).
    fn concluir_verificacao(
        &mut self,
        versao: u64,
        r: Result<(PrintReport, thickness::Report), String>,
    ) {
        let (mut report, espessura) = match r {
            Ok(x) => x,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        if self.print.scope == ExportScope::Combination {
            report.notes = self
                .keep_overlaps()
                .into_iter()
                .map(|o| format!("{o} invade a caixa em modo Manter: as peças se interpenetram."))
                .collect();
        }
        let n = report.warnings();
        self.print.report = Some(report);
        self.print.show_overhangs = true;
        self.status = match espessura.min {
            Some(m) => format!(
                "Espessura mínima {m:.2} mm ({} regiões finas).",
                espessura.thin.len()
            ),
            None if n == 0 => "Verificação de impressão: nada a corrigir.".into(),
            None => {
                format!("Verificação de impressão: {n} ponto(s) de atenção (veja a aba Imprimir).")
            }
        };
        self.print.thick = Some((versao, espessura));
        self.print.show_thin = true;
    }

    /// Mostra o resultado da verificação com os avisos e a orientação.
    fn print_check_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Verificação de impressão").strong());
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Verificar tudo")
                .on_hover_text("Balanços, detalhes pequenos, folgas, interferência e espessura")
                .clicked()
            {
                self.run_print_check();
            }
            ui.checkbox(&mut self.print.show_overhangs, "Marcar balanços no 3D");
        });
        ui.label("O que exportar e verificar");
        egui::ComboBox::from_id_salt("export_scope")
            .width(260.0)
            .selected_text(self.print.scope.label())
            .show_ui(ui, |ui| {
                for sc in ExportScope::ALL {
                    ui.selectable_value(&mut self.print.scope, sc, sc.label());
                }
            });
        if self.print.scope != ExportScope::Box && self.obj.list.is_empty() {
            ui.weak("Importe objetos na aba Objetos 3D para usar este modo.");
        }
        ui.label("Face na mesa");
        egui::ComboBox::from_id_salt("print_face")
            .width(260.0)
            .selected_text(self.print.face.label())
            .show_ui(ui, |ui| {
                for f in PrintFace::ALL {
                    ui.selectable_value(&mut self.print.face, f, f.label());
                }
            });
        ui.checkbox(
            &mut self.print.color,
            "Incluir a cor da aparência no 3MF",
        )
        .on_hover_text("Visualizadores padrão mostram a cor; o Bambu Studio pode usar o filamento escolhido nele");
        let ok = Color32::from_rgb(110, 200, 130);
        let warn = Color32::from_rgb(235, 170, 70);
        match &self.print.report {
            None => {
                ui.weak("Clique em Verificar tudo para analisar o sólido atual.");
            }
            Some(_) if !self.print.report_is_current(self.check_stamp()) => {
                ui.colored_label(
                    warn,
                    "O sólido mudou desde a última verificação. Verifique de novo.",
                );
            }
            Some(r) => {
                let r: PrintReport = r.clone();
                self.print_report_lines(ui, &r, ok, warn);
            }
        }
    }

    fn print_report_lines(
        &mut self,
        ui: &mut egui::Ui,
        r: &PrintReport,
        ok: Color32,
        warn: Color32,
    ) {
        for n in &r.notes {
            ui.colored_label(warn, n);
        }
        let o = &r.overhang;
        let need: Vec<_> = o.regions.iter().filter(|x| x.needs_support).collect();
        if need.is_empty() {
            ui.colored_label(
                ok,
                format!(
                    "Balanços: nenhum precisa de apoio ({:.0} mm² de pontes curtas)",
                    o.bridge_area
                ),
            );
        } else {
            let worst = need.iter().map(|x| x.worst_angle).fold(0.0, f32::max);
            ui.colored_label(
                warn,
                format!(
                    "Balanços: {} região(ões) precisam de apoio ({:.0} mm², ângulo até {:.0}°)",
                    need.len(),
                    o.support_area,
                    worst
                ),
            );
            for x in need.iter().take(3) {
                ui.weak(format!(
                    "{} de {:.0} mm² (vão {:.0} mm, ângulo {:.0}°)",
                    match x.kind {
                        crate::printcheck::OverhangKind::Bridge => "Ponte longa",
                        crate::printcheck::OverhangKind::Slope => "Parte inclinada",
                    },
                    x.area,
                    x.extent,
                    x.worst_angle
                ));
            }
            ui.weak(format!(
                "Limite sem apoio: {:.0}° da vertical; pontes de até {:.0} mm de vão.",
                check::MAX_ANGLE,
                check::BRIDGE_LIMIT
            ));
        }
        if r.small.is_empty() {
            ui.colored_label(
                ok,
                format!(
                    "Detalhes: nenhum furo ou pino abaixo de {:.1} mm",
                    r.min_feature
                ),
            );
        } else {
            ui.colored_label(
                warn,
                format!(
                    "Detalhes pequenos demais para o bico (mínimo {:.1} mm): {}",
                    r.min_feature,
                    r.small.len()
                ),
            );
            // recursos com nome (texto, ventilação...) viram uma linha só
            let mut grupos: Vec<(String, usize, f32)> = vec![];
            let mut soltos = 0;
            for f in &r.small {
                if f.name.is_empty() {
                    if soltos < 3 {
                        ui.weak(format!(
                            "{} de {:.2} mm na vista {} em ({:.1}, {:.1})",
                            match f.kind {
                                crate::printcheck::FeatureKind::Hole => "Furo/fenda",
                                crate::printcheck::FeatureKind::Pin => "Pino",
                            },
                            f.size,
                            f.view.name(),
                            f.center.x,
                            f.center.y
                        ));
                    }
                    soltos += 1;
                } else if let Some(g) = grupos.iter_mut().find(|g| g.0 == f.name) {
                    g.1 += 1;
                    g.2 = g.2.min(f.size);
                } else {
                    grupos.push((f.name.clone(), 1, f.size));
                }
            }
            if soltos > 3 {
                ui.weak(format!("... e mais {} detalhe(s) soltos", soltos - 3));
            }
            for (nome, n, menor) in grupos {
                ui.weak(format!(
                    "{nome}: {n} traço(s) de até {menor:.2} mm. Aumente o tamanho do recurso."
                ));
            }
        }
        for g in &r.gaps {
            ui.colored_label(
                if g.ok() { ok } else { warn },
                format!(
                    "{}: {:.2} mm (recomendado {:.2}–{:.2})",
                    g.name, g.value, g.min, g.max
                ),
            );
        }
        match r.interference {
            Some(v) if v > 0.01 => {
                ui.colored_label(
                    warn,
                    format!("Caixa e tampa montadas se sobrepõem em {v:.1} mm³"),
                );
            }
            Some(_) => {
                ui.colored_label(ok, "Caixa e tampa montadas não se sobrepõem");
            }
            None => {
                ui.weak("Interferência: gere a caixa e a tampa para verificar a montagem.");
            }
        }
        ui.label(egui::RichText::new("Orientação (menos apoio primeiro)").strong());
        for (i, f) in r.ranking.iter().take(3).enumerate() {
            ui.weak(format!(
                "{}. {}: apoio {:.0} mm², contato {:.0} mm², altura {:.0} mm",
                i + 1,
                f.face.label(),
                f.support_area,
                f.bed_contact,
                f.height
            ));
        }
        match r.suggestion() {
            Some(best) => {
                if ui
                    .button(format!("Aplicar: {}", best.face.label()))
                    .on_hover_text("Define a face na mesa; o STL/3MF exportado já sai girado")
                    .clicked()
                {
                    self.print.face = best.face;
                    self.status = format!("Orientação de impressão: {}.", best.face.label());
                    self.run_print_check();
                }
            }
            None => {
                ui.colored_label(ok, "A orientação atual já é a melhor entre as seis faces.");
            }
        }
    }

    /// Análise de espessura mínima de parede.
    fn thickness_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Espessura de parede");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.print.thick_limit)
                    .speed(0.05)
                    .range(0.2..=10.0)
                    .prefix("Mínimo ")
                    .suffix(" mm"),
            );
            if ui
                .button("Analisar")
                .on_hover_text("Mede a parede em pontos da superfície do sólido atual")
                .clicked()
            {
                self.run_thickness();
            }
        });
        ui.small("Use pelo menos 2 bicos de largura de linha (cerca de 0,8–1,2 mm) para paredes que precisam de resistência.");
        match &self.print.thick {
            None => {}
            Some(_) if !self.print.thick_is_current(self.solid_version) => {
                ui.colored_label(
                    Color32::from_rgb(230, 190, 80),
                    "O sólido mudou desde a última análise. Analise de novo.",
                );
            }
            Some((_, r)) => {
                match r.min {
                    None => {
                        ui.label("Não foi possível medir (sólido vazio).");
                    }
                    Some(m) => {
                        let ok = r.thin.is_empty();
                        let text = format!(
                            "Menor espessura: {m:.2} mm em {} pontos medidos. {}",
                            r.samples,
                            if ok {
                                "Nenhum ponto abaixo do mínimo.".to_string()
                            } else {
                                format!("{} região(ões) abaixo de {:.1} mm.", r.thin.len(), r.limit)
                            }
                        );
                        ui.colored_label(
                            if ok {
                                Color32::from_rgb(110, 200, 130)
                            } else {
                                Color32::from_rgb(235, 110, 90)
                            },
                            text,
                        );
                    }
                }
                ui.checkbox(&mut self.print.show_thin, "Marcar regiões finas no 3D");
            }
        }
    }

    pub(crate) fn run_thickness(&mut self) {
        let Some(s) = &self.solid else {
            self.status = "Sem sólido para analisar: desenhe ou gere a caixa primeiro.".into();
            return;
        };
        let report = thickness::analyze(s, self.print.thick_limit, 3000);
        self.status = match report.min {
            Some(m) => format!(
                "Espessura mínima {m:.2} mm ({} regiões finas).",
                report.thin.len()
            ),
            None => "Não foi possível medir a espessura.".into(),
        };
        self.print.thick = Some((self.solid_version, report));
        self.print.show_thin = true;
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
            ui.horizontal_wrapped(|ui| {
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
            &mut self.print.flip,
            "Virar 180° ao exportar (tampa: lado plano na mesa)",
        );
        ui.small(
            "A folga aumenta só as formas 'Corta' (furos e recortes). O desenho nominal não muda.",
        );
        ui.small(format!(
            "Recomendado: paredes de no mínimo {:.2} mm para {}",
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
        ui.horizontal_wrapped(|ui| {
            ui.label("Nome:");
            ui.text_edit_singleline(&mut self.file);
        });
        ui.horizontal_wrapped(|ui| {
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
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Salvar")
                .on_hover_text("Salvar no caminho acima")
                .clicked()
            {
                self.save_project();
            }
            let livre = self.dialog.is_none();
            if ui
                .add_enabled(livre, egui::Button::new("Salvar como…"))
                .on_hover_text("Escolher onde salvar no gerenciador de arquivos")
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.browse(&ctx, DialogTarget::ProjectSave);
            }
            if ui
                .add_enabled(livre, egui::Button::new("Abrir…"))
                .on_hover_text("Escolher o projeto no gerenciador de arquivos")
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.browse(&ctx, DialogTarget::ProjectOpen);
            }
        });
        ui.separator();
        self.print_check_controls(ui);
        ui.separator();
        self.thickness_controls(ui);
        ui.separator();
        ui.label(&self.status);
    }
}
