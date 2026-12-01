//! Disposição das quatro vistas: ordem, foco numa só vista e divisórias.

use super::{App, ViewKind};
use eframe::egui::{self, Rect, Sense, vec2};

/// Uma das quatro vistas da área central.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pane {
    Flat(ViewKind),
    Iso,
}

impl Pane {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Pane::Flat(ViewKind::Top) => "Superior",
            Pane::Flat(ViewKind::Front) => "Frontal",
            Pane::Flat(ViewKind::Right) => "Lateral",
            Pane::Iso => "3D",
        }
    }
}

pub(crate) const PANES: [Pane; 4] = [
    Pane::Flat(ViewKind::Top),
    Pane::Iso,
    Pane::Flat(ViewKind::Front),
    Pane::Flat(ViewKind::Right),
];

/// Estado de layout (somente interface; não entra no projeto salvo).
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    /// Vista de cada posição: 0 sup. esq., 1 sup. dir., 2 inf. esq., 3 inf. dir.
    pub(crate) order: [Pane; 4],
    /// Quando definido, só essa vista ocupa a área.
    pub(crate) focus: Option<Pane>,
    /// Fração da largura/altura ocupada pela primeira coluna/linha.
    pub(crate) split: (f32, f32),
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            order: PANES,
            focus: None,
            split: (0.5, 0.5),
        }
    }
}

const GAP: f32 = 3.0;
const SPLIT_MIN: f32 = 0.2;
const SPLIT_MAX: f32 = 0.8;

impl Layout {
    /// Troca as posições de duas vistas.
    pub(crate) fn swap(&mut self, a: Pane, b: Pane) {
        let (Some(i), Some(j)) = (self.slot(a), self.slot(b)) else {
            return;
        };
        self.order.swap(i, j);
    }

    pub(crate) fn slot(&self, p: Pane) -> Option<usize> {
        self.order.iter().position(|x| *x == p)
    }

    /// Alterna o foco: clicar de novo na vista em foco volta à grade.
    pub(crate) fn toggle_focus(&mut self, p: Pane) {
        self.focus = if self.focus == Some(p) { None } else { Some(p) };
    }

    pub(crate) fn set_split(&mut self, x: f32, y: f32) {
        self.split = (x.clamp(SPLIT_MIN, SPLIT_MAX), y.clamp(SPLIT_MIN, SPLIT_MAX));
    }

    /// Retângulo de cada vista visível dentro de `full`.
    pub(crate) fn rects(&self, full: Rect) -> Vec<(Pane, Rect)> {
        if let Some(p) = self.focus {
            return vec![(p, full)];
        }
        let w0 = (full.width() - GAP) * self.split.0;
        let w1 = full.width() - GAP - w0;
        let h0 = (full.height() - GAP) * self.split.1;
        let h1 = full.height() - GAP - h0;
        let xs = [full.min.x, full.min.x + w0 + GAP];
        let ys = [full.min.y, full.min.y + h0 + GAP];
        let ws = [w0, w1];
        let hs = [h0, h1];
        (0..4)
            .map(|i| {
                let (c, r) = (i % 2, i / 2);
                let min = eframe::egui::pos2(xs[c], ys[r]);
                (self.order[i], Rect::from_min_size(min, vec2(ws[c], hs[r])))
            })
            .collect()
    }

    /// Posição das divisórias (x da vertical, y da horizontal) para arrasto.
    pub(crate) fn dividers(&self, full: Rect) -> (f32, f32) {
        (
            full.min.x + (full.width() - GAP) * self.split.0 + GAP / 2.0,
            full.min.y + (full.height() - GAP) * self.split.1 + GAP / 2.0,
        )
    }

    /// Converte posições do ponteiro em frações de divisória.
    pub(crate) fn split_from_pointer(&mut self, full: Rect, x: Option<f32>, y: Option<f32>) {
        let (mut sx, mut sy) = self.split;
        if let Some(x) = x {
            sx = (x - full.min.x) / (full.width() - GAP).max(1.0);
        }
        if let Some(y) = y {
            sy = (y - full.min.y) / (full.height() - GAP).max(1.0);
        }
        self.set_split(sx, sy);
    }
}

impl App {
    /// Barra de vistas: clique foca/volta à grade; arraste um botão sobre outro
    /// para trocar as posições.
    pub(crate) fn view_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.small("Vistas:");
            for pane in PANES {
                let focused = self.layout.focus == Some(pane);
                let key = PANES.iter().position(|p| *p == pane).map_or(0, |i| i + 1);
                let r = ui
                    .add(
                        egui::Button::new(pane.name())
                            .selected(focused)
                            .sense(Sense::click_and_drag()),
                    )
                    .on_hover_text(format!(
                        "Clique: ver só esta vista (tecla {key}). Arraste sobre outra para trocar de lugar."
                    ));
                if r.clicked() {
                    self.layout.toggle_focus(pane);
                }
                r.dnd_set_drag_payload(pane);
                if let Some(from) = r.dnd_release_payload::<Pane>() {
                    self.layout.swap(*from, pane);
                }
            }
            if ui
                .add_enabled(self.layout.focus.is_some(), egui::Button::new("Grade"))
                .on_hover_text("Mostrar as quatro vistas (tecla 0)")
                .clicked()
            {
                self.layout.focus = None;
            }
        });
    }

    /// Teclas 1–4 focam uma vista; 0 volta à grade.
    pub(crate) fn view_hotkeys(&mut self, ui: &egui::Ui) {
        let keys = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
        ];
        let (pressed, zero) = ui.input(|i| {
            if i.modifiers.any() {
                return (None, false);
            }
            (
                keys.iter().position(|k| i.key_pressed(*k)),
                i.key_pressed(egui::Key::Num0),
            )
        });
        if let Some(i) = pressed {
            self.layout.toggle_focus(PANES[i]);
        } else if zero {
            self.layout.focus = None;
        }
    }

    /// Divisórias arrastáveis entre as vistas (só na grade).
    pub(crate) fn layout_dividers(&mut self, ui: &mut egui::Ui, full: Rect) {
        if self.layout.focus.is_some() {
            return;
        }
        let (dx, dy) = self.layout.dividers(full);
        let vert =
            Rect::from_center_size(egui::pos2(dx, full.center().y), vec2(6.0, full.height()));
        let horz = Rect::from_center_size(egui::pos2(full.center().x, dy), vec2(full.width(), 6.0));
        let rv = ui
            .interact(vert, ui.scope_id().with("div_v"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let rh = ui
            .interact(horz, ui.scope_id().with("div_h"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let x = rv.dragged().then(|| pointer.map(|p| p.x)).flatten();
        let y = rh.dragged().then(|| pointer.map(|p| p.y)).flatten();
        if x.is_some() || y.is_some() {
            self.layout.split_from_pointer(full, x, y);
        }
        if rv.double_clicked() || rh.double_clicked() {
            self.layout.set_split(0.5, 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;

    fn full() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(803.0, 603.0))
    }

    #[test]
    fn grade_padrao_tem_quatro_vistas_sem_sobreposicao() {
        let l = Layout::default();
        let r = l.rects(full());
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].0, Pane::Flat(ViewKind::Top));
        assert_eq!(r[1].0, Pane::Iso);
        for i in 0..4 {
            for j in i + 1..4 {
                assert!(!r[i].1.intersects(r[j].1), "{i} x {j}");
            }
        }
    }

    #[test]
    fn foco_ocupa_tudo_e_alterna() {
        let mut l = Layout::default();
        l.toggle_focus(Pane::Iso);
        let r = l.rects(full());
        assert_eq!(r, vec![(Pane::Iso, full())]);
        l.toggle_focus(Pane::Iso);
        assert_eq!(l.rects(full()).len(), 4);
    }

    #[test]
    fn trocar_muda_posicoes() {
        let mut l = Layout::default();
        l.swap(Pane::Iso, Pane::Flat(ViewKind::Front));
        assert_eq!(l.order[1], Pane::Flat(ViewKind::Front));
        assert_eq!(l.order[2], Pane::Iso);
    }

    #[test]
    fn divisoria_respeita_limites() {
        let mut l = Layout::default();
        l.split_from_pointer(full(), Some(0.0), Some(10_000.0));
        assert_eq!(l.split, (0.2, 0.8));
        l.set_split(0.5, 0.5);
        let (dx, dy) = l.dividers(full());
        l.split_from_pointer(full(), Some(dx), Some(dy));
        assert!((l.split.0 - 0.5).abs() < 0.01 && (l.split.1 - 0.5).abs() < 0.01);
    }
}
