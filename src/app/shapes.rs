//! Painel de formas (estilo Tinkercad) e caixa de dimensões da seleção.

use super::icons::{Icon, shape_tile};
use super::*;
use crate::primitives::PrimKind;

fn prim_icon(k: PrimKind) -> Icon {
    match k {
        PrimKind::Box => Icon::Rect,
        PrimKind::Cylinder => Icon::Circle,
        PrimKind::Slot => Icon::Slot,
        PrimKind::Hexagon | PrimKind::Polygon => Icon::Polygon,
        PrimKind::Triangle => Icon::Triangle,
    }
}

fn dv(ui: &mut egui::Ui, v: &mut f32, prefix: &str, lo: f32, hi: f32) {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.1)
            .range(lo..=hi)
            .prefix(prefix)
            .suffix(" mm"),
    );
}

impl App {
    /// Painel direito: formas prontas para arrastar, saídas e componentes.
    pub(crate) fn shapes_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Formas").strong().size(14.0));
        ui.small("Clique para escolher e depois clique numa vista ou face do 3D, ou arraste a forma até lá.");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for op in [Op::Add, Op::Join, Op::Cut] {
                ui.selectable_value(&mut self.new_op, op, op.short())
                    .on_hover_text(op.label());
            }
        });
        ui.small("Corte faz um furo; Saliência e Base somam material. Numa face do 3D, Base vira Saliência.");
        ui.add_space(4.0);
        egui::Grid::new("grade_formas")
            .spacing([6.0, 6.0])
            .show(ui, |ui| {
                for (n, kind) in PrimKind::ALL.into_iter().enumerate() {
                    let on = self.tool == Tool::Place && self.prim.kind == kind;
                    let r = shape_tile(ui, prim_icon(kind), kind.label(), on);
                    r.dnd_set_drag_payload(DragPayload::Shape(kind));
                    if r.clicked() {
                        self.prim.kind = kind;
                        self.set_tool(Tool::Place);
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        ui.add_space(6.0);
        ui.label("Tamanho");
        let kind = self.prim.kind;
        ui.horizontal_wrapped(|ui| {
            if kind.uses_diameter() {
                dv(ui, &mut self.prim.diameter, "Ø ", 0.5, 300.0);
                if kind == PrimKind::Polygon {
                    ui.add(
                        egui::DragValue::new(&mut self.prim.sides)
                            .range(3..=64)
                            .prefix("Lados "),
                    );
                }
            } else {
                dv(ui, &mut self.prim.width, "L ", 0.5, 300.0);
                dv(ui, &mut self.prim.height, "A ", 0.5, 300.0);
            }
        });
        dv(ui, &mut self.prim.depth, "Profundidade/altura ", 0.2, 50.0);
        ui.small("Profundidade (furo) ou altura (relevo) usada ao colocar numa face do 3D.");
        ui.separator();
        egui::CollapsingHeader::new(egui::RichText::new("Saídas prontas").strong())
            .id_salt("painel_saidas")
            .default_open(true)
            .show(ui, |ui| {
                ui.small("Arraste para uma vista ou parede do 3D.");
                self.port_palette(ui);
            });
        egui::CollapsingHeader::new(egui::RichText::new("Componentes").strong())
            .id_salt("painel_componentes")
            .default_open(true)
            .show(ui, |ui| {
                ui.small("Arraste um componente para uma vista.");
                for (i, c) in self.library.iter().enumerate() {
                    let r = ui
                        .add(
                            egui::Label::new(format!(
                                "{}  ({:.0}×{:.0}×{:.0})",
                                c.name, c.size.x, c.size.z, c.size.y
                            ))
                            .sense(Sense::click_and_drag()),
                        )
                        .on_hover_cursor(egui::CursorIcon::Grab);
                    r.dnd_set_drag_payload(DragPayload::Library(i));
                }
                if ui.button("Buscar na biblioteca Fritzing").clicked() {
                    self.tab = Tab::Fritz;
                }
            });
    }

    /// Caixa flutuante de dimensões da forma selecionada.
    pub(crate) fn dimension_box(&mut self, ctx: &egui::Context) {
        if self.layout_area.width() < 200.0 {
            return;
        }
        let Some((view, i)) = self.selected else {
            return;
        };
        let Some(shape) = self.sk.view(view).get(i) else {
            return;
        };
        let Some((w, h)) = shape.size() else {
            return;
        };
        let circle = matches!(shape.geom, Geometry::Circle { .. });
        let (mut nw, mut nh) = (w, h);
        let pos = self.layout_area.left_bottom() + egui::vec2(12.0, -44.0);
        egui::Area::new(egui::Id::unique("caixa_dimensoes"))
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("Dimensões ({})", view.name()));
                        dv(ui, &mut nw, if circle { "Ø " } else { "L " }, 0.1, 2000.0);
                        if !circle {
                            dv(ui, &mut nh, "A ", 0.1, 2000.0);
                        }
                    });
                });
            });
        if (nw - w).abs() > 1e-4 || (nh - h).abs() > 1e-4 {
            if !self.dim_edit {
                self.push_undo();
                self.dim_edit = true;
            }
            self.sk.view_mut(view)[i].set_size(nw, nh);
            self.dirty = true;
        }
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() {
            self.dim_edit = false;
        }
    }
}
