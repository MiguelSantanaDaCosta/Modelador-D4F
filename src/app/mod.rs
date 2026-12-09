mod actions;
#[cfg(test)]
mod capturas_docs;
mod cenarios;
mod command;
mod dialogs;
#[cfg(test)]
mod e2e_tests;
pub(crate) mod edicao;
mod editing;
mod export_parts;
mod feature_ui;
mod flow;
mod help;
mod history;
mod icons;
mod interaction;
mod layout;
mod native;
mod object_ui;
mod panels;
mod persistence;
#[cfg(test)]
pub(crate) use persistence::{ler_projeto, serializar};
mod polar;
mod projections;
mod ribbon;
mod shapes;
mod snap;
mod state;
mod substates;
mod tasks;
pub(crate) mod tema;
mod tree;
mod views;

pub(crate) use cenarios::CENARIOS;
#[cfg(test)]
pub(crate) use cenarios::KICAD_EXEMPLO;
pub(crate) use command::COMANDOS;
pub(crate) use dialogs::DialogTarget;
pub(crate) use flow::tool_cursor;
pub(crate) use layout::{Layout, Pane, legend_color};
pub(crate) use native::run;
pub(crate) use ribbon::RibbonTab;
pub(crate) use state::{App, DragPayload, Project, Tab, Tool, View2D};
pub(crate) use views::{to_screen, to_world};

use crate::circuit;
use crate::cuts;
use crate::enclosure::{self, EncParams, Feature};
use crate::export;
use crate::export::ExportScope;
use crate::finish;
use crate::fritzing;
use crate::guides::Guides;
use crate::mold::{self, Component, MarkGroup, PlacedMold, view_point, view_rect, world_point};
use crate::picking;
use crate::ports::{self, PortKind};
use crate::primitives;
use crate::printcheck;
use crate::profile::Profile;
use crate::render;
use crate::sketch::{Corner, Geometry, Op, Shape, Sketches, ViewKind, is_convex, regular_polygon};
use crate::solid::{self, BuildOpts, Solid};
use eframe::egui::{
    self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind,
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::mpsc;

pub(crate) fn expand_path(p: &str) -> std::path::PathBuf {
    let p = p.trim();
    if let Some(rest) = p.strip_prefix("~/")
        && let Some(h) = std::env::var_os("HOME")
    {
        return std::path::PathBuf::from(h).join(rest);
    }
    std::path::PathBuf::from(p)
}

impl App {
    /// Textos um pouco maiores: as dicas pequenas eram difíceis de ler.
    fn setup_style(&mut self, ctx: &egui::Context) {
        if self.chrome.style_ready {
            return;
        }
        self.chrome.style_ready = true;
        ctx.global_style_mut(|s| {
            use egui::TextStyle::*;
            for (style, size) in [
                (Small, tema::TEXTO_MIN_PX),
                (Body, 14.0),
                (Button, 14.0),
                (Monospace, 13.0),
            ] {
                if let Some(f) = s.text_styles.get_mut(&style) {
                    f.size = size;
                }
            }
            // contraste: texto comum claro, texto fraco legível (4,5:1 no mínimo)
            s.visuals.widgets.noninteractive.fg_stroke.color = tema::TEXTO;
            s.visuals.weak_text_color = Some(tema::TEXTO_FRACO);
            s.spacing.item_spacing = egui::vec2(8.0, 5.0);
            s.spacing.button_padding = egui::vec2(8.0, 4.0);
        });
    }

    pub(crate) fn draw_ui(&mut self, ui: &mut egui::Ui) {
        self.setup_style(ui.ctx());
        self.poll_dialog();
        self.poll_tarefas(ui.ctx());
        let (agora, mouse_ocupado) = ui.input(|i| (i.time, i.pointer.any_down()));
        self.tick_autosave(agora, mouse_ocupado);
        self.janela_de_recuperacao(ui.ctx());
        // Arrastar um arquivo do sistema para a janela: .fzz importa o projeto
        // inteiro; .fzpz acrescenta a peça à biblioteca.
        let dropped = ui.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let path = f.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            match ext.as_str() {
                "fzz" => {
                    self.fz.proj = path.to_string_lossy().to_string();
                    self.import_fz_project();
                }
                "stl" | "obj" | "fcstd" => self.import_model(&path.to_string_lossy()),
                "kicad_pcb" => self.import_kicad_project(&path.to_string_lossy()),
                "fzpz" => {
                    self.fz.path = path.to_string_lossy().to_string();
                    self.import_fz_part_file();
                }
                _ => {}
            }
        }

        let help_was_open = self.chrome.show_help;
        let now = ui.input(|i| i.time);
        self.track_status(now);
        let digitado = self.command_input(ui);
        if !digitado && !ui.ctx().egui_wants_keyboard_input() {
            self.view_hotkeys(ui);
            let (del, undo, redo, enter, esc, save) = ui.input(|i| {
                let cmd = i.modifiers.command;
                (
                    i.key_pressed(egui::Key::Delete),
                    cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                    cmd && (i.key_pressed(egui::Key::Y)
                        || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    cmd && i.key_pressed(egui::Key::S),
                )
            });
            if undo {
                self.do_undo();
            } else if redo {
                self.do_redo();
            } else if del {
                self.delete_selected();
            }
            self.edit_hotkeys(ui, now);
            if enter {
                self.finish_poly();
            }
            if esc && !help_was_open {
                self.escape();
            }
            if save {
                self.save_project();
            }
        }

        // Em janelas estreitas (comum quando o gerenciador de janelas divide a
        // tela), o painel não pode engolir as quatro vistas.
        let screen_w = ui.available_width();
        let panel_default = (screen_w * 0.18).clamp(230.0, 270.0);
        let panel_max = (screen_w * 0.45).clamp(300.0, 640.0);
        self.sync_ribbon();
        egui::Panel::top("ribbon").show(ui, |ui| self.ribbon_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("painel_lateral")
            .default_size(panel_default)
            .min_size(200.0)
            .max_size(panel_max)
            .resizable(true)
            .show(ui, |ui| {
                // O conteúdo não pode empurrar o painel: ele tem a largura que o
                // usuário escolheu. Um filho solto não entra no tamanho mínimo do painel.
                let area = ui.available_rect_before_wrap();
                let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(area));
                filho.set_clip_rect(area.intersect(ui.clip_rect()));
                // o que não couber na largura rola na horizontal (em vez de cortar)
                let saida = egui::ScrollArea::horizontal()
                    .id_salt("painel_horizontal")
                    .auto_shrink([false, false])
                    .show(&mut filho, |ui| self.side_panel(ui));
                self.chrome.side_content_w = saida.content_size.x;
                self.chrome.side_avail_w = area.width();
                ui.allocate_rect(area, Sense::hover());
            });

        // O painel de formas só serve nas abas de desenho.
        if self.chrome.show_shapes && matches!(self.ribbon, RibbonTab::Sketch | RibbonTab::Features)
        {
            egui::Panel::right("formas")
                .default_size(230.0)
                .min_size(200.0)
                .max_size(320.0)
                .resizable(true)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.shapes_panel(ui));
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            // As barras de fluxo e de dica podem ficar mais largas que o painel
            // em janelas estreitas (texto sem quebra). O layout das vistas usa
            // a área original para não empurrar 3D/Lateral para fora da tela.
            let area = ui.available_rect_before_wrap();
            self.flow_bar(ui);
            self.view_bar(ui);
            self.tool_hint_bar(ui);
            let full = ui.available_rect_before_wrap().intersect(area);
            self.layout_area = full;
            self.dock_drop(ui, full);
            let rects = self.layout.rects(full);
            // Superior acima da Frontal (eixo X alinhado); Lateral à direita da Frontal
            for (pane, rect) in rects {
                match pane {
                    Pane::Flat(kind) => self.view2d(ui, kind, rect),
                    Pane::Iso => self.view3d(ui, rect),
                }
            }
            self.layout_dividers(ui, full);
            self.dock_overlay(ui, full);
        });

        self.dimension_box(ui.ctx());
        self.toast_overlay(ui.ctx(), now);
        self.help_window(ui.ctx());
        self.janela_de_confirmacao(ui.ctx());
        self.poll_index(ui.ctx());
        // Com o botão do mouse pressionado (arrastar componente, forma ou valor)
        // a caixa não é regerada a cada movimento: regerar e reconstruir o
        // sólido custa dezenas de milissegundos e travava o arrasto. Ela é
        // atualizada uma vez, quando o botão é solto.
        let holding = ui.input(|i| i.pointer.any_down());
        if self.enc_auto
            && !holding
            && self.enc_key != 0
            && !self.molds.is_empty()
            && self.enc_state_key() != self.enc_key
        {
            let part = self.enc_part;
            self.generate_enclosure(part, false);
        }
        if self.dirty {
            self.solid = solid::build_defined(&self.sk, BuildOpts::default());
            self.solid_version += 1;
            self.dirty = false;
            ui.ctx().request_repaint();
            if self.solid.is_none() && self.sk.views.iter().any(|v| !v.is_empty()) {
                self.status = if solid::constrained_axes(&self.sk).iter().any(|c| *c) {
                    "Falta desenhar outra vista (Frontal ou Lateral) para gerar o 3D.".into()
                } else {
                    "Sem sólido: desenhe ao menos uma forma 'Base'.".into()
                };
            }
        }
        let key = self.view3d.assembly_key;
        self.update_assembly();
        self.update_combined();
        if self.view3d.assembly_key != key {
            ui.ctx().request_repaint();
        }
        self.preview_window(ui.ctx());
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_ui(ui);
    }
}
