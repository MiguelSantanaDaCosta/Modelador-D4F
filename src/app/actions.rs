use super::*;

impl App {
    pub(crate) fn export(&mut self, three_mf: bool) {
        let opts = self.build_opts();
        let Some(s) = solid::build(&self.sk, opts) else {
            self.status = "Nada para exportar: desenhe uma forma 'Base'.".into();
            return;
        };
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let (path, bytes) = if three_mf {
            (format!("{base}.3mf"), export::to_3mf(&s, &base))
        } else {
            (format!("{base}.stl"), Ok(s.to_stl()))
        };
        self.status = match bytes.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                let (lo, hi) = s.bounds();
                let d = hi - lo;
                let v = self.profile.volume;
                let fits = d.x <= v[0] && d.z <= v[1] && d.y <= v[2];
                format!(
                    "Exportado {path}: {:.1}×{:.1}×{:.1} mm, folga {:.2} mm, escala {:.2}%{}",
                    d.x,
                    d.z,
                    d.y,
                    if opts.clearance > 0.0 {
                        opts.clearance
                    } else {
                        0.0
                    },
                    (opts.scale - 1.0) * 100.0,
                    if fits {
                        ""
                    } else {
                        "  ⚠ NÃO CABE na mesa da impressora"
                    }
                )
            }
            Err(e) => format!("Erro ao exportar: {e}"),
        };
    }

    pub(crate) fn save_project(&mut self) {
        let p = self.project();
        self.status = match serde_json::to_string_pretty(&p)
            .map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(&self.project_path, s).map_err(|e| e.to_string()))
        {
            Ok(_) => format!("Projeto salvo: {}", self.project_path),
            Err(e) => format!("Erro ao salvar: {e}"),
        };
    }

    pub(crate) fn load_project(&mut self) {
        let res = std::fs::read_to_string(&self.project_path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string()));
        match res {
            Ok(mut p) => {
                for m in &mut p.molds {
                    if let Some(path) = m.comp.stl_path.clone() {
                        if let Ok((_, mesh)) = mold::load_stl(&path) {
                            m.comp.mesh = Some(std::rc::Rc::new(mesh));
                        }
                    }
                }
                self.restore_project(p);
                self.undo.clear();
                self.redo.clear();
                self.selected = None;
                self.sel_mold = None;
                self.focus_content();
                self.status = format!("Projeto aberto: {}", self.project_path);
            }
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }

    pub(crate) fn generate_enclosure(&mut self, part: enclosure::Part, record_undo: bool) {
        match enclosure::generate(&self.molds, &self.enc, part, self.next_group) {
            Err(e) => self.status = e,
            Ok(g) => {
                if record_undo {
                    self.push_undo();
                }
                if part != self.enc_part {
                    std::mem::swap(&mut self.sk, &mut self.other_sk);
                }
                for v in &mut self.sk.views {
                    v.retain(|s| !s.auto);
                }
                self.next_group = g.next_group;
                for (v, s) in g.shapes {
                    self.sk.view_mut(v).push(s);
                }
                self.selected = None;
                self.enc_part = part;
                self.flip_print = part == enclosure::Part::Lid;
                self.enc_key = self.enc_state_key();
                self.dirty = true;
                self.assembly_key = 0;
                if let Ok(l) = enclosure::layout(&self.molds, &self.enc) {
                    let d = l.out_max - l.out_min;
                    let h = if part == enclosure::Part::Lid {
                        self.enc.lid + self.enc.lip_h
                    } else {
                        d.y
                    };
                    self.status = format!(
                        "{} gerada: {:.1} × {:.1} × {:.1} mm{}",
                        if part == enclosure::Part::Base {
                            "Caixa"
                        } else {
                            "Tampa"
                        },
                        d.x,
                        d.z,
                        h,
                        if part == enclosure::Part::Lid {
                            " (vira 180° ao exportar)"
                        } else {
                            ""
                        }
                    );
                }
            }
        }
    }

    pub(crate) fn clear_generated(&mut self) {
        self.push_undo();
        for v in &mut self.sk.views {
            v.retain(|s| !s.auto);
        }
        self.enc_key = 0;
        self.selected = None;
        self.dirty = true;
        self.assembly = false;
    }

    pub(crate) fn place_feature_at(&mut self, kind: ViewKind, at: Vec2) {
        let fp = enclosure::FeatureParams {
            screw_d: self.enc.screw_d,
            mode: self.enc.screw_mode,
            post_wall: self.enc.post_wall,
            post_h: self.feat_post_h,
            pilot_depth: self.enc.pilot_depth,
            base_y: self.feat_base_y,
            near: self.near_face_span(kind).1,
        };
        self.next_group += 1;
        match enclosure::place_feature(kind, at, self.feature, &fp, self.next_group) {
            Ok(shapes) => {
                self.push_undo();
                for s in shapes {
                    self.sk.view_mut(kind).push(s);
                }
                self.selected = Some((kind, self.sk.view(kind).len() - 1));
                self.dirty = true;
                self.status = format!(
                    "{} colocado em ({:.1}, {:.1})",
                    self.feature.label(),
                    at.x,
                    at.y
                );
            }
            Err(e) => self.status = e,
        }
    }
}
