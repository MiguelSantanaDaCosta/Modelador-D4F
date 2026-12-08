//! Aba Recursos: acabamentos, texto, ventilação e furos.

use super::*;

impl App {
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
                ui.horizontal_wrapped(|ui| {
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
                ui.horizontal_wrapped(|ui| {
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
                ui.horizontal_wrapped(|ui| {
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
        ui.horizontal_wrapped(|ui| {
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
            self.set_tool(if self.tool == Tool::Finish {
                Tool::Select
            } else {
                Tool::Finish
            });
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
        ui.label(egui::RichText::new("Bordas da caixa").strong());
        ui.small("Estilos prontos (ajustam cantos, arestas e espessuras):");
        ui.horizontal_wrapped(|ui| {
            for (name, corner, edge, thick) in [
                ("Reto", 0.0, 0.0, 2.0),
                ("Suave", 4.0, 2.0, 2.0),
                ("Redondo", 6.0, 3.9, 2.0),
                ("Muito redondo", 10.0, 5.5, 3.0),
            ] {
                if ui.button(name).clicked() {
                    self.enc.corner_r = corner;
                    self.enc.edge_r = edge;
                    self.enc.edge_chamfer = false;
                    self.enc.wall = thick;
                    self.enc.floor = thick;
                    self.enc.lid = thick.max(self.enc.lid);
                }
            }
        });
        ui.add(
            egui::DragValue::new(&mut self.enc.corner_r)
                .speed(0.1)
                .range(0.0..=30.0)
                .prefix("Raio dos cantos (vertical) ")
                .suffix(" mm"),
        );
        ui.add(
            egui::DragValue::new(&mut self.enc.edge_r)
                .speed(0.05)
                .range(0.0..=12.0)
                .prefix("Raio das arestas ")
                .suffix(" mm"),
        );
        ui.checkbox(&mut self.enc.edge_chamfer, "Chanfro em vez de arredondado");
        if let Ok(l) = enclosure::layout(&self.molds, &self.enc) {
            let (rb, rt) = enclosure::edge_radii(&self.enc, &l);
            if self.enc.edge_r >= 0.2 {
                ui.small(format!(
                    "Aplicado: fundo da caixa {rb:.1} mm · topo da tampa {rt:.1} mm"
                ));
                if rb + 0.05 < self.enc.edge_r || rt + 0.05 < self.enc.edge_r {
                    ui.small(
                        "Limitado pela espessura: aumente a parede, o piso ou a tampa para arredondar mais sem afinar o canto.",
                    );
                }
            }
        }
        ui.small("O fundo da caixa e o topo da tampa são arredondados; a emenda entre as duas peças fica reta. A caixa é regerada se a atualização automática estiver ligada.");
        ui.separator();
        ui.label(&self.status);
    }
}
