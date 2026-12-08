//! Disposição das vistas como painéis acopláveis: árvore de divisões, foco
//! numa só vista, ocultar/mostrar e encaixe arrastando para as bordas.

use super::{App, ViewKind};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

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

impl Pane {
    /// Ordem das teclas 1–4 e dos botões da barra de vistas.
    #[cfg(test)]
    pub(crate) const ALL_ORDER: [Pane; 4] = PANES;
}

pub(crate) const PANES: [Pane; 4] = [
    Pane::Flat(ViewKind::Top),
    Pane::Iso,
    Pane::Flat(ViewKind::Front),
    Pane::Flat(ViewKind::Right),
];

/// Onde soltar uma vista sobre outra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DockZone {
    Left,
    Right,
    Top,
    Bottom,
    /// Troca de lugar com a vista alvo.
    Center,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(Pane),
    Split {
        /// Filhos lado a lado (divisória vertical) ou empilhados.
        side_by_side: bool,
        /// Fração ocupada pelo primeiro filho.
        frac: f32,
        a: Box<Node>,
        b: Box<Node>,
    },
}

const GAP: f32 = 3.0;
const FRAC_MIN: f32 = 0.15;
const FRAC_MAX: f32 = 0.85;

fn split(side_by_side: bool, a: Node, b: Node) -> Node {
    Node::Split {
        side_by_side,
        frac: 0.5,
        a: Box::new(a),
        b: Box::new(b),
    }
}

fn grid_tree() -> Node {
    split(
        false,
        split(
            true,
            Node::Leaf(Pane::Flat(ViewKind::Top)),
            Node::Leaf(Pane::Iso),
        ),
        split(
            true,
            Node::Leaf(Pane::Flat(ViewKind::Front)),
            Node::Leaf(Pane::Flat(ViewKind::Right)),
        ),
    )
}

impl Node {
    fn contains(&self, p: Pane) -> bool {
        match self {
            Node::Leaf(x) => *x == p,
            Node::Split { a, b, .. } => a.contains(p) || b.contains(p),
        }
    }

    fn leaves(&self, out: &mut Vec<Pane>) {
        match self {
            Node::Leaf(x) => out.push(*x),
            Node::Split { a, b, .. } => {
                a.leaves(out);
                b.leaves(out);
            }
        }
    }

    /// Remove a folha; devolve o que sobra (None se a árvore ficaria vazia).
    fn remove(self, p: Pane) -> Option<Node> {
        match self {
            Node::Leaf(x) => (x != p).then_some(Node::Leaf(x)),
            Node::Split {
                side_by_side,
                frac,
                a,
                b,
            } => match (a.remove(p), b.remove(p)) {
                (Some(a), Some(b)) => Some(Node::Split {
                    side_by_side,
                    frac,
                    a: Box::new(a),
                    b: Box::new(b),
                }),
                (one, other) => one.or(other),
            },
        }
    }

    /// Troca a folha `target` por uma divisão contendo `src`.
    fn insert(self, src: Pane, target: Pane, zone: DockZone) -> Node {
        match self {
            Node::Leaf(x) if x == target => {
                let (side, src_first) = match zone {
                    DockZone::Left => (true, true),
                    DockZone::Right => (true, false),
                    DockZone::Top => (false, true),
                    DockZone::Bottom | DockZone::Center => (false, false),
                };
                let (s, t) = (Node::Leaf(src), Node::Leaf(x));
                if src_first {
                    split(side, s, t)
                } else {
                    split(side, t, s)
                }
            }
            Node::Leaf(x) => Node::Leaf(x),
            Node::Split {
                side_by_side,
                frac,
                a,
                b,
            } => Node::Split {
                side_by_side,
                frac,
                a: Box::new(a.insert(src, target, zone)),
                b: Box::new(b.insert(src, target, zone)),
            },
        }
    }

    fn swap(&mut self, x: Pane, y: Pane) {
        match self {
            Node::Leaf(p) => {
                if *p == x {
                    *p = y;
                } else if *p == y {
                    *p = x;
                }
            }
            Node::Split { a, b, .. } => {
                a.swap(x, y);
                b.swap(x, y);
            }
        }
    }

    fn rects(&self, r: Rect, out: &mut Vec<(Pane, Rect)>) {
        match self {
            Node::Leaf(p) => out.push((*p, r)),
            Node::Split {
                side_by_side,
                frac,
                a,
                b,
            } => {
                let (ra, rb) = halves(r, *side_by_side, *frac);
                a.rects(ra, out);
                b.rects(rb, out);
            }
        }
    }

    fn dividers(&self, r: Rect, path: &mut Vec<bool>, out: &mut Vec<Divider>) {
        if let Node::Split {
            side_by_side,
            frac,
            a,
            b,
        } = self
        {
            let (ra, rb) = halves(r, *side_by_side, *frac);
            let band = if *side_by_side {
                Rect::from_center_size(
                    pos2(ra.max.x + GAP / 2.0, r.center().y),
                    vec2(8.0, r.height()),
                )
            } else {
                Rect::from_center_size(
                    pos2(r.center().x, ra.max.y + GAP / 2.0),
                    vec2(r.width(), 8.0),
                )
            };
            out.push(Divider {
                path: path.clone(),
                area: r,
                band,
                side_by_side: *side_by_side,
            });
            path.push(false);
            a.dividers(ra, path, out);
            path.pop();
            path.push(true);
            b.dividers(rb, path, out);
            path.pop();
        }
    }

    fn frac_at(&mut self, path: &[bool]) -> Option<&mut f32> {
        match (self, path.split_first()) {
            (Node::Split { frac, .. }, None) => Some(frac),
            (Node::Split { a, b, .. }, Some((second, rest))) => {
                if *second { b } else { a }.frac_at(rest)
            }
            _ => None,
        }
    }
}

fn halves(r: Rect, side_by_side: bool, frac: f32) -> (Rect, Rect) {
    if side_by_side {
        let w0 = (r.width() - GAP) * frac;
        (
            Rect::from_min_size(r.min, vec2(w0, r.height())),
            Rect::from_min_max(pos2(r.min.x + w0 + GAP, r.min.y), r.max),
        )
    } else {
        let h0 = (r.height() - GAP) * frac;
        (
            Rect::from_min_size(r.min, vec2(r.width(), h0)),
            Rect::from_min_max(pos2(r.min.x, r.min.y + h0 + GAP), r.max),
        )
    }
}

/// Divisória arrastável entre dois painéis.
#[derive(Clone, Debug)]
pub(crate) struct Divider {
    path: Vec<bool>,
    /// Retângulo da divisão que ela separa.
    area: Rect,
    pub(crate) band: Rect,
    side_by_side: bool,
}

impl Divider {
    /// Posição da linha (x se for vertical, y se for horizontal).
    fn coord(&self) -> f32 {
        if self.side_by_side {
            self.band.center().x
        } else {
            self.band.center().y
        }
    }
}

/// Divisórias que formam a mesma linha reta que `ds[i]` (inclui a própria).
/// Mexer em uma delas leva as outras junto, como numa grade de janelas.
pub(crate) fn collinear(ds: &[Divider], i: usize) -> Vec<usize> {
    (0..ds.len())
        .filter(|&j| {
            j == i
                || (ds[j].side_by_side == ds[i].side_by_side
                    && (ds[j].coord() - ds[i].coord()).abs() < 2.0)
        })
        .collect()
}

/// Cruzamento entre uma divisória horizontal e uma vertical: arrastar move as duas.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Junction {
    pub(crate) pos: egui::Pos2,
    pub(crate) h: usize,
    pub(crate) v: usize,
}

pub(crate) fn junctions(ds: &[Divider]) -> Vec<Junction> {
    let mut out: Vec<Junction> = vec![];
    for (h, dh) in ds.iter().enumerate().filter(|(_, d)| !d.side_by_side) {
        for (v, dv) in ds.iter().enumerate().filter(|(_, d)| d.side_by_side) {
            let (hc, vc) = (dh.coord(), dv.coord());
            let toca_h = vc >= dh.area.min.x - 1.0 && vc <= dh.area.max.x + 1.0;
            let toca_v =
                (dv.area.min.y - hc).abs() <= GAP + 1.0 || (dv.area.max.y - hc).abs() <= GAP + 1.0;
            let pos = pos2(vc, hc);
            if toca_h && toca_v && !out.iter().any(|j| j.pos.distance(pos) < 3.0) {
                out.push(Junction { pos, h, v });
            }
        }
    }
    out
}

/// Zona de encaixe sob o ponteiro dentro de `r`.
pub(crate) fn zone_at(r: Rect, p: egui::Pos2) -> DockZone {
    let t = (
        (p.x - r.min.x) / r.width().max(1.0),
        (p.y - r.min.y) / r.height().max(1.0),
    );
    if (0.3..=0.7).contains(&t.0) && (0.3..=0.7).contains(&t.1) {
        return DockZone::Center;
    }
    let d = [t.0, 1.0 - t.0, t.1, 1.0 - t.1];
    let (i, _) = d
        .iter()
        .enumerate()
        .min_by(|x, y| x.1.total_cmp(y.1))
        .unwrap();
    [
        DockZone::Left,
        DockZone::Right,
        DockZone::Top,
        DockZone::Bottom,
    ][i]
}

/// Região que a zona ocupa (para realçar durante o arrasto).
pub(crate) fn zone_rect(r: Rect, z: DockZone) -> Rect {
    match z {
        DockZone::Center => r.shrink2(vec2(r.width() * 0.3, r.height() * 0.3)),
        DockZone::Left => Rect::from_min_size(r.min, vec2(r.width() / 2.0, r.height())),
        DockZone::Right => Rect::from_min_max(pos2(r.center().x, r.min.y), r.max),
        DockZone::Top => Rect::from_min_size(r.min, vec2(r.width(), r.height() / 2.0)),
        DockZone::Bottom => Rect::from_min_max(pos2(r.min.x, r.center().y), r.max),
    }
}

/// Estado de layout (somente interface; não entra no projeto salvo).
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    root: Node,
    /// Quando definido, só essa vista ocupa a área.
    pub(crate) focus: Option<Pane>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            root: grid_tree(),
            focus: None,
        }
    }
}

impl Layout {
    pub(crate) fn visible(&self, p: Pane) -> bool {
        self.root.contains(p)
    }

    /// Vistas visíveis, na ordem da árvore.
    pub(crate) fn panes(&self) -> Vec<Pane> {
        let mut v = vec![];
        self.root.leaves(&mut v);
        v
    }

    /// Alterna o foco: clicar de novo na vista em foco volta ao layout.
    pub(crate) fn toggle_focus(&mut self, p: Pane) {
        if !self.visible(p) {
            self.show(p);
        }
        self.focus = if self.focus == Some(p) { None } else { Some(p) };
    }

    /// Troca as posições de duas vistas visíveis.
    pub(crate) fn swap(&mut self, a: Pane, b: Pane) {
        if self.visible(a) && self.visible(b) {
            self.root.swap(a, b);
        }
    }

    /// Encaixa `src` junto de `target`; o centro troca as duas de lugar.
    pub(crate) fn dock(&mut self, src: Pane, target: Pane, zone: DockZone) {
        if src == target || !self.visible(target) {
            return;
        }
        if zone == DockZone::Center && self.visible(src) {
            self.swap(src, target);
            return;
        }
        let root = std::mem::replace(&mut self.root, Node::Leaf(target));
        let root = root.remove(src).unwrap_or(Node::Leaf(target));
        self.root = root.insert(src, target, zone);
        self.focus = None;
    }

    /// Oculta uma vista (sempre fica ao menos uma).
    pub(crate) fn hide(&mut self, p: Pane) {
        if self.panes().len() <= 1 || !self.visible(p) {
            return;
        }
        if let Some(root) = self.root.clone().remove(p) {
            self.root = root;
        }
        if self.focus == Some(p) {
            self.focus = None;
        }
    }

    /// Traz de volta uma vista oculta, dividindo a maior área.
    pub(crate) fn show(&mut self, p: Pane) {
        if self.visible(p) {
            return;
        }
        let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let target = self
            .rects(full)
            .into_iter()
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(t, r)| {
                (
                    t,
                    if r.width() >= r.height() {
                        DockZone::Right
                    } else {
                        DockZone::Bottom
                    },
                )
            });
        if let Some((t, z)) = target {
            self.root = self.root.clone().insert(p, t, z);
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Layout::default();
    }

    /// Todas as vistas em linha, ou uma grande com as outras empilhadas.
    pub(crate) fn preset_columns(&mut self) {
        let [t, i, f, r] = PANES.map(Node::Leaf);
        self.root = split(true, t, split(true, i, split(true, f, r)));
        self.focus = None;
    }

    pub(crate) fn preset_main_3d(&mut self) {
        let [t, i, f, r] = PANES.map(Node::Leaf);
        let mut root = split(true, i, split(false, t, split(false, f, r)));
        if let Node::Split { frac, .. } = &mut root {
            *frac = 0.6;
        }
        self.root = root;
        self.focus = None;
    }

    /// Retângulo de cada vista visível dentro de `full`.
    pub(crate) fn rects(&self, full: Rect) -> Vec<(Pane, Rect)> {
        if let Some(p) = self.focus.filter(|p| self.visible(*p)) {
            return vec![(p, full)];
        }
        let mut out = vec![];
        self.root.rects(full, &mut out);
        out
    }

    pub(crate) fn dividers(&self, full: Rect) -> Vec<Divider> {
        if self.focus.is_some() {
            return vec![];
        }
        let mut out = vec![];
        self.root.dividers(full, &mut Vec::new(), &mut out);
        out
    }

    /// Move a divisória para o ponteiro (em coordenadas da tela).
    pub(crate) fn drag_divider(&mut self, d: &Divider, pointer: egui::Pos2) {
        let (pos, min, len) = if d.side_by_side {
            (pointer.x, d.area.min.x, d.area.width())
        } else {
            (pointer.y, d.area.min.y, d.area.height())
        };
        if let Some(f) = self.root.frac_at(&d.path) {
            *f = ((pos - min) / (len - GAP).max(1.0)).clamp(FRAC_MIN, FRAC_MAX);
        }
    }

    /// Move várias divisórias de uma vez para o ponteiro.
    pub(crate) fn drag_group(&mut self, ds: &[Divider], idx: &[usize], pointer: egui::Pos2) {
        for &i in idx {
            self.drag_divider(&ds[i], pointer);
        }
    }

    pub(crate) fn reset_divider(&mut self, d: &Divider) {
        if let Some(f) = self.root.frac_at(&d.path) {
            *f = 0.5;
        }
    }
}

/// Cores usadas nas vistas 2D e o que cada uma significa.
pub(crate) const LEGEND: [(&str, [u8; 3]); 9] = [
    ("Base extrudada (volume da peça)", [80, 150, 255]),
    ("Saliência extrudada (une)", [90, 210, 120]),
    ("Corte extrudado (furo)", [255, 90, 90]),
    ("Forma selecionada ou sob o mouse", [255, 220, 0]),
    ("Componente (molde de referência)", [110, 160, 110]),
    ("Conector ou furo de fixação", [255, 170, 60]),
    ("Pino do componente", [230, 200, 90]),
    ("Linha de construção", [120, 200, 220]),
    ("Projeção de outra vista", [92, 118, 170]),
];

/// Cor da legenda pelo índice em `LEGEND`.
pub(crate) fn legend_color(i: usize) -> Color32 {
    let [r, g, b] = LEGEND[i].1;
    Color32::from_rgb(r, g, b)
}

fn legend(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Cores das vistas").strong());
    for (name, [r, g, b]) in LEGEND {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 12.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, 2.0, Color32::from_rgb(r, g, b));
            ui.label(name);
        });
    }
    ui.small("Rótulos de profundidade (cego/une) aparecem na forma selecionada ou sob o mouse.");
}

impl App {
    /// Barra de vistas: clique foca; arraste um botão para uma vista para
    /// encaixá-la; ✕ oculta; botão oculto traz a vista de volta.
    pub(crate) fn view_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.small("Vistas:");
            for (i, pane) in PANES.into_iter().enumerate() {
                let shown = self.layout.visible(pane);
                let focused = self.layout.focus == Some(pane);
                let label = if shown {
                    egui::RichText::new(pane.name())
                } else {
                    egui::RichText::new(pane.name()).weak()
                };
                let r = ui
                    .add(egui::Button::new(label).selected(focused).sense(Sense::click_and_drag()))
                    .on_hover_text(format!(
                        "Clique: ver só esta vista (tecla {}). Arraste para a borda de outra vista para encaixar; no centro, troca de lugar.",
                        i + 1
                    ));
                if r.clicked() {
                    if shown {
                        self.layout.toggle_focus(pane);
                    } else {
                        self.layout.show(pane);
                    }
                }
                r.dnd_set_drag_payload(pane);
                if let Some(from) = r.dnd_release_payload::<Pane>() {
                    self.layout.dock(*from, pane, DockZone::Center);
                }
            }
            ui.menu_button("Layout", |ui| {
                if ui.button("Grade 2×2").clicked() {
                    self.layout.reset();
                    ui.close();
                }
                if ui.button("Em colunas").clicked() {
                    self.layout.preset_columns();
                    ui.close();
                }
                if ui.button("3D grande").clicked() {
                    self.layout.preset_main_3d();
                    ui.close();
                }
                ui.separator();
                ui.label("Vistas visíveis");
                for pane in PANES {
                    let mut vis = self.layout.visible(pane);
                    let only = vis && self.layout.panes().len() <= 1;
                    if ui
                        .add_enabled(!only, egui::Checkbox::new(&mut vis, pane.name()))
                        .changed()
                    {
                        if vis {
                            self.layout.show(pane);
                        } else {
                            self.layout.hide(pane);
                        }
                    }
                }
            });
            ui.menu_button("Perspectiva", |ui| {
                ui.small("Câmera da vista 3D (uma por vez).");
                for p in crate::render::Perspectiva::TODAS {
                    let atual = self.view3d.perspectiva == Some(p);
                    if ui.selectable_label(atual, p.nome()).clicked() {
                        self.view3d.usar_perspectiva(p);
                        if !self.layout.visible(Pane::Iso) {
                            self.layout.show(Pane::Iso);
                        }
                        ui.close();
                    }
                }
            });
            ui.menu_button("Legenda", legend);
            if ui
                .add_enabled(self.layout.focus.is_some(), egui::Button::new("Todas"))
                .on_hover_text("Mostrar todas as vistas visíveis (tecla 0)")
                .clicked()
            {
                self.layout.focus = None;
            }
        });
    }

    /// Teclas 1–4 focam uma vista; 0 volta ao layout.
    pub(crate) fn view_hotkeys(&mut self, ui: &egui::Ui) {
        let (f1, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::F1),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if f1 {
            self.chrome.show_help = !self.chrome.show_help;
        } else if esc && self.chrome.show_help {
            self.chrome.show_help = false;
        }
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

    /// Divisórias arrastáveis entre as vistas, no estilo de janelas em
    /// mosaico: uma divisória leva junto as que estão na mesma linha, o
    /// quadradinho do cruzamento move as duas direções de uma vez, e Alt
    /// move só a divisória sob o mouse. Duplo clique volta ao meio.
    pub(crate) fn layout_dividers(&mut self, ui: &mut egui::Ui, full: Rect) {
        let ds = self.layout.dividers(full);
        let alt = ui.input(|i| i.modifiers.alt);
        let accent = Color32::from_rgb(80, 160, 255);
        let mut realce: Vec<Rect> = vec![];
        for (i, d) in ds.iter().enumerate() {
            let r = ui
                .interact(d.band, ui.scope_id().with(("div", i)), Sense::click_and_drag())
                .on_hover_cursor(if d.side_by_side {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                })
                .on_hover_text("Arraste: move esta linha e as alinhadas com ela. Alt: só esta. Botão direito ou duplo clique: volta ao padrão.");
            let grupo = if alt { vec![i] } else { collinear(&ds, i) };
            if r.dragged()
                && let Some(p) = ui.input(|i| i.pointer.interact_pos())
            {
                self.layout.drag_group(&ds, &grupo, p);
            }
            if r.double_clicked() || r.secondary_clicked() {
                for &k in &grupo {
                    self.layout.reset_divider(&ds[k]);
                }
            }
            if r.hovered() || r.dragged() {
                realce.extend(grupo.iter().map(|&k| ds[k].band));
            }
        }
        // cruzamentos: por cima das divisórias, movem as duas direções
        for (n, j) in junctions(&ds).into_iter().enumerate() {
            let area = Rect::from_center_size(j.pos, vec2(16.0, 16.0));
            let r = ui
                .interact(area, ui.scope_id().with(("junc", n)), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::Move)
                .on_hover_text(
                    "Arraste: redimensiona todas as vistas ao redor. Botão direito ou duplo clique: volta ao padrão.",
                );
            let (gh, gv) = (collinear(&ds, j.h), collinear(&ds, j.v));
            if r.dragged()
                && let Some(p) = ui.input(|i| i.pointer.interact_pos())
            {
                self.layout.drag_group(&ds, &gh, p);
                self.layout.drag_group(&ds, &gv, p);
            }
            if r.double_clicked() || r.secondary_clicked() {
                for &k in gh.iter().chain(gv.iter()) {
                    self.layout.reset_divider(&ds[k]);
                }
            }
            if r.hovered() || r.dragged() {
                realce.extend(gh.iter().chain(gv.iter()).map(|&k| ds[k].band));
                ui.painter().rect_filled(area.shrink(3.0), 3.0, accent);
            }
        }
        for b in realce {
            ui.painter()
                .rect_filled(b.shrink2(vec2(2.0, 2.0)), 2.0, accent.gamma_multiply(0.6));
        }
    }

    /// Zona de encaixe sob o ponteiro enquanto uma vista é arrastada.
    fn dock_target(&self, ui: &egui::Ui, full: Rect) -> Option<(Pane, Rect, DockZone)> {
        if self.layout.focus.is_some() || !egui::DragAndDrop::has_payload_of_type::<Pane>(ui.ctx())
        {
            return None;
        }
        let pointer = ui.input(|i| i.pointer.latest_pos())?;
        let (target, rect) = self
            .layout
            .rects(full)
            .into_iter()
            .find(|(_, r)| r.contains(pointer))?;
        Some((target, rect, zone_at(rect, pointer)))
    }

    /// Aplica o encaixe ao soltar o botão. Precisa rodar ANTES de desenhar as
    /// vistas: elas também recebem arrastos e descartam payloads de outro tipo.
    pub(crate) fn dock_drop(&mut self, ui: &egui::Ui, full: Rect) {
        let Some((target, _, zone)) = self.dock_target(ui, full) else {
            return;
        };
        if ui.input(|i| i.pointer.any_released())
            && let Some(src) = egui::DragAndDrop::take_payload::<Pane>(ui.ctx())
        {
            self.layout.dock(*src, target, zone);
        }
    }

    /// Realça a zona de encaixe durante o arrasto.
    pub(crate) fn dock_overlay(&mut self, ui: &mut egui::Ui, full: Rect) {
        if let Some((_, rect, zone)) = self.dock_target(ui, full) {
            ui.painter().rect(
                zone_rect(rect, zone),
                0.0,
                Color32::from_rgba_unmultiplied(80, 160, 255, 70),
                Stroke::new(2.0, Color32::from_rgb(80, 160, 255)),
                StrokeKind::Inside,
            );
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

    const TOP: Pane = Pane::Flat(ViewKind::Top);
    const FRONT: Pane = Pane::Flat(ViewKind::Front);
    const RIGHT: Pane = Pane::Flat(ViewKind::Right);

    fn no_overlap(r: &[(Pane, Rect)]) {
        for i in 0..r.len() {
            for j in i + 1..r.len() {
                assert!(!r[i].1.intersects(r[j].1), "{:?} x {:?}", r[i], r[j]);
            }
        }
    }

    #[test]
    fn grade_padrao_tem_quatro_vistas_sem_sobreposicao() {
        let l = Layout::default();
        let r = l.rects(full());
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].0, TOP);
        assert_eq!(r[1].0, Pane::Iso);
        no_overlap(&r);
    }

    #[test]
    fn foco_ocupa_tudo_e_alterna() {
        let mut l = Layout::default();
        l.toggle_focus(Pane::Iso);
        assert_eq!(l.rects(full()), vec![(Pane::Iso, full())]);
        l.toggle_focus(Pane::Iso);
        assert_eq!(l.rects(full()).len(), 4);
    }

    #[test]
    fn trocar_muda_posicoes() {
        let mut l = Layout::default();
        l.swap(Pane::Iso, FRONT);
        assert_eq!(l.panes(), vec![TOP, FRONT, Pane::Iso, RIGHT]);
    }

    #[test]
    fn encaixar_na_borda_divide_a_vista_alvo() {
        let mut l = Layout::default();
        l.dock(Pane::Iso, FRONT, DockZone::Left);
        let p = l.panes();
        assert_eq!(p.len(), 4, "nenhuma vista some nem duplica");
        let r = l.rects(full());
        no_overlap(&r);
        let rect = |x: Pane| r.iter().find(|(p, _)| *p == x).unwrap().1;
        // 3D encaixa à esquerda da Frontal, na mesma altura
        assert!(rect(Pane::Iso).max.x <= rect(FRONT).min.x);
        assert!((rect(Pane::Iso).min.y - rect(FRONT).min.y).abs() < 1e-3);
        // a Superior ficou sozinha na linha de cima
        assert!(rect(TOP).width() > 700.0);
    }

    #[test]
    fn encaixar_no_topo_empilha() {
        let mut l = Layout::default();
        l.dock(TOP, RIGHT, DockZone::Bottom);
        let r = l.rects(full());
        no_overlap(&r);
        let rect = |x: Pane| r.iter().find(|(p, _)| *p == x).unwrap().1;
        assert!(rect(RIGHT).max.y <= rect(TOP).min.y);
    }

    #[test]
    fn ocultar_e_mostrar_preserva_as_outras_e_mantem_uma() {
        let mut l = Layout::default();
        l.hide(Pane::Iso);
        assert_eq!(l.panes(), vec![TOP, FRONT, RIGHT]);
        no_overlap(&l.rects(full()));
        l.show(Pane::Iso);
        assert_eq!(l.panes().len(), 4);
        no_overlap(&l.rects(full()));
        for p in [Pane::Iso, TOP, FRONT] {
            l.hide(p);
        }
        l.hide(RIGHT);
        assert_eq!(l.panes(), vec![RIGHT], "sempre sobra uma vista");
        assert_eq!(l.rects(full()), vec![(RIGHT, full())]);
    }

    #[test]
    fn arrastar_divisoria_respeita_limites() {
        let mut l = Layout::default();
        let d = l.dividers(full());
        assert_eq!(d.len(), 3);
        let root = d.iter().find(|d| !d.side_by_side).unwrap().clone();
        l.drag_divider(&root, pos2(400.0, 100_000.0));
        let r = l.rects(full());
        let rect = |x: Pane| r.iter().find(|(p, _)| *p == x).unwrap().1;
        assert!(rect(TOP).height() / full().height() <= FRAC_MAX + 0.01);
        l.reset_divider(&root);
        let r = l.rects(full());
        let top = r.iter().find(|(p, _)| *p == TOP).unwrap().1;
        assert!((top.height() - (full().height() - GAP) / 2.0).abs() < 1.0);
    }

    #[test]
    fn divisorias_alinhadas_andam_juntas_e_o_cruzamento_move_as_duas_direcoes() {
        let mut l = Layout::default();
        let ds = l.dividers(full());
        assert_eq!(ds.len(), 3);
        let h = ds.iter().position(|d| !d.side_by_side).unwrap();
        let v = ds.iter().position(|d| d.side_by_side).unwrap();
        // as duas verticais (linha de cima e de baixo) formam uma linha só
        assert_eq!(collinear(&ds, v).len(), 2);
        assert_eq!(collinear(&ds, h).len(), 1);
        let js = junctions(&ds);
        assert_eq!(js.len(), 1, "um cruzamento no centro da grade");
        // arrastar o cruzamento: 3D e Frontal/Lateral acompanham juntos
        let j = js[0];
        let alvo = pos2(j.pos.x + 100.0, j.pos.y - 80.0);
        l.drag_group(&ds, &collinear(&ds, j.h), alvo);
        l.drag_group(&ds, &collinear(&ds, j.v), alvo);
        let r = l.rects(full());
        let rect = |x: Pane| r.iter().find(|(p, _)| *p == x).unwrap().1;
        assert!(
            (rect(TOP).max.x - rect(FRONT).max.x).abs() < 1.0,
            "colunas alinhadas"
        );
        assert!(rect(TOP).max.x > full().center().x + 90.0);
        assert!(rect(TOP).max.y < full().center().y - 70.0);
        no_overlap(&r);
    }

    #[test]
    fn zonas_de_encaixe_pelo_ponteiro() {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        assert_eq!(zone_at(r, pos2(50.0, 50.0)), DockZone::Center);
        assert_eq!(zone_at(r, pos2(5.0, 50.0)), DockZone::Left);
        assert_eq!(zone_at(r, pos2(95.0, 50.0)), DockZone::Right);
        assert_eq!(zone_at(r, pos2(50.0, 5.0)), DockZone::Top);
        assert_eq!(zone_at(r, pos2(50.0, 95.0)), DockZone::Bottom);
    }

    #[test]
    fn presets_mostram_as_quatro_sem_sobreposicao() {
        let mut l = Layout::default();
        l.preset_columns();
        assert_eq!(l.rects(full()).len(), 4);
        no_overlap(&l.rects(full()));
        l.preset_main_3d();
        let r = l.rects(full());
        assert_eq!(r.len(), 4);
        no_overlap(&r);
        assert!(r[0].1.width() > full().width() * 0.5, "3D fica grande");
    }
}
