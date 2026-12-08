//! Camadas: agrupam formas de qualquer vista. Dá para ocultar (some do desenho
//! e do 3D), travar (aparece, mas não se seleciona nem se move) e escolher a
//! camada que recebe as formas novas.

use super::*;

impl App {
    /// A seleção está numa camada oculta ou travada? Então ela é solta.
    fn limpar_selecao_de_camada(&mut self) {
        if let Some((k, i)) = self.selected
            && self
                .sk
                .view(k)
                .get(i)
                .is_none_or(|s| !self.sk.is_pickable(s))
        {
            self.selected = None;
        }
    }

    pub(crate) fn layers_panel(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(egui::RichText::new("Camadas").strong())
            .id_salt("camadas")
            // aberto quando já há camadas além da Padrão
            .default_open(self.sk.layers.len() > 1)
            .show(ui, |ui| {
                let mut mudou = false;
                let ativa = self.sk.active_layer;
                let mut nova_ativa = ativa;
                let mut apagar = None;
                let mut selecionar = None;
                // só desenha: a lista real não é tocada até o usuário agir
                for l in self.sk.layers_for_display() {
                    let (id, nome, visivel, travada) = (l.id, l.name.clone(), l.visible, l.locked);
                    let formas = self.sk.shapes_in_layer(id);
                    ui.horizontal_wrapped(|ui| {
                        let ver = ui
                            .selectable_label(visivel, "Ver")
                            .on_hover_text("Mostrar ou ocultar. Oculta some do desenho e do 3D.");
                        if ver.clicked() {
                            if let Some(l) = self.sk.layer_mut(id) {
                                l.visible = !visivel;
                            }
                            mudou = true;
                        }
                        let trava = ui
                            .selectable_label(travada, "Trava")
                            .on_hover_text("Travada: aparece, mas não dá para selecionar nem mexer.");
                        if trava.clicked() {
                            if let Some(l) = self.sk.layer_mut(id) {
                                l.locked = !travada;
                            }
                            mudou = true;
                        }
                        let texto = format!("{nome} ({formas})");
                        let rot = if id == ativa {
                            egui::RichText::new(format!("▸ {texto}")).strong().color(ACCENT_LAYER)
                        } else {
                            egui::RichText::new(texto)
                        };
                        if ui
                            .selectable_label(id == ativa, rot)
                            .on_hover_text("Clique para tornar esta a camada das formas novas.")
                            .clicked()
                        {
                            nova_ativa = id;
                        }
                    });
                    if id == ativa
                        && ui
                            .small_button("Selecionar formas da camada")
                            .on_hover_text("Seleciona as formas desta camada nas três vistas.")
                            .clicked()
                    {
                        selecionar = Some(id);
                    }
                    if id != 0 && id == ativa {
                        ui.horizontal(|ui| {
                            let mut nome_edit = nome.clone();
                            if ui
                                .add(egui::TextEdit::singleline(&mut nome_edit).desired_width(120.0))
                                .changed()
                                && let Some(l) = self.sk.layer_mut(id)
                            {
                                l.name = nome_edit;
                            }
                            if ui.small_button("Excluir").on_hover_text("As formas dela voltam para a camada Padrão.").clicked() {
                                apagar = Some(id);
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("+ Nova camada").clicked() {
                        let nome = format!("Camada {}", self.sk.layers_for_display().len());
                        nova_ativa = self.sk.add_layer(nome);
                        mudou = true;
                    }
                    if ui
                        .button("Mostrar todas")
                        .on_hover_text("Liga a visibilidade de todas as camadas.")
                        .clicked()
                        && self.sk.has_hidden()
                    {
                        for l in &mut self.sk.layers {
                            l.visible = true;
                        }
                        mudou = true;
                    }
                });
                if let Some(id) = selecionar {
                    self.selecionar_camada(id);
                }
                if let Some(id) = apagar {
                    self.sk.remove_layer(id);
                    mudou = true;
                }
                if nova_ativa != ativa && self.sk.layer(nova_ativa).is_some() {
                    self.sk.active_layer = nova_ativa;
                }
                if mudou {
                    self.dirty = true;
                    self.limpar_selecao_de_camada();
                }
                ui.small("A camada vale para as três vistas. Travar deixa tudo da camada parado; ocultar tira do 3D.");
            });
    }

    /// Escolha da camada da forma selecionada (nas propriedades).
    pub(crate) fn layer_picker(&mut self, ui: &mut egui::Ui, k: ViewKind, i: usize) {
        if self.sk.layers_for_display().len() < 2 {
            return;
        }
        let Some(atual) = self.sk.view(k).get(i).map(|s| s.layer) else {
            return;
        };
        let nome = |sk: &Sketches, id: u32| {
            sk.layer(id)
                .map_or_else(|| "Padrão".to_string(), |l| l.name.clone())
        };
        let mut escolhida = atual;
        egui::ComboBox::from_label("Camada")
            .selected_text(nome(&self.sk, atual))
            .show_ui(ui, |ui| {
                for l in self.sk.layers_for_display() {
                    ui.selectable_value(&mut escolhida, l.id, l.name);
                }
            });
        if escolhida != atual {
            let alvos = if self.todas_selecionadas().len() > 1 {
                self.itens_da_selecao()
            } else {
                self.group_shapes(k, i)
            };
            for (view, idx, _) in alvos {
                self.sk.view_mut(view)[idx].layer = escolhida;
            }
            self.dirty = true;
            self.limpar_selecao_de_camada();
        }
    }
}

const ACCENT_LAYER: egui::Color32 = egui::Color32::from_rgb(120, 190, 255);
