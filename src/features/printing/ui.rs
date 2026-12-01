use crate::app::App;
use crate::egui;
use crate::profile::{Material, NOZZLES, Printer};
use crate::thickness;
use eframe::egui::Color32;

impl App {
    /// Análise de espessura mínima de parede.
    fn thickness_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Espessura de parede");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.thick_limit)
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
        match &self.thick {
            None => {}
            Some((v, _)) if *v != self.solid_version => {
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
                ui.checkbox(&mut self.show_thin, "Marcar regiões finas no 3D");
            }
        }
    }

    pub(crate) fn run_thickness(&mut self) {
        let Some(s) = &self.solid else {
            self.status = "Sem sólido para analisar: desenhe ou gere a caixa primeiro.".into();
            return;
        };
        let report = thickness::analyze(s, self.thick_limit, 3000);
        self.status = match report.min {
            Some(m) => format!(
                "Espessura mínima {m:.2} mm ({} regiões finas).",
                report.thin.len()
            ),
            None => "Não foi possível medir a espessura.".into(),
        };
        self.thick = Some((self.solid_version, report));
        self.show_thin = true;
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
        ui.separator();
        self.thickness_controls(ui);
        ui.separator();
        ui.label(&self.status);
    }
}
