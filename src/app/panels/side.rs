//! Painel lateral: propriedades da seleção e conteúdo da aba ativa.

use super::*;

impl App {
    pub(crate) fn side_panel(&mut self, ui: &mut egui::Ui) {
        // Só serializa o projeto quando há entrada capaz de editar o painel
        // (clique, arrasto, teclado); em repouso o quadro não paga esse custo.
        let may_edit = ui.input(|i| {
            i.pointer.any_down()
                || i.pointer.any_released()
                || i.events
                    .iter()
                    .any(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone))
        });
        let before = may_edit.then(|| self.project());
        let before_bytes = before.as_ref().and_then(|b| serde_json::to_vec(b).ok());
        let epoch = self.history_epoch;
        // Árvore de recursos no alto; abaixo, propriedades da seleção e as
        // configurações da aba escolhida na barra de comandos.
        self.feature_tree(ui);
        ui.separator();
        // Propriedades da forma só aparecem onde editar formas faz sentido;
        // nas abas de componentes e de impressão ficariam no caminho.
        let has_selection = (self.selected.is_some() || self.sel_guide.is_some())
            && matches!(self.tab, Tab::Draw | Tab::Finish | Tab::Enc);
        egui::ScrollArea::vertical()
            .id_salt(("propriedades", self.tab))
            .show(ui, |ui| {
                if has_selection {
                    egui::CollapsingHeader::new(egui::RichText::new("Propriedades").strong())
                        .id_salt("props_forma")
                        .default_open(true)
                        .show(ui, |ui| self.shape_props(ui));
                    ui.separator();
                }
                match self.tab {
                    Tab::Draw => self.tab_draw(ui),
                    Tab::Molds => self.tab_molds(ui),
                    Tab::Finish => self.tab_finish(ui),
                    Tab::Fritz => self.tab_fritzing(ui),
                    Tab::Enc => self.tab_enclosure(ui),
                    Tab::Print => self.tab_print(ui),
                    Tab::Objects => self.tab_objects(ui),
                }
            });
        // Um gesto de edição no painel também inclui moldes, conexões e parâmetros.
        if let Some(before) = before
            && epoch == self.history_epoch
            && before_bytes != serde_json::to_vec(&self.project()).ok()
        {
            if !self.chrome.sidebar_edit {
                self.undo.push(before);
                if self.undo.len() > 200 {
                    self.undo.remove(0);
                }
                self.redo.clear();
                self.history_epoch += 1;
            }
            self.chrome.sidebar_edit = true;
        }
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            self.chrome.sidebar_edit = false;
        }
    }
}
