//! Edição direta nas vistas: alças de redimensionar, duplicar (Ctrl+D), mover
//! com as setas, menu de botão direito e duplo clique.

use super::*;
use crate::handles::{self, Handle};

/// Distância (px) em que uma alça é "pega" pelo mouse.
pub(crate) const HANDLE_PX: f32 = 7.0;

/// Passo de uma seta: o snap atual (ou 1 mm) e ×10 com Shift.
pub(crate) fn nudge_step(snap: f32, shift: bool) -> f32 {
    let base = if snap > 0.0 { snap } else { 1.0 };
    if shift { base * 10.0 } else { base }
}

/// Em até quantos segundos várias setas contam como um só passo de desfazer.
const NUDGE_GROUP_SECS: f64 = 0.8;

impl App {
    /// A forma pode ser redimensionada pelas alças? (simples, do usuário)
    pub(crate) fn can_handle(&self, k: ViewKind, i: usize) -> bool {
        self.sk.view(k).get(i).is_some_and(|s| {
            s.group == 0
                && (!s.auto || self.edit_auto == Some((k, i)))
                && !handles::handles(s).is_empty()
        })
    }

    /// Alça sob `p` (coordenadas do desenho) na forma selecionada desta vista.
    pub(crate) fn handle_at(&self, kind: ViewKind, p: Vec2, zoom: f32) -> Option<Handle> {
        let (k, i) = self.selected.filter(|(k, _)| *k == kind)?;
        if !self.can_handle(k, i) {
            return None;
        }
        handles::hit(&self.sk.view(k)[i], p, HANDLE_PX / zoom.max(0.001))
    }

    /// Seleciona o que está sob `p`: forma, linha de construção ou componente.
    pub(crate) fn select_at(&mut self, kind: ViewKind, p: Vec2, zoom: f32) {
        let shape = self.sk.view(kind).iter().rposition(|s| s.contains(p));
        let guide = if shape.is_none() {
            self.guide_hit(kind, p, 6.0 / zoom.max(0.001))
        } else {
            None
        };
        let mold = if shape.is_none() && guide.is_none() {
            self.molds.iter().rposition(|m| {
                m.visible && {
                    let (lo, hi) = m.body_box();
                    let (a, b) = view_rect(kind, lo, hi);
                    p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y
                }
            })
        } else {
            None
        };
        self.selected = shape.map(|i| (kind, i));
        self.sel_guide = guide.map(|g| (kind, g));
        self.sel_mold = mold;
    }

    /// Copia o recurso (a forma e as do mesmo grupo) `count` vezes, cada cópia
    /// deslocada mais um `delta` em unidades da vista.
    pub(crate) fn copy_group(&mut self, k: ViewKind, i: usize, delta: Vec2, count: u32) {
        self.push_undo();
        let group = self.group_shapes(k, i);
        for n in 1..=count {
            self.next_group += 1;
            let d = delta * n as f32;
            let world = match k {
                ViewKind::Top => Vec3::new(d.x, 0.0, -d.y),
                ViewKind::Front => Vec3::new(d.x, d.y, 0.0),
                ViewKind::Right => Vec3::new(0.0, d.y, -d.x),
            };
            for (view, _, original) in &group {
                let mut c = original.clone();
                c.translate(view_point(*view, world));
                c.span = c
                    .span
                    .map(|(a, b)| (a + world[view.depth_axis()], b + world[view.depth_axis()]));
                // uma forma solta continua solta; recursos ganham grupo novo
                c.group = if original.group == 0 {
                    0
                } else {
                    self.next_group
                };
                c.auto = false;
                self.sk.view_mut(*view).push(c);
            }
        }
        self.selected = Some((k, self.sk.view(k).len() - 1));
        self.sel_guide = None;
        self.sel_mold = None;
        self.dirty = true;
    }

    /// Ctrl+D: duplica a seleção um pouco ao lado e seleciona a cópia.
    pub(crate) fn duplicate_selected(&mut self) {
        let off = nudge_step(self.snap, false).max(5.0);
        if let Some((k, i)) = self.selected.filter(|(k, i)| *i < self.sk.view(*k).len()) {
            self.copy_group(k, i, Vec2::new(off, -off), 1);
            self.status = "Cópia criada ao lado. Ctrl+Z desfaz.".into();
        } else if self.sel_mold.is_none() && self.duplicate_objects() {
        } else if let Some(mi) = self.sel_mold.filter(|i| *i < self.molds.len()) {
            self.push_undo();
            let mut m = self.molds[mi].clone();
            m.pos += Vec3::new(off, 0.0, off);
            // a cópia não participa das redes elétricas do original
            m.instance = String::new();
            m.comp.name = format!("{} (cópia)", self.molds[mi].comp.name);
            self.molds.push(m);
            self.sel_mold = Some(self.molds.len() - 1);
            self.status = "Componente duplicado. Ctrl+Z desfaz.".into();
        } else if let Some((gk, gi)) = self.sel_guide {
            if let Some((a, b)) = self.guides.view(gk).get(gi).copied() {
                self.push_undo();
                self.guides
                    .view_mut(gk)
                    .push((a + Vec2::splat(off), b + Vec2::splat(off)));
                self.sel_guide = Some((gk, self.guides.view(gk).len() - 1));
                self.status = "Linha de construção duplicada.".into();
            }
        } else {
            self.status = "Selecione algo para duplicar.".into();
        }
    }

    /// Move a seleção `(dx, dy)` unidades de tela (dy positivo = para cima).
    /// Várias setas seguidas viram um só passo de desfazer.
    pub(crate) fn nudge_selected(&mut self, dx: f32, dy: f32, now: f64) {
        let nothing = self.selected.is_none()
            && self.sel_mold.is_none()
            && self.sel_guide.is_none()
            && self.obj.selected.is_empty();
        if nothing || (dx == 0.0 && dy == 0.0) {
            return;
        }
        if now - self.chrome.nudge_since > NUDGE_GROUP_SECS {
            self.push_undo();
        }
        self.chrome.nudge_since = now;
        if let Some((k, i)) = self.selected.filter(|(k, i)| *i < self.sk.view(*k).len()) {
            let d = Vec2::new(dx, dy);
            let world = match k {
                ViewKind::Top => Vec3::new(d.x, 0.0, -d.y),
                ViewKind::Front => Vec3::new(d.x, d.y, 0.0),
                ViewKind::Right => Vec3::new(0.0, d.y, -d.x),
            };
            let items = self.group_shapes(k, i);
            self.move_shapes(&items, world);
        } else if self.sel_mold.is_none() && !self.obj.selected.is_empty() {
            self.move_objects(Vec3::new(dx, 0.0, -dy));
        } else if let Some(mi) = self.sel_mold.filter(|i| *i < self.molds.len()) {
            // visto de cima: direita = +x, para cima = -z
            self.molds[mi].pos += Vec3::new(dx, 0.0, -dy);
        } else if let Some((gk, gi)) = self.sel_guide {
            if let Some(g) = self.guides.view_mut(gk).get_mut(gi) {
                g.0 += Vec2::new(dx, dy);
                g.1 += Vec2::new(dx, dy);
            }
            self.dirty = true;
        }
    }

    /// Ctrl+D e setas (com Shift para passos grandes).
    pub(crate) fn edit_hotkeys(&mut self, ui: &egui::Ui, now: f64) {
        let (dup, left, right, up, down, shift) = ui.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::D),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.modifiers.shift,
            )
        });
        if dup {
            self.duplicate_selected();
        }
        let step = nudge_step(self.snap, shift);
        let dx = step * (right as i32 - left as i32) as f32;
        let dy = step * (up as i32 - down as i32) as f32;
        self.nudge_selected(dx, dy, now);
    }

    /// Menu de botão direito sobre uma vista 2D.
    pub(crate) fn view_context_menu(&mut self, ui: &mut egui::Ui) {
        if let Some((k, i)) = self.selected.filter(|(k, i)| *i < self.sk.view(*k).len()) {
            let grouped = self.sk.view(k)[i].group != 0 && self.group_shapes(k, i).len() > 1;
            ui.label(egui::RichText::new(tree::describe(&self.sk.view(k)[i])).strong());
            ui.separator();
            if ui.button("Duplicar    Ctrl+D").clicked() {
                self.duplicate_selected();
                ui.close();
            }
            if ui
                .add_enabled(!grouped, egui::Button::new("Girar 90°    R"))
                .clicked()
            {
                self.rotate_selected();
                ui.close();
            }
            if ui.button("Propriedades").clicked() {
                self.select_ribbon_tab(RibbonTab::Sketch);
                ui.close();
            }
            ui.separator();
            if ui.button("Excluir    Del").clicked() {
                self.delete_selected();
                ui.close();
            }
        } else if let Some(mi) = self.sel_mold.filter(|i| *i < self.molds.len()) {
            ui.label(egui::RichText::new(self.molds[mi].comp.name.clone()).strong());
            ui.separator();
            if ui.button("Propriedades do componente").clicked() {
                self.tab = Tab::Molds;
                ui.close();
            }
            if ui.button("Duplicar    Ctrl+D").clicked() {
                self.duplicate_selected();
                ui.close();
            }
            if ui.button("Moldar a caixa só em volta deste").clicked() {
                self.box_around_only(mi);
                ui.close();
            }
            let mut visible = self.molds[mi].visible;
            if ui.checkbox(&mut visible, "Visível").changed() {
                self.molds[mi].visible = visible;
                ui.close();
            }
        } else if self.sel_guide.is_some() {
            if ui.button("Duplicar    Ctrl+D").clicked() {
                self.duplicate_selected();
                ui.close();
            }
            if ui.button("Excluir    Del").clicked() {
                self.delete_selected();
                ui.close();
            }
        } else {
            ui.label("Nada sob o mouse");
            ui.separator();
            if ui.button("Enquadrar tudo").clicked() {
                self.focus_content();
                ui.close();
            }
        }
    }
}

/// Cursor de redimensionar para cada alça.
pub(crate) fn handle_cursor(h: Handle) -> egui::CursorIcon {
    match h {
        Handle::RectCorner(0) | Handle::RectCorner(2) => egui::CursorIcon::ResizeNeSw,
        Handle::RectCorner(_) => egui::CursorIcon::ResizeNwSe,
        h if h.is_horizontal_edge() => egui::CursorIcon::ResizeHorizontal,
        h if h.is_vertical_edge() => egui::CursorIcon::ResizeVertical,
        Handle::SlotLength(_) | Handle::Radius(_) | Handle::SlotWidth(_) => {
            egui::CursorIcon::Crosshair
        }
        _ => egui::CursorIcon::Crosshair,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passo_da_seta_segue_o_snap_e_shift_multiplica() {
        assert_eq!(nudge_step(2.0, false), 2.0);
        assert_eq!(nudge_step(2.0, true), 20.0);
        assert_eq!(nudge_step(0.0, false), 1.0, "sem snap, 1 mm");
        assert_eq!(nudge_step(0.0, true), 10.0);
    }
}
