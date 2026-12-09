//! Barra de comandos em abas (estilo SolidWorks) e barra de status.

use super::icons::{ACCENT, Acao, Icon, command_button, icon_button};
use super::*;
use crate::finish::FinishKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum RibbonTab {
    Sketch,
    Features,
    Enclosure,
    Components,
    Evaluate,
    Print,
}

impl RibbonTab {
    /// Na ordem do fluxo: Componentes → Caixa → Detalhes (Esboço, Recursos) → Avaliar → Imprimir.
    pub(crate) const ALL: [RibbonTab; 6] = [
        RibbonTab::Components,
        RibbonTab::Enclosure,
        RibbonTab::Sketch,
        RibbonTab::Features,
        RibbonTab::Evaluate,
        RibbonTab::Print,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            RibbonTab::Sketch => "Esboço",
            RibbonTab::Features => "Recursos",
            RibbonTab::Enclosure => "Caixa",
            RibbonTab::Components => "Componentes",
            RibbonTab::Evaluate => "Avaliar",
            RibbonTab::Print => "Imprimir",
        }
    }

    /// Aba do painel lateral que acompanha esta aba da barra.
    pub(crate) fn side_tab(self) -> Tab {
        match self {
            RibbonTab::Sketch => Tab::Draw,
            RibbonTab::Features => Tab::Finish,
            RibbonTab::Enclosure => Tab::Enc,
            RibbonTab::Components => Tab::Fritz,
            RibbonTab::Evaluate | RibbonTab::Print => Tab::Print,
        }
    }
}

/// Nome da ferramenta ativa para a barra de status.
pub(crate) fn tool_name(t: Tool) -> &'static str {
    match t {
        Tool::Select => "Selecionar",
        Tool::Rect => "Retângulo",
        Tool::Circle => "Círculo",
        Tool::Slot => "Ranhura",
        Tool::Polygon => "Polígono regular",
        Tool::Poly => "Linha / polígono livre",
        Tool::Guide => "Linha de construção",
        Tool::Feature => "Fixação (poste/furo)",
        Tool::Cut3d => "Furo / corte na face",
        Tool::Finish => "Acabamento",
        Tool::Place => "Colocar forma",
        Tool::LidScrew => "Parafuso livre da tampa",
    }
}

fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let fonte = egui::FontId::proportional(super::tema::TEXTO_MIN_PX);
    let largura_titulo = ui
        .painter()
        .layout_no_wrap(
            title.to_string(),
            fonte.clone(),
            ui.visuals().weak_text_color(),
        )
        .size()
        .x;
    ui.vertical(|ui| {
        // o grupo nunca fica mais estreito que o próprio título
        ui.set_min_width(largura_titulo + 8.0);
        let row = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add(ui);
            })
            .response
            .rect;
        // título centralizado sob os botões, sem alargar o grupo
        let largura = row.width().max(largura_titulo + 8.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(largura, 15.0), egui::Sense::hover());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            title,
            fonte,
            ui.visuals().weak_text_color(),
        );
    });
    ui.separator();
}

type Ui = egui::Ui;

impl App {
    fn tool_button(&mut self, ui: &mut Ui, icon: Icon, label: &str, tool: Tool, hint: &str) {
        if command_button(ui, icon, label, self.tool == tool, true)
            .on_hover_text(hint)
            .clicked()
        {
            // clicar de novo na ferramenta ativa a desliga (volta a Selecionar)
            self.set_tool(if self.tool == tool {
                Tool::Select
            } else {
                tool
            });
        }
    }

    /// Estado ao abrir o programa: no primeiro passo do fluxo (Componentes),
    /// com a barra de comandos aberta (quem começa vê as ferramentas).
    pub(crate) fn aba_inicial(&mut self) {
        self.select_ribbon_tab(RibbonTab::Components);
        self.chrome.ribbon_open = true;
    }

    /// Clicar numa aba: abre a barra nela; clicar de novo na ativa recolhe a barra.
    pub(crate) fn toggle_ribbon_tab(&mut self, t: RibbonTab) {
        if self.ribbon == t && self.chrome.ribbon_open {
            self.chrome.ribbon_open = false;
        } else {
            self.select_ribbon_tab(t);
            self.chrome.ribbon_open = true;
        }
    }

    /// Botão de aba lateral na barra: clicar no que já está ativo recolhe a barra.
    fn side_tab_button(&mut self, tab: Tab) {
        if self.tab == tab && self.chrome.ribbon_open {
            self.chrome.ribbon_open = false;
        } else {
            self.tab = tab;
        }
    }

    pub(crate) fn select_ribbon_tab(&mut self, t: RibbonTab) {
        self.ribbon = t;
        self.tab = t.side_tab();
    }

    /// Barra superior: abas, acesso rápido e comandos da aba ativa.
    pub(crate) fn ribbon_bar(&mut self, ui: &mut Ui) {
        let mut open = self.chrome.ribbon_open;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .add(
                    egui::Button::new(if open { "▾" } else { "▸" })
                        .min_size(egui::vec2(24.0, 24.0)),
                )
                .on_hover_text(if open {
                    "Recolher a barra de comandos (mais espaço para a malha)"
                } else {
                    "Mostrar a barra de comandos"
                })
                .clicked()
            {
                open = !open;
            }
            for t in RibbonTab::ALL {
                let on = self.ribbon == t;
                let text = egui::RichText::new(t.label()).strong().size(13.0);
                let r = ui.add(
                    egui::Button::new(text)
                        .selected(on)
                        .min_size(egui::vec2(84.0, 24.0)),
                );
                if r.clicked() {
                    self.chrome.ribbon_open = open;
                    self.toggle_ribbon_tab(t);
                    open = self.chrome.ribbon_open;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                if ui
                    .add(egui::Button::new("? Ajuda").selected(self.chrome.show_help))
                    .on_hover_text("Atalhos e roteiro de uso (F1)")
                    .clicked()
                {
                    self.chrome.show_help = !self.chrome.show_help;
                }
                if ui
                    .add(egui::Button::new("Formas").selected(self.chrome.show_shapes))
                    .on_hover_text("Mostrar ou ocultar o painel de formas")
                    .clicked()
                {
                    self.chrome.show_shapes = !self.chrome.show_shapes;
                }
                if icon_button(ui, Acao::Salvar.icone(), "Salvar projeto (Ctrl+S)", true).clicked()
                {
                    self.save_project();
                }
                // Abrir fica sempre à vista, em qualquer aba: um clique abre o seletor
                if icon_button(
                    ui,
                    Acao::Abrir.icone(),
                    "Abrir projeto: escolhe o arquivo na janela do sistema",
                    self.dialog.is_none(),
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx, super::dialogs::DialogTarget::ProjectOpen);
                }
                if icon_button(
                    ui,
                    Acao::Refazer.icone(),
                    &self.dica_refazer(),
                    !self.history.redo.is_empty(),
                )
                .clicked()
                {
                    self.do_redo();
                }
                if icon_button(
                    ui,
                    Acao::Desfazer.icone(),
                    &self.dica_desfazer(),
                    !self.history.undo.is_empty(),
                )
                .clicked()
                {
                    self.do_undo();
                }
            });
        });
        self.chrome.ribbon_open = open;
        if !open {
            return;
        }
        ui.separator();
        // Em janelas estreitas a faixa de comandos rola em vez de cortar.
        egui::ScrollArea::horizontal()
            .id_salt("ribbon_scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    match self.ribbon {
                        RibbonTab::Sketch => self.ribbon_sketch(ui),
                        RibbonTab::Features => self.ribbon_features(ui),
                        RibbonTab::Enclosure => self.ribbon_enclosure(ui),
                        RibbonTab::Components => self.ribbon_components(ui),
                        RibbonTab::Evaluate => self.ribbon_evaluate(ui),
                        RibbonTab::Print => self.ribbon_print(ui),
                    }
                });
            });
    }

    /// Mantém a aba da barra coerente quando o painel lateral muda de aba.
    pub(crate) fn sync_ribbon(&mut self) {
        if self.ribbon.side_tab() == self.tab {
            return;
        }
        self.ribbon = match self.tab {
            Tab::Draw => RibbonTab::Sketch,
            Tab::Finish => RibbonTab::Features,
            Tab::Enc => RibbonTab::Enclosure,
            Tab::Fritz | Tab::Molds | Tab::Objects => RibbonTab::Components,
            Tab::Print => RibbonTab::Print,
        };
    }

    fn ribbon_sketch(&mut self, ui: &mut Ui) {
        group(ui, "Esboço", |ui| {
            self.tool_button(
                ui,
                Acao::Selecionar.icone(),
                "Selecionar",
                Tool::Select,
                "Selecionar e mover formas e componentes",
            );
            self.tool_button(
                ui,
                Acao::Retangulo.icone(),
                "Retângulo",
                Tool::Rect,
                "Clique 2 cantos (ou arraste) para desenhar um retângulo",
            );
            self.tool_button(
                ui,
                Acao::Circulo.icone(),
                "Círculo",
                Tool::Circle,
                "Clique no centro e na borda (ou arraste)",
            );
            self.tool_button(
                ui,
                Acao::Ranhura.icone(),
                "Ranhura",
                Tool::Slot,
                "Ranhura (slot): arraste entre os centros das pontas; a largura fica no painel",
            );
            self.tool_button(
                ui,
                Acao::Poligono.icone(),
                "Polígono",
                Tool::Polygon,
                "Arraste do centro até um vértice; os lados ficam no painel",
            );
            self.tool_button(
                ui,
                Acao::Polilinha.icone(),
                "Polilinha",
                Tool::Poly,
                "Clique nos pontos; Enter ou clicar no primeiro ponto fecha",
            );
            self.tool_button(
                ui,
                Acao::Construcao.icone(),
                "Construção",
                Tool::Guide,
                "Linha de construção: auxiliar tracejada com snap; não entra no sólido",
            );
        });
        group(ui, "Extrusão", |ui| {
            for (op, icon, hint) in [
                (Op::Add, Acao::Base.icone(), "volume principal da peça"),
                (
                    Op::Join,
                    Acao::Saliencia.icone(),
                    "pino ou reforço unido ao volume",
                ),
                (
                    Op::Cut,
                    Acao::Corte.icone(),
                    "furo ou recorte que remove material",
                ),
            ] {
                if command_button(ui, icon, op.short(), self.new_op == op, true)
                    .on_hover_text(format!("{}: {hint}", op.label()))
                    .clicked()
                {
                    self.new_op = op;
                }
            }
        });
        group(ui, "Editar", |ui| {
            if command_button(
                ui,
                Acao::Girar.icone(),
                "Girar 90°",
                false,
                self.selected.is_some(),
            )
            .on_hover_text("Gira a forma selecionada (tecla R)")
            .clicked()
            {
                self.rotate_selected();
            }
            let can_delete = self.selected.is_some() || self.sel_guide.is_some();
            if command_button(ui, Acao::Excluir.icone(), "Excluir", false, can_delete)
                .on_hover_text("Exclui a seleção (Del)")
                .clicked()
            {
                self.delete_selected();
            }
        });
    }

    fn ribbon_features(&mut self, ui: &mut Ui) {
        group(ui, "Cortes e furos", |ui| {
            self.tool_button(
                ui,
                Acao::FuroNaFace.icone(),
                "Furo/corte",
                Tool::Cut3d,
                "Furo ou corte na face: clique numa face do 3D para furar ou abrir uma janela",
            );
            self.tool_button(
                ui,
                Acao::Fixacao.icone(),
                "Fixação",
                Tool::Feature,
                "Fixação: poste, furo de parafuso ou encaixe ligado à face clicada",
            );
        });
        group(ui, "Detalhes", |ui| {
            for (icon, name, kind, hint) in [
                (
                    Acao::Texto.icone(),
                    "Texto",
                    FinishKind::Text,
                    "Texto gravado ou em relevo",
                ),
                (
                    Acao::Ventilacao.icone(),
                    "Ventilação",
                    FinishKind::Slots,
                    "Grade de fendas",
                ),
                (
                    Acao::Textura.icone(),
                    "Textura",
                    FinishKind::Dots,
                    "Grade de pontos",
                ),
            ] {
                let on = self.tool == Tool::Finish && self.finish.kind == kind;
                if command_button(ui, icon, name, on, true)
                    .on_hover_text(hint)
                    .clicked()
                {
                    if on {
                        self.set_tool(Tool::Select);
                    } else {
                        self.finish.set_kind(kind);
                        self.set_tool(Tool::Finish);
                    }
                    self.tab = Tab::Finish;
                }
            }
        });
    }

    fn ribbon_enclosure(&mut self, ui: &mut Ui) {
        group(ui, "Gerar", |ui| {
            if command_button(ui, Acao::NovaCaixa.icone(), "Nova caixa", false, true)
                .on_hover_text("Gera a caixa ao redor dos componentes")
                .clicked()
            {
                self.generate_enclosure(enclosure::Part::Base, true);
                self.focus_content();
            }
            if command_button(ui, Acao::NovaTampa.icone(), "Nova tampa", false, true)
                .on_hover_text("Gera a tampa com borda de encaixe")
                .clicked()
            {
                self.generate_enclosure(enclosure::Part::Lid, true);
                self.focus_content();
            }
            if command_button(
                ui,
                Acao::MarcarTudo.icone(),
                "Marcar tudo",
                false,
                !self.molds.is_empty(),
            )
            .on_hover_text("Gera caixa e tampa com as portas, telas e parafusos marcados")
            .clicked()
            {
                self.mark_on_box();
            }
            if command_button(ui, Acao::RemoverCaixaGerada.icone(), "Remover\ncaixa gerada", false, true)
                .on_hover_text("Remove a caixa e a tampa geradas automaticamente; as formas desenhadas à mão ficam (Ctrl+Z desfaz)")
                .clicked()
            {
                self.clear_generated();
            }
        });
        group(ui, "Parafusos da tampa", |ui| {
            self.tool_button(
                ui,
                Acao::ParafusoLivre.icone(),
                "Livre",
                Tool::LidScrew,
                "Parafuso livre: clique na vista Superior (ou numa face do 3D) para pôr um poste na caixa e o furo na tampa",
            );
            if command_button(
                ui,
                Acao::RemoverParafusos.icone(),
                "Remover\nparafusos",
                false,
                !self.enc.lid_screws.is_empty(),
            )
            .on_hover_text(
                "Remove os parafusos livres da tampa; os dos cantos continuam (Ctrl+Z desfaz)",
            )
            .clicked()
            {
                self.push_undo_named("Remover parafusos livres");
                self.enc.lid_screws.clear();
            }
        });
        group(ui, "Tampa", |ui| {
            let on = self.enc.hinge.on;
            if command_button(ui, Acao::Dobradica.icone(), "Dobradiça", on, true)
                .on_hover_text("Dobradiça de pino na parede de trás (ajustes na seção Dobradiça)")
                .clicked()
            {
                self.enc.hinge.on = !on;
            }
        });
        group(ui, "Reforço", |ui| {
            let on = self.enc.braces.on;
            if command_button(ui, Acao::Cantos.icone(), "Cantos", on, true)
                .on_hover_text("Reforços triangulares (cotovelos) nos cantos internos da caixa")
                .clicked()
            {
                self.enc.braces.on = !on;
            }
        });
        group(ui, "Fixação da caixa", |ui| {
            let on = self.enc.ears.layout != enclosure::EarLayout::None;
            if command_button(ui, Acao::Orelhas.icone(), "Orelhas", on, true)
                .on_hover_text("Abas com furo para parafusar a caixa numa superfície (ajustes na seção Orelhas de fixação)")
                .clicked()
            {
                self.enc.ears.layout = if on {
                    enclosure::EarLayout::None
                } else {
                    enclosure::EarLayout::TwoSides
                };
            }
        });
        group(ui, "Em volta de", |ui| {
            let sel = self.sel_mold.filter(|i| *i < self.molds.len());
            if command_button(ui, Acao::SoEste.icone(), "Só este", false, sel.is_some())
                .on_hover_text("Moldar a caixa só em volta do componente selecionado")
                .clicked()
            {
                self.box_around_only(sel.unwrap());
            }
            if command_button(
                ui,
                Acao::Todos.icone(),
                "Todos",
                false,
                !self.molds.is_empty(),
            )
            .on_hover_text("Moldar a caixa em volta de todos os componentes visíveis")
            .clicked()
            {
                self.box_around_all();
            }
        });
        group(ui, "Peça ativa", |ui| {
            for (part, icon, name) in [
                (enclosure::Part::Base, Acao::PecaCaixa.icone(), "Caixa"),
                (enclosure::Part::Lid, Acao::PecaTampa.icone(), "Tampa"),
            ] {
                if command_button(ui, icon, name, self.enc_part == part, true)
                    .on_hover_text("Recebe os recortes manuais e a exportação")
                    .clicked()
                {
                    self.set_active_part(part);
                }
            }
        });
        group(ui, "Visualizar", |ui| {
            if command_button(
                ui,
                Acao::Montagem.icone(),
                "Montagem",
                self.view3d.assembly,
                true,
            )
            .on_hover_text("Mostra caixa e tampa montadas")
            .clicked()
            {
                self.view3d.assembly = !self.view3d.assembly;
            }
        });
    }

    fn ribbon_components(&mut self, ui: &mut Ui) {
        group(ui, "Componentes", |ui| {
            if command_button(
                ui,
                Acao::Biblioteca.icone(),
                "Biblioteca",
                self.tab == Tab::Fritz,
                true,
            )
            .on_hover_text("Buscar peças do Fritzing ou importar um projeto .fzz")
            .clicked()
            {
                self.side_tab_button(Tab::Fritz);
            }
            if command_button(
                ui,
                Acao::Moldes.icone(),
                "Moldes",
                self.tab == Tab::Molds,
                true,
            )
            .on_hover_text("Posição, medidas e conectores dos componentes no projeto")
            .clicked()
            {
                self.side_tab_button(Tab::Molds);
            }
            if command_button(
                ui,
                Acao::Objetos3d.icone(),
                "Objetos 3D",
                self.tab == Tab::Objects,
                true,
            )
            .on_hover_text("Importar STL/OBJ, selecionar e transformar objetos")
            .clicked()
            {
                self.side_tab_button(Tab::Objects);
            }
        });
    }

    fn ribbon_evaluate(&mut self, ui: &mut Ui) {
        group(ui, "Avaliar", |ui| {
            if command_button(
                ui,
                Acao::Espessura.icone(),
                "Espessura",
                false,
                self.solid.is_some(),
            )
            .on_hover_text("Mede a menor espessura de parede e marca as regiões finas")
            .clicked()
            {
                self.run_thickness();
            }
        });
        group(ui, "Impressão", |ui| {
            if command_button(ui, Acao::Verificar.icone(), "Verificar", false, self.solid.is_some())
                .on_hover_text("Balanços sem apoio, detalhes pequenos, folgas, interferência, espessura e orientação")
                .clicked()
            {
                self.run_print_check();
                self.select_ribbon_tab(RibbonTab::Print);
            }
        });
        group(ui, "Exibição", |ui| {
            if command_button(
                ui,
                Acao::Arame.icone(),
                "Arame",
                self.view3d.wireframe,
                true,
            )
            .on_hover_text("Mostra só as arestas no 3D")
            .clicked()
            {
                self.view3d.wireframe = !self.view3d.wireframe;
            }
            if command_button(
                ui,
                Acao::Projecoes.icone(),
                "Projeções",
                self.show_projections,
                true,
            )
            .on_hover_text("Linhas-guia das outras vistas")
            .clicked()
            {
                self.show_projections = !self.show_projections;
            }
            if command_button(ui, Acao::Enquadrar.icone(), "Enquadrar", false, true)
                .on_hover_text("Ajusta todas as vistas ao conteúdo")
                .clicked()
            {
                self.focus_content();
            }
        });
    }

    fn ribbon_print(&mut self, ui: &mut Ui) {
        group(ui, "Exportar", |ui| {
            if command_button(
                ui,
                Acao::ExportarStl.icone(),
                "STL",
                false,
                self.solid.is_some(),
            )
            .on_hover_text("Exporta o sólido da peça ativa em STL")
            .clicked()
            {
                self.export(false);
            }
            if command_button(
                ui,
                Acao::Exportar3mf.icone(),
                "3MF",
                false,
                self.solid.is_some(),
            )
            .on_hover_text("Exporta o sólido da peça ativa em 3MF")
            .clicked()
            {
                self.export(true);
            }
        });
        group(ui, "Projeto", |ui| {
            if command_button(ui, Acao::Salvar.icone(), "Salvar", false, true)
                .on_hover_text("Salva o projeto (Ctrl+S)")
                .clicked()
            {
                self.save_project();
            }
            if command_button(ui, Acao::Abrir.icone(), "Abrir", false, true)
                .on_hover_text("Abre o projeto do caminho definido na aba Imprimir")
                .clicked()
            {
                self.load_project();
            }
        });
    }

    /// Barra de status inferior.
    pub(crate) fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let ativas = self.tasks.rotulos();
            if !ativas.is_empty() {
                ui.spinner();
                let (rotulo, seg) = &ativas[0];
                let mais = if ativas.len() > 1 {
                    format!(" (+{})", ativas.len() - 1)
                } else {
                    String::new()
                };
                ui.label(format!("{rotulo}… {seg:.0} s{mais}"));
                if ui
                    .button("Cancelar")
                    .on_hover_text("Interrompe a tarefa em andamento")
                    .clicked()
                {
                    self.cancelar_tarefas();
                }
                ui.separator();
            }
            // mensagem velha vira a dica da ferramenta (em cinza) para a barra
            // não ficar mostrando algo de minutos atrás
            let age = ui.input(|i| i.time) - self.chrome.status_since;
            if self.chrome.status_since >= 0.0 && age > super::flow::STATUS_STALE_SECS {
                ui.label(
                    egui::RichText::new(super::flow::tool_hint(self.tool))
                        .size(12.0)
                        .weak(),
                );
            } else {
                ui.label(egui::RichText::new(&self.status).size(12.0));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Ferramenta: {}   ·   Peça ativa: {}   ·   Snap: {} mm   ·   3D: {}",
                        tool_name(self.tool),
                        if self.enc_part == enclosure::Part::Base {
                            "Caixa"
                        } else {
                            "Tampa"
                        },
                        self.snap,
                        self.view3d.renderer.name()
                    ))
                    .size(12.0)
                    .color(ACCENT),
                );
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_aba_da_barra_acompanha_uma_aba_lateral() {
        for t in RibbonTab::ALL {
            assert!(!t.label().is_empty());
        }
        assert_eq!(RibbonTab::Sketch.side_tab(), Tab::Draw);
        assert_eq!(RibbonTab::Enclosure.side_tab(), Tab::Enc);
        assert_eq!(RibbonTab::Evaluate.side_tab(), Tab::Print);
    }

    #[test]
    fn aba_lateral_ajusta_a_barra_e_vice_versa() {
        let mut a = App::new();
        a.fz.rx = None;
        a.tab = Tab::Enc;
        a.sync_ribbon();
        assert_eq!(a.ribbon, RibbonTab::Enclosure);
        a.select_ribbon_tab(RibbonTab::Components);
        assert_eq!(a.tab, Tab::Fritz);
        a.tab = Tab::Molds;
        a.sync_ribbon();
        assert_eq!(
            a.ribbon,
            RibbonTab::Components,
            "moldes pertence a Componentes"
        );
        // Avaliar e Imprimir dividem a aba lateral e não se sobrescrevem
        a.select_ribbon_tab(RibbonTab::Evaluate);
        a.sync_ribbon();
        assert_eq!(a.ribbon, RibbonTab::Evaluate);
    }

    #[test]
    fn toda_ferramenta_tem_nome_para_a_barra_de_status() {
        for t in [
            Tool::Select,
            Tool::Rect,
            Tool::Circle,
            Tool::Slot,
            Tool::Polygon,
            Tool::Poly,
            Tool::Guide,
            Tool::Feature,
            Tool::Cut3d,
            Tool::Finish,
            Tool::Place,
            Tool::LidScrew,
        ] {
            assert!(!tool_name(t).is_empty());
        }
    }
}
