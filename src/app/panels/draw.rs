//! Aba Esboço e controles do Corte 3D.

use super::*;

impl App {
    pub(crate) fn tab_draw(&mut self, ui: &mut egui::Ui) {
        ui.small("Escolha a ferramenta na barra de comandos (aba Esboço ou Recursos).");
        if self.tool == Tool::Cut3d {
            self.cut3d_controls(ui);
        }
        ui.add_space(4.0);
        self.layers_panel(ui);
        ui.add_space(4.0);
        ui.label("Parâmetros do esboço");
        ui.horizontal(|ui| {
            ui.label("Ranhura");
            ui.add(
                egui::DragValue::new(&mut self.slot_width)
                    .speed(0.1)
                    .range(0.1..=500.0)
                    .suffix(" mm"),
            );
            ui.label("Lados");
            ui.add(egui::DragValue::new(&mut self.poly_sides).range(3..=64));
        });
        ui.horizontal(|ui| {
            ui.label("Parede da polilinha");
            ui.add(
                egui::DragValue::new(&mut self.wall_default)
                    .speed(0.1)
                    .range(0.0..=100.0)
                    .suffix(" mm"),
            )
            .on_hover_text("As polilinhas novas nascem ocas: só a parede, com esta espessura. 0 = sólido. Dá para mudar depois, forma por forma, nas propriedades.");
        });
        ui.small("Base extrudada: volume da peça · Saliência: pino ou reforço · Corte: furo ou recorte (escolha na barra, grupo Extrusão).");
        ui.horizontal(|ui| {
            ui.label("Snap (mm)");
            ui.add(
                egui::DragValue::new(&mut self.snap)
                    .speed(0.1)
                    .range(0.0..=50.0),
            );
            ui.checkbox(&mut self.obj_snap, "Pontos")
                .on_hover_text("Snap de objeto: ponto final, médio, centro, quadrante, interseção e perpendicular. O marcador mostra qual foi capturado.");
        });
        ui.separator();
        ui.small("Retângulo, círculo e slot: dois cliques ou arrastar. Polígono regular: arraste do centro ao vértice. Linha livre: clique nos pontos; duplo clique, Enter ou clicar no 1º ponto fecha; Esc cancela. Linha-guia: arraste; Del apaga.");
        ui.small(
            "2D: scroll = zoom, botão direito/meio = pan. 3D: arrastar = orbitar, Shift = pan.",
        );
        ui.small("Ctrl+Z desfaz, Ctrl+Y refaz, Del exclui, Ctrl+S salva.");
        ui.separator();
        ui.checkbox(&mut self.view3d.wireframe, "Wireframe no 3D");
        ui.checkbox(&mut self.show_projections, "Linhas-guia das outras vistas");
        ui.small("Projeções em linha fina; a selecionada ou sob o mouse fica em negrito. O snap usa as bordas.");
        if ui.button("Centralizar câmera 3D").clicked()
            && let Some(s) = &self.solid
        {
            let (lo, hi) = s.bounds();
            self.view3d.target = (lo + hi) / 2.0;
            self.view3d.dist = ((hi - lo).length() * 2.0).max(30.0);
        }
        ui.separator();
        ui.label(&self.status);
    }

    /// Tipo e medidas do recorte feito clicando numa face no 3D.
    pub(super) fn cut3d_controls(&mut self, ui: &mut egui::Ui) {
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
                ui.add(
                    egui::DragValue::new(&mut self.obj.cut_depth)
                        .speed(0.1)
                        .range(0.0..=5000.0)
                        .prefix("Prof. em objetos ")
                        .suffix(" mm"),
                )
                .on_hover_text("Profundidade do furo quando o alvo é um objeto importado; 0 = passante");
            });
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
}
