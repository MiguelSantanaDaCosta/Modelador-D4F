//! Ajuda rápida: atalhos, uso do mouse e um roteiro de início (tecla F1).

use super::layout::PANES;
use super::*;

/// Atalhos de teclado (tecla, o que faz).
pub(crate) const SHORTCUTS: [(&str, &str); 15] = [
    ("Ctrl+Z", "Desfazer"),
    ("Ctrl+Y  ou  Ctrl+Shift+Z", "Refazer"),
    ("Ctrl+S", "Salvar o projeto"),
    (
        "Del",
        "Excluir a seleção (forma, recurso ou linha de construção)",
    ),
    (
        "R",
        "Girar 90° a forma selecionada (aperte R e espere um instante; R + Enter também vale)",
    ),
    (
        "Ctrl+D",
        "Duplicar a seleção (forma, recurso, componente ou linha)",
    ),
    (
        "Ctrl+clique · arrastar no vazio",
        "Soma ou tira formas da seleção · seleção por janela (esquerda para a direita: só o que cabe inteiro; direita para a esquerda: também o que cruza)",
    ),
    (
        "Setas",
        "Mover a seleção pelo passo do snap (Shift: passo ×10)",
    ),
    ("Enter", "Fechar a polilinha em desenho"),
    (
        "Esc",
        "Cancelar o desenho em andamento (ou fechar esta ajuda)",
    ),
    (
        "Digitar (REC, C, L, SL, POL, XL)",
        "Linha de comando: troca a ferramenta. Enter sozinho repete o último comando",
    ),
    (
        "Digitar medidas (40,20 · 40x20 · 15 · 10<45 · D 12); a faixa mostra como foi lida",
        "Com um desenho em andamento: largura,altura · raio · comprimento<ângulo · diâmetro. #x,y marca o ponto inicial",
    ),
    (
        "ZE · U · REDO · DEL · OS",
        "Enquadrar tudo · desfazer · refazer · apagar · liga/desliga snap de objeto",
    ),
    ("0", "Mostrar todas as vistas"),
    ("F1", "Abrir ou fechar esta ajuda"),
];

/// Uso do mouse (onde, o que faz).
pub(crate) const MOUSE: [(&str, &str); 10] = [
    (
        "Vistas 2D · arrastar",
        "Desenha com a ferramenta ativa ou move a seleção",
    ),
    ("Vistas 2D · botão direito ou do meio", "Desloca a vista"),
    ("Vistas 2D · roda", "Zoom no ponto sob o mouse"),
    (
        "Vistas 2D · duplo clique no botão do meio",
        "Enquadrar tudo (ZE); ZW dá zoom por janela",
    ),
    (
        "Vistas 2D · alças brancas",
        "Arraste para redimensionar a forma selecionada",
    ),
    (
        "Vistas 2D · botão direito (sem arrastar)",
        "Menu com as ações do que está sob o mouse",
    ),
    (
        "Vistas 2D · duplo clique",
        "Abre as propriedades do que está sob o mouse",
    ),
    ("3D · arrastar no vazio", "Orbita a câmera"),
    ("3D · Shift+arrastar ou botão direito", "Desloca a câmera"),
    ("3D · roda", "Zoom"),
];

/// Roteiro de início.
pub(crate) const STEPS: [&str; 5] = [
    "Componentes: busque peças na biblioteca ou importe um projeto .fzz e posicione-as.",
    "Caixa: gere a caixa e a tampa; Marcar tudo aplica portas, telas e parafusos.",
    "Formas e Recursos: arraste formas, abra furos, escreva textos e faça ventilação.",
    "Avaliar: confira a espessura das paredes e as regiões finas.",
    "Imprimir: escolha o perfil da impressora e exporte em STL ou 3MF.",
];

/// Áreas da tela (nome, para que serve).
pub(crate) const AREAS: [(&str, &str); 6] = [
    (
        "Barra de comandos",
        "Abas na ordem do fluxo: Componentes, Caixa, Esboço, Recursos, Avaliar e Imprimir, com os botões de cada assunto.",
    ),
    (
        "Árvore de recursos",
        "Componentes, caixa, tampa e seus esboços; clique para selecionar.",
    ),
    (
        "Propriedades",
        "Medidas e operação da seleção, mais as configurações da aba ativa.",
    ),
    (
        "Vistas",
        "Superior, Frontal, Lateral e 3D. Arraste o nome de uma vista até a borda de outra para encaixar.",
    ),
    (
        "Painel de formas",
        "Formas prontas (caixa, cilindro, ranhura, hexágono...) para colocar por clique ou arrasto.",
    ),
    (
        "Barra de status",
        "Mensagem atual, ferramenta, peça ativa e snap.",
    ),
];

/// Linha do atalho das teclas 1–4, gerada da ordem real das vistas.
pub(crate) fn focus_shortcut() -> (String, String) {
    let names: Vec<&str> = PANES.iter().map(|p| p.name()).collect();
    (
        format!("1 – {}", PANES.len()),
        format!("Ver só uma vista: {}", names.join(", ")),
    )
}

impl App {
    /// Janela de ajuda rápida.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.chrome.show_help {
            return;
        }
        let mut open = true;
        egui::Window::new("Ajuda rápida")
            .open(&mut open)
            .default_width(560.0)
            .default_height(620.0)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Como começar");
                    for (i, s) in STEPS.iter().enumerate() {
                        ui.label(format!("{}. {s}", i + 1));
                    }
                    ui.separator();
                    ui.heading("Atalhos de teclado");
                    egui::Grid::new("ajuda_atalhos")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            let (k, d) = focus_shortcut();
                            ui.label(egui::RichText::new(k).strong().monospace());
                            ui.label(d);
                            ui.end_row();
                            for (k, d) in SHORTCUTS {
                                ui.label(egui::RichText::new(k).strong().monospace());
                                ui.label(d);
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    ui.heading("Comandos digitados");
                    ui.small("Digite no teclado com uma vista em foco e aperte Enter (ou Espaço).");
                    egui::Grid::new("ajuda_comandos")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            for (k, d) in super::COMANDOS {
                                ui.label(egui::RichText::new(k).strong().monospace());
                                ui.label(d);
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    ui.heading("Mouse");
                    egui::Grid::new("ajuda_mouse")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            for (k, d) in MOUSE {
                                ui.label(egui::RichText::new(k).strong());
                                ui.label(d);
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    ui.heading("Áreas da tela");
                    for (n, d) in AREAS {
                        ui.label(format!("{n}: {d}"));
                    }
                });
            });
        self.chrome.show_help = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tecla_de_foco_segue_a_ordem_das_vistas() {
        let (k, d) = focus_shortcut();
        assert_eq!(k, "1 – 4");
        assert_eq!(d, "Ver só uma vista: Superior, 3D, Frontal, Lateral");
    }

    #[test]
    fn nada_vazio_na_ajuda() {
        for (k, d) in SHORTCUTS.iter().chain(MOUSE.iter()).chain(AREAS.iter()) {
            assert!(!k.is_empty() && !d.is_empty());
        }
        assert!(STEPS.iter().all(|s| !s.is_empty()));
    }
}
