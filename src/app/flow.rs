//! Fluxo de trabalho guiado (etapas e "próximo passo") e retorno das
//! ferramentas (dica da ferramenta ativa, cursor, mensagens que expiram).
//! As abas continuam livres: as etapas só sugerem o caminho.

use super::icons::ACCENT;
use super::ribbon::tool_name;
use super::*;

/// Etapas do caminho sugerido.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Components,
    Enclosure,
    Details,
    Print,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StepState {
    Done,
    /// Próxima etapa obrigatória.
    Current,
    Pending,
}

impl Step {
    pub(crate) const ALL: [Step; 4] = [
        Step::Components,
        Step::Enclosure,
        Step::Details,
        Step::Print,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Step::Components => "Componentes",
            Step::Enclosure => "Caixa",
            Step::Details => "Detalhes",
            Step::Print => "Imprimir",
        }
    }

    pub(crate) fn optional(self) -> bool {
        self == Step::Details
    }

    pub(crate) fn ribbon(self) -> RibbonTab {
        match self {
            Step::Components => RibbonTab::Components,
            Step::Enclosure => RibbonTab::Enclosure,
            Step::Details => RibbonTab::Features,
            Step::Print => RibbonTab::Print,
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Step::Components => {
                "Busque peças na biblioteca, importe um projeto .fzz ou crie um componente em branco."
            }
            Step::Enclosure => "Gere a caixa e a tampa em volta dos componentes marcados.",
            Step::Details => {
                "Opcional: cortes, textos, ventilação, bordas redondas, orelhas e dobradiça."
            }
            Step::Print => {
                "Verifique a impressão (apoios, detalhes, folgas, espessura) e exporte em STL ou 3MF."
            }
        }
    }
}

/// O que o modelo diz sobre o trabalho feito. É o único insumo do estado das
/// etapas: a regra fica numa função pura (`etapas`), testável sem interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fatos {
    /// Componentes marcados para entrar na caixa.
    pub(crate) componentes_na_caixa: usize,
    /// Caixa e tampa já geradas (formas automáticas nas duas vistas).
    pub(crate) caixa_gerada: bool,
    /// Formas desenhadas à mão ou recursos de detalhe ligados.
    pub(crate) detalhes: bool,
    /// O sólido atual já foi exportado.
    pub(crate) exportado: bool,
}

impl Fatos {
    pub(crate) fn do_app(app: &App) -> Self {
        let auto = |sk: &crate::sketch::Sketches| sk.views.iter().flatten().any(|s| s.auto);
        let manuais = tree::counts(&app.sk).0 + tree::counts(&app.other_sk).0;
        Fatos {
            componentes_na_caixa: app.molds.iter().filter(|m| m.boxed()).count(),
            caixa_gerada: auto(&app.sk) && auto(&app.other_sk),
            detalhes: manuais > 0
                || !app.enc.lid_screws.is_empty()
                || app.enc.ears.layout != enclosure::EarLayout::None
                || app.enc.hinge.on
                || app.enc.braces.on
                || app.enc.edge_r >= 0.2,
            // exportou o sólido atual (mudar o desenho exige exportar de novo)
            exportado: app.print.exported_version == Some(app.solid_version),
        }
    }

    fn feita(self, step: Step) -> bool {
        match step {
            Step::Components => self.componentes_na_caixa > 0,
            Step::Enclosure => self.caixa_gerada,
            // detalhes só valem sobre uma caixa que já existe
            Step::Details => self.caixa_gerada && self.detalhes,
            // só vale exportar o que foi gerado
            Step::Print => self.caixa_gerada && self.exportado,
        }
    }
}

/// Primeira etapa obrigatória ainda não cumprida.
pub(crate) fn proxima_etapa(f: Fatos) -> Option<Step> {
    [Step::Components, Step::Enclosure, Step::Print]
        .into_iter()
        .find(|s| !f.feita(*s))
}

/// Estado de cada etapa, a partir só dos fatos do modelo.
pub(crate) fn etapas(f: Fatos) -> [(Step, StepState); 4] {
    let cur = proxima_etapa(f);
    Step::ALL.map(|s| {
        let st = if f.feita(s) {
            StepState::Done
        } else if cur == Some(s) {
            StepState::Current
        } else {
            StepState::Pending
        };
        (s, st)
    })
}

/// A etapa já foi cumprida?
#[cfg(test)]
pub(crate) fn is_done(app: &App, step: Step) -> bool {
    Fatos::do_app(app).feita(step)
}

/// Primeira etapa obrigatória ainda não cumprida.
pub(crate) fn next_required(app: &App) -> Option<Step> {
    proxima_etapa(Fatos::do_app(app))
}

pub(crate) fn states(app: &App) -> [(Step, StepState); 4] {
    etapas(Fatos::do_app(app))
}

/// Rótulo do botão que executa a etapa.
fn action_label(step: Step) -> &'static str {
    match step {
        Step::Components => "Adicionar componentes",
        Step::Enclosure => "Gerar caixa e tampa",
        Step::Details => "Ver detalhes",
        Step::Print => "Verificar e exportar",
    }
}

/// Instrução curta da ferramenta ativa.
pub(crate) fn tool_hint(t: Tool) -> &'static str {
    match t {
        Tool::Select => "Clique numa forma ou componente para selecionar; arraste para mover.",
        Tool::Rect => {
            "Clique no 1º canto e no canto oposto (ou arraste) para desenhar o retângulo."
        }
        Tool::Circle => {
            "Clique no centro e na borda (ou arraste do centro até a borda) para o círculo."
        }
        Tool::Slot => "Clique nos centros das duas pontas (ou arraste); a largura está no painel.",
        Tool::Polygon => {
            "Clique no centro e num vértice (ou arraste); o número de lados está no painel."
        }
        Tool::Poly => {
            "Clique nos pontos; o ângulo aparece e puxa para 90° (Shift força). Enter ou o 1º ponto fecha."
        }
        Tool::Guide => {
            "Clique dois pontos (ou arraste) para uma linha de construção; não entra no sólido."
        }
        Tool::Feature => "Clique numa vista 2D ou numa face do 3D para ligar o recurso escolhido.",
        Tool::Cut3d => "Passe o mouse numa face do 3D e clique para abrir o furo ou corte.",
        Tool::Finish => "Passe o mouse numa face do 3D e clique para aplicar o acabamento.",
        Tool::Place => "Clique numa vista ou numa face do 3D para colocar a forma escolhida.",
        Tool::LidScrew => {
            "Clique na vista Superior (ou numa face do 3D) para posicionar o parafuso."
        }
    }
}

/// Cursor do mouse sobre as vistas para cada ferramenta.
pub(crate) fn tool_cursor(t: Tool) -> egui::CursorIcon {
    match t {
        Tool::Select => egui::CursorIcon::Default,
        _ => egui::CursorIcon::Crosshair,
    }
}

/// Idade (s) a partir da qual uma mensagem de status é considerada velha.
pub(crate) const STATUS_STALE_SECS: f64 = 12.0;
/// Quanto tempo o aviso flutuante fica na tela.
pub(crate) const TOAST_SECS: f64 = 4.0;

/// O que o Esc deve fazer agora.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EscAction {
    CancelDrawing,
    BackToSelect,
    ClearSelection,
    Nothing,
}

pub(crate) fn esc_action(app: &App) -> EscAction {
    if app.poly.is_some() || app.draft.is_some() || app.drag_guide.is_some() {
        EscAction::CancelDrawing
    } else if app.tool != Tool::Select {
        EscAction::BackToSelect
    } else if app.selected.is_some()
        || app.sel_guide.is_some()
        || app.sel_mold.is_some()
        || !app.obj.selected.is_empty()
    {
        EscAction::ClearSelection
    } else {
        EscAction::Nothing
    }
}

impl App {
    /// Esc: cancela o desenho em andamento; senão volta a Selecionar; senão
    /// limpa a seleção.
    pub(crate) fn escape(&mut self) {
        match esc_action(self) {
            EscAction::CancelDrawing => {
                self.poly = None;
                self.draft = None;
                self.drag_guide = None;
                self.status = "Desenho cancelado.".into();
            }
            EscAction::BackToSelect => {
                self.set_tool(Tool::Select);
                self.status = "Ferramenta: Selecionar.".into();
            }
            EscAction::ClearSelection => {
                self.selected = None;
                self.limpar_extras();
                self.sel_guide = None;
                self.sel_mold = None;
                self.obj.selected.clear();
            }
            EscAction::Nothing => {}
        }
    }

    /// Executa a ação sugerida de uma etapa.
    pub(crate) fn run_step(&mut self, step: Step) {
        self.select_ribbon_tab(step.ribbon());
        match step {
            Step::Components => {
                self.status =
                    "Busque peças, importe um .fzz ou crie um componente em branco.".into();
            }
            Step::Enclosure => {
                if self.molds.iter().any(|m| m.boxed()) {
                    self.mark_on_box();
                } else {
                    self.status = "Adicione ao menos um componente antes de gerar a caixa.".into();
                }
            }
            Step::Details => {}
            Step::Print => {
                if self.solid.is_some() {
                    self.run_print_check();
                } else {
                    self.status = "Gere a caixa antes de analisar e exportar.".into();
                }
            }
        }
    }

    /// Acompanha mudanças da mensagem de status (para o aviso flutuante e para
    /// envelhecer mensagens).
    pub(crate) fn track_status(&mut self, now: f64) {
        if self.chrome.status_since < 0.0 {
            // primeira vez: só memoriza, sem avisar
            self.chrome.status_seen = self.status.clone();
            self.chrome.status_since = now;
            return;
        }
        if self.status != self.chrome.status_seen {
            self.chrome.status_seen = self.status.clone();
            self.chrome.status_since = now;
            if !self.status.is_empty() {
                self.chrome.toast_text = self.status.clone();
                self.chrome.toast_since = now;
            }
        }
    }

    /// Faixa de etapas com o botão do próximo passo.
    pub(crate) fn flow_bar(&mut self, ui: &mut egui::Ui) {
        if self.tab == Tab::Objects && !self.obj.list.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Objetos 3D");
                ui.label("Selecione uma peça para mover, editar ou abrir furos.");
                if ui.button("Verificar e exportar").clicked() {
                    self.select_ribbon_tab(RibbonTab::Print);
                    self.run_print_check();
                }
            });
            return;
        }
        let st = states(self);
        let next = next_required(self);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(egui::RichText::new("Fluxo").weak().size(12.0));
            for (i, (step, state)) in st.into_iter().enumerate() {
                if i > 0 {
                    ui.label(egui::RichText::new("›").weak());
                }
                let r = step_chip(ui, i + 1, step, state, self.ribbon == step.ribbon());
                if r.clicked() {
                    self.toggle_ribbon_tab(step.ribbon());
                }
                r.on_hover_text(format!(
                    "{}{}",
                    step.hint(),
                    if step.optional() { " (opcional)" } else { "" }
                ));
            }
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| match next {
                    Some(step) => {
                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new(format!("Próximo: {}", action_label(step)))
                                    .strong(),
                            ))
                            .on_hover_text(step.hint())
                            .clicked()
                        {
                            self.run_step(step);
                        }
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("Tudo pronto. Exporte de novo se mudar algo.")
                                .color(ACCENT),
                        );
                    }
                },
            );
        });
    }

    /// Linha com a instrução da ferramenta ativa e o que o Esc faz agora.
    pub(crate) fn tool_hint_bar(&mut self, ui: &mut egui::Ui) {
        let progress = if let Some((_, pts)) = &self.poly {
            format!("  ·  {} ponto(s) marcado(s)", pts.len())
        } else if self.draft.is_some() {
            "  ·  desenhando".to_string()
        } else {
            String::new()
        };
        let esc = match esc_action(self) {
            EscAction::CancelDrawing => "Esc cancela o desenho",
            EscAction::BackToSelect => "Esc volta a Selecionar",
            EscAction::ClearSelection => "Esc limpa a seleção",
            EscAction::Nothing => "",
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(tool_name(self.tool))
                    .strong()
                    .color(ACCENT),
            );
            // digitando uma medida, a faixa cede o lugar à leitura (sem quebrar linha)
            let digitando = self.leitura_atual().is_some();
            if !digitando {
                ui.label(format!("{}{progress}", tool_hint(self.tool)));
            }
            if !esc.is_empty() && !digitando {
                ui.label(egui::RichText::new(format!("·  {esc}")).weak());
            }
            if self.editando() {
                ui.label(egui::RichText::new(self.prompt_edicao()).color(ACCENT));
            }
            if !self.chrome.cmd.buf.is_empty() {
                ui.label(
                    egui::RichText::new(format!("Comando: {}▏", self.chrome.cmd.buf))
                        .monospace()
                        .color(ACCENT),
                );
                // como a medida será lida, antes do Enter (P15)
                if let Some(l) = self.leitura_atual() {
                    ui.label(egui::RichText::new(format!("=  lido como {l}")).strong());
                    if self.chrome.cmd.buf.contains(',') {
                        ui.label(
                            egui::RichText::new(
                                "(a vírgula separa os dois valores; decimal é ponto: 40.5)",
                            )
                            .weak(),
                        );
                    }
                }
            } else if self.draft.is_some() || self.poly.is_some() {
                ui.label(
                    egui::RichText::new("·  digite a medida (ex.: 40,20 ou 40x20) e Enter").weak(),
                );
            }
        });
    }

    /// Aviso flutuante que mostra o resultado da última ação por alguns segundos.
    pub(crate) fn toast_overlay(&mut self, ctx: &egui::Context, now: f64) {
        let age = now - self.chrome.toast_since;
        if self.chrome.toast_text.is_empty() || !(0.0..TOAST_SECS).contains(&age) {
            return;
        }
        let fade = ((TOAST_SECS - age) / 1.0).clamp(0.0, 1.0) as f32;
        let area = self.layout_area;
        if area.width() < 200.0 {
            return;
        }
        let text: String = self.chrome.toast_text.chars().take(140).collect();
        egui::Area::new(egui::Id::unique("aviso_flutuante"))
            .fixed_pos(egui::pos2(area.center().x - 230.0, area.max.y - 74.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(text);
                });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Bolinha numerada (ou marca de feito) com o nome da etapa.
fn step_chip(
    ui: &mut egui::Ui,
    n: usize,
    step: Step,
    state: StepState,
    here: bool,
) -> egui::Response {
    let label = if step.optional() {
        format!("{} (opcional)", step.label())
    } else {
        step.label().to_string()
    };
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label, font, ui.visuals().text_color());
    let size = egui::vec2(galley.size().x + 40.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    let vis = ui.visuals();
    let (circle, ink) = match state {
        StepState::Done => (Color32::from_rgb(90, 190, 120), Color32::BLACK),
        StepState::Current => (ACCENT, Color32::BLACK),
        StepState::Pending => (vis.widgets.inactive.bg_fill, vis.text_color()),
    };
    if resp.hovered() || here {
        painter.rect_filled(
            rect,
            4.0,
            if here {
                Color32::from_rgba_unmultiplied(86, 156, 235, 40)
            } else {
                vis.widgets.hovered.weak_bg_fill
            },
        );
    }
    let c = egui::pos2(rect.min.x + 15.0, rect.center().y);
    painter.circle_filled(c, 9.0, circle);
    if state == StepState::Done {
        // marca de feito desenhada (a fonte não tem ✓)
        let st = egui::Stroke::new(2.0, ink);
        painter.line_segment([c + egui::vec2(-4.0, 0.5), c + egui::vec2(-1.0, 3.5)], st);
        painter.line_segment([c + egui::vec2(-1.0, 3.5), c + egui::vec2(4.5, -3.0)], st);
    } else {
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            n.to_string(),
            egui::FontId::proportional(12.0),
            ink,
        );
    }
    let text_color = match state {
        StepState::Pending if !here => vis.weak_text_color(),
        _ => vis.text_color(),
    };
    painter.galley(
        egui::pos2(rect.min.x + 30.0, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new();
        a.fz.rx = None;
        a
    }

    fn com_componente(a: &mut App) {
        a.molds.push(PlacedMold::new(mold::custom_component(
            "Placa",
            Vec3::new(40.0, 10.0, 25.0),
        )));
    }

    /// P1: nenhuma combinação de fatos sem componentes e sem caixa mostra etapa
    /// concluída (antes, um desenho à mão pintava "Detalhes" de verde).
    #[test]
    fn sem_componente_nem_caixa_nenhuma_etapa_fica_concluida() {
        for detalhes in [false, true] {
            for exportado in [false, true] {
                let f = Fatos {
                    componentes_na_caixa: 0,
                    caixa_gerada: false,
                    detalhes,
                    exportado,
                };
                let st = etapas(f);
                assert!(
                    st.iter().all(|(_, s)| *s != StepState::Done),
                    "{f:?} -> {st:?}"
                );
                assert_eq!(st[0], (Step::Components, StepState::Current));
            }
        }
        assert_eq!(etapas(Fatos::default())[0].1, StepState::Current);
    }

    #[test]
    fn etapas_por_tabela_de_fatos() {
        use StepState::*;
        let casos = [
            // componente marcado, sem caixa: falta a caixa
            (
                Fatos {
                    componentes_na_caixa: 2,
                    ..Fatos::default()
                },
                [Done, Current, Pending, Pending],
            ),
            // caixa gerada: falta imprimir; detalhes seguem opcionais
            (
                Fatos {
                    componentes_na_caixa: 1,
                    caixa_gerada: true,
                    ..Fatos::default()
                },
                [Done, Done, Pending, Current],
            ),
            // detalhe feito
            (
                Fatos {
                    componentes_na_caixa: 1,
                    caixa_gerada: true,
                    detalhes: true,
                    exportado: false,
                },
                [Done, Done, Done, Current],
            ),
            // tudo
            (
                Fatos {
                    componentes_na_caixa: 1,
                    caixa_gerada: true,
                    detalhes: true,
                    exportado: true,
                },
                [Done, Done, Done, Done],
            ),
            // "exportado" sem caixa não conta
            (
                Fatos {
                    exportado: true,
                    ..Fatos::default()
                },
                [Current, Pending, Pending, Pending],
            ),
        ];
        for (f, esperado) in casos {
            let st: Vec<StepState> = etapas(f).iter().map(|(_, s)| *s).collect();
            assert_eq!(st, esperado, "{f:?}");
        }
    }

    #[test]
    fn desenho_a_mao_sem_componentes_nao_conclui_detalhes() {
        let mut a = app();
        a.sk.views[0].push(crate::sketch::Shape::new(
            crate::sketch::Geometry::Rect {
                min: Vec2::new(0.0, 0.0),
                max: Vec2::new(10.0, 10.0),
                corner: crate::sketch::Corner::default(),
            },
            Op::Add,
        ));
        assert!(Fatos::do_app(&a).detalhes, "o fato existe");
        assert!(!is_done(&a, Step::Details), "mas a etapa não se conclui");
        assert!(states(&a).iter().all(|(_, s)| *s != StepState::Done));
    }

    #[test]
    fn projeto_vazio_comeca_nos_componentes() {
        let a = app();
        assert_eq!(next_required(&a), Some(Step::Components));
        let st = states(&a);
        assert_eq!(st[0], (Step::Components, StepState::Current));
        assert!(st[1..].iter().all(|(_, s)| *s == StepState::Pending));
    }

    #[test]
    fn etapas_avancam_com_o_trabalho_feito() {
        let mut a = app();
        com_componente(&mut a);
        assert!(is_done(&a, Step::Components));
        assert_eq!(next_required(&a), Some(Step::Enclosure));

        a.run_step(Step::Enclosure);
        assert!(is_done(&a, Step::Enclosure), "caixa e tampa geradas");
        assert_eq!(next_required(&a), Some(Step::Print));
        assert!(!is_done(&a, Step::Details), "detalhes são opcionais");

        // um detalhe feito marca a etapa; exportar fecha o fluxo
        a.enc.ears.layout = enclosure::EarLayout::TwoSides;
        assert!(is_done(&a, Step::Details));
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.solid_version += 1;
        a.print.exported_version = Some(a.solid_version);
        assert_eq!(next_required(&a), None);
        // mudar o sólido exige exportar de novo
        a.solid_version += 1;
        assert_eq!(next_required(&a), Some(Step::Print));
    }

    #[test]
    fn componente_fora_da_caixa_nao_conta() {
        let mut a = app();
        com_componente(&mut a);
        a.molds[0].in_box = false;
        assert!(!is_done(&a, Step::Components));
    }

    #[test]
    fn toda_ferramenta_tem_dica_e_cursor() {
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
            assert!(tool_hint(t).len() > 15, "{t:?}");
        }
        assert_eq!(tool_cursor(Tool::Select), egui::CursorIcon::Default);
        assert_eq!(tool_cursor(Tool::Rect), egui::CursorIcon::Crosshair);
    }

    #[test]
    fn esc_cancela_depois_volta_a_selecionar_depois_limpa() {
        let mut a = app();
        com_componente(&mut a);
        a.set_tool(Tool::Poly);
        a.poly = Some((ViewKind::Top, vec![Vec2::ZERO, Vec2::new(5.0, 0.0)]));
        assert_eq!(esc_action(&a), EscAction::CancelDrawing);
        a.escape();
        assert!(a.poly.is_none() && a.tool == Tool::Poly);
        assert_eq!(esc_action(&a), EscAction::BackToSelect);
        a.escape();
        assert_eq!(a.tool, Tool::Select);
        a.sel_mold = Some(0);
        assert_eq!(esc_action(&a), EscAction::ClearSelection);
        a.escape();
        assert!(a.sel_mold.is_none());
        assert_eq!(esc_action(&a), EscAction::Nothing);
    }

    #[test]
    fn aviso_so_aparece_quando_a_mensagem_muda() {
        let mut a = app();
        a.status = "inicial".into();
        a.track_status(1.0); // primeira vez: sem aviso
        assert!(a.chrome.toast_text.is_empty());
        a.track_status(2.0);
        assert!(a.chrome.toast_text.is_empty(), "mesma mensagem não avisa");
        a.status = "Caixa gerada.".into();
        a.track_status(3.0);
        assert_eq!(a.chrome.toast_text, "Caixa gerada.");
        assert_eq!(a.chrome.toast_since, 3.0);
        a.track_status(4.0);
        assert_eq!(
            a.chrome.toast_since, 3.0,
            "o aviso não reinicia sem mudança"
        );
    }
}
