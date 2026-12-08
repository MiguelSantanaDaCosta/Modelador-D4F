//! Propriedades da forma selecionada.

use super::*;

impl App {
    pub(crate) fn shape_props(&mut self, ui: &mut egui::Ui) {
        if let Some((gk, gi)) = self.sel_guide {
            ui.label("Linha-guia selecionada");
            if let Some((a, b)) = self.guides.view(gk).get(gi) {
                ui.small(format!("{} · {:.1} mm", gk.name(), a.distance(*b)));
            }
            if ui.button("Excluir linha-guia (Del)").clicked() {
                self.delete_selected();
            }
            return;
        }
        let Some((k, i)) = self.selected else {
            ui.label("Nenhuma forma selecionada");
            return;
        };
        if i >= self.sk.view(k).len() {
            return;
        }
        let current = self.sk.view(k)[i].clone();
        ui.label(egui::RichText::new(super::tree::describe(&current)).strong());
        ui.weak(format!("Esboço {}", k.name()));
        let allowed = self.edit_auto == Some((k, i));
        if current.auto && !allowed {
            ui.add_space(2.0);
            ui.label("Esta peça é gerada pela caixa. Mude as medidas na aba Caixa; editar aqui é substituído quando a caixa for gerada de novo.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Editar mesmo assim").clicked() {
                    self.edit_auto = Some((k, i));
                }
                if ui.button("Excluir (Del)").clicked() {
                    self.delete_selected();
                }
            });
            return;
        }
        if current.auto {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::from_rgb(230, 190, 80),
                    "Peça gerada: edição será substituída.",
                );
                if ui.small_button("Fechar").clicked() {
                    self.edit_auto = None;
                }
            });
        }
        let mut s = current;
        // Um recurso agrupado (texto, ventilação, poste...) tem várias formas que
        // se movem juntas: editar as medidas de uma delas não faz sentido.
        let group_len = if s.group != 0 {
            self.group_shapes(k, i).len()
        } else {
            1
        };
        let grouped = group_len > 1;
        if grouped {
            ui.label(format!(
                "{group_len} formas agrupadas: movem, copiam e se apagam juntas."
            ));
        }
        let mut changed = false;
        let mut copy = false;
        let mut mirror = false;
        let mut rotate = false;
        let mut delete = false;

        if !grouped {
            ui.horizontal_wrapped(|ui| {
                for op in [Op::Add, Op::Join, Op::Cut] {
                    if ui.selectable_value(&mut s.op, op, op.label()).changed() {
                        changed = true;
                        if op == Op::Join && s.span.is_none() {
                            s.span = Some(self.near_face_span(k));
                        }
                    }
                }
            });

            self.layer_picker(ui, k, i);

            // Oca: só a parede, com a espessura medida para dentro do contorno
            if s.op == Op::Add {
                ui.horizontal_wrapped(|ui| {
                    let mut oca = s.wall > 0.0;
                    if ui
                        .checkbox(&mut oca, "Oca (só a parede)")
                        .on_hover_text("Desmarcado = sólido, maciço por dentro.")
                        .changed()
                    {
                        s.wall = if oca { self.wall_default.max(0.4) } else { 0.0 };
                        changed = true;
                    }
                    if s.wall > 0.0 {
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut s.wall)
                                    .speed(0.05)
                                    .range(0.1..=200.0)
                                    .suffix(" mm"),
                            )
                            .changed();
                    }
                });
            }

            // Profundidade (cego / une)
            let axis = k.depth_axis_name();
            match s.op {
                Op::Cut => {
                    let mut blind = s.span.is_some();
                    if ui
                        .checkbox(&mut blind, "Cego (só um trecho de profundidade)")
                        .changed()
                    {
                        s.span = if blind {
                            Some(self.near_face_span(k))
                        } else {
                            None
                        };
                        changed = true;
                    }
                    ui.checkbox(&mut s.fit, "Aplicar folga do perfil na exportação")
                        .changed()
                        .then(|| changed = true);
                }
                Op::Join => {
                    if s.span.is_none() {
                        s.span = Some(self.near_face_span(k));
                        changed = true;
                    }
                }
                Op::Add => {}
            }
            if let Some((a, b)) = &mut s.span {
                ui.horizontal_wrapped(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(a)
                                .speed(0.1)
                                .prefix(format!("{axis} de ")),
                        )
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(b).speed(0.1).prefix("até "))
                        .changed();
                });
            }

            // Cotas e cantos
            match &mut s.geom {
                Geometry::Rect { min, max, corner } => {
                    let (mut w, mut h) = (max.x - min.x, max.y - min.y);
                    let old_min = *min;
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(egui::DragValue::new(&mut min.x).speed(0.1).prefix("X "))
                            .changed();
                        changed |= ui
                            .add(egui::DragValue::new(&mut min.y).speed(0.1).prefix("Y "))
                            .changed();
                    });
                    *max += *min - old_min;
                    let (w0, h0) = (w, h);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut w).speed(0.1).prefix("Larg "));
                        ui.add(egui::DragValue::new(&mut h).speed(0.1).prefix("Alt "));
                    });
                    if w != w0 || h != h0 {
                        max.x = min.x + w;
                        max.y = min.y + h;
                        changed = true;
                    }
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .selectable_value(&mut corner.chamfer, false, "Raio")
                            .changed();
                        changed |= ui
                            .selectable_value(&mut corner.chamfer, true, "Chanfro")
                            .changed();
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut corner.size)
                                    .speed(0.1)
                                    .range(0.0..=500.0)
                                    .suffix(" mm"),
                            )
                            .changed();
                    });
                }
                Geometry::Circle { center, radius } => {
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(egui::DragValue::new(&mut center.x).speed(0.1).prefix("X "))
                            .changed();
                        changed |= ui
                            .add(egui::DragValue::new(&mut center.y).speed(0.1).prefix("Y "))
                            .changed();
                    });
                    let mut d = *radius * 2.0;
                    if ui
                        .add(
                            egui::DragValue::new(&mut d)
                                .speed(0.1)
                                .prefix("Diâmetro ")
                                .range(0.1..=5000.0),
                        )
                        .changed()
                    {
                        *radius = d / 2.0;
                        changed = true;
                    }
                }
                Geometry::Slot {
                    center,
                    length,
                    width,
                    angle,
                } => {
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(egui::DragValue::new(&mut center.x).speed(0.1).prefix("X "))
                            .changed();
                        changed |= ui
                            .add(egui::DragValue::new(&mut center.y).speed(0.1).prefix("Y "))
                            .changed();
                    });
                    let (mut l, mut w) = (*length, *width);
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut l)
                                    .speed(0.1)
                                    .range(0.1..=5000.0)
                                    .prefix("Comprimento "),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut w)
                                    .speed(0.1)
                                    .range(0.1..=500.0)
                                    .prefix("Largura "),
                            )
                            .changed();
                    });
                    if l != *length || w != *width {
                        *length = l.max(w);
                        *width = w;
                        changed = true;
                    }
                    let mut deg = angle.to_degrees().rem_euclid(180.0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut deg)
                                .speed(1.0)
                                .range(0.0..=180.0)
                                .prefix("Ângulo ")
                                .suffix("°"),
                        )
                        .changed()
                    {
                        *angle = deg.to_radians().rem_euclid(std::f32::consts::PI);
                        changed = true;
                    }
                }
                Geometry::Poly { pts, corners } => {
                    corners.resize(pts.len(), Corner::default());
                    ui.small("Vértices: X, Y, raio/chanfro (C = chanfro)");
                    for (p, c) in pts.iter_mut().zip(corners.iter_mut()) {
                        ui.horizontal_wrapped(|ui| {
                            changed |= ui.add(egui::DragValue::new(&mut p.x).speed(0.1)).changed();
                            changed |= ui.add(egui::DragValue::new(&mut p.y).speed(0.1)).changed();
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.size)
                                        .speed(0.1)
                                        .range(0.0..=500.0),
                                )
                                .changed();
                            changed |= ui.checkbox(&mut c.chamfer, "C").changed();
                        });
                    }
                }
            }
        }

        // Ações principais e, recolhidas, copiar em matriz e espelhar
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if !grouped {
                rotate |= ui.button("Girar 90° (R+Enter)").clicked();
            }
            delete |= ui.button("Excluir (Del)").clicked();
        });
        egui::CollapsingHeader::new("Copiar e espelhar")
            .id_salt("props_copiar")
            .default_open(false)
            .show(ui, |ui| {
                ui.label("Copiar (matriz)");
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.copy.dx)
                            .speed(0.1)
                            .prefix("dx "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.copy.dy)
                            .speed(0.1)
                            .prefix("dy "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.copy.n)
                            .range(1..=100)
                            .prefix("× "),
                    );
                });
                copy |= ui.button("Copiar").clicked();
                ui.label("Espelhar (cria cópia)");
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.copy.mirror_vertical, true, "eixo X =");
                    ui.selectable_value(&mut self.copy.mirror_vertical, false, "eixo Y =");
                    ui.add(
                        egui::DragValue::new(&mut self.copy.mirror_at)
                            .speed(0.1)
                            .suffix(" mm"),
                    );
                });
                mirror |= ui.button("Espelhar").clicked();
            });

        if changed {
            // um gesto de edição = um passo de desfazer
            if !self.chrome.panel_edit_active {
                self.push_undo_named("Propriedades da forma");
                self.chrome.panel_edit_active = true;
            }
            self.sk.view_mut(k)[i] = s.clone();
            self.dirty = true;
        } else if !ui.input(|i| i.pointer.any_down()) {
            self.chrome.panel_edit_active = false;
        }

        if copy {
            self.copy_group(k, i, Vec2::new(self.copy.dx, self.copy.dy), self.copy.n);
        }
        if mirror {
            self.push_undo_named("Propriedades da forma");
            self.next_group += 1;
            let group = self.group_shapes(k, i);
            let (axis, at) = match (k, self.copy.mirror_vertical) {
                (ViewKind::Top, true) | (ViewKind::Front, true) => (0, self.copy.mirror_at),
                (ViewKind::Front, false) | (ViewKind::Right, false) => (1, self.copy.mirror_at),
                _ => (2, -self.copy.mirror_at),
            };
            for (view, _, original) in group {
                let mut m = if view.depth_axis() == axis {
                    original.clone()
                } else {
                    let vertical = matches!(
                        (view, axis),
                        (ViewKind::Front, 0) | (ViewKind::Top, 0) | (ViewKind::Right, 2)
                    );
                    original.mirrored(vertical, if axis == 2 { -at } else { at })
                };
                if view.depth_axis() == axis {
                    m.span = m.span.map(|(a, b)| (2.0 * at - b, 2.0 * at - a));
                }
                m.group = self.next_group;
                m.auto = false;
                self.sk.view_mut(view).push(m);
            }
            self.selected = Some((k, self.sk.view(k).len() - 1));
            self.sel_guide = None;
            self.dirty = true;
        }
        if rotate {
            self.rotate_selected();
        }
        if delete {
            self.delete_selected();
        }
    }
}
