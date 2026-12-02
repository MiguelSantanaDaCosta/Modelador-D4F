use super::*;

impl App {
    pub(crate) fn export(&mut self, three_mf: bool) {
        let opts = self.build_opts();
        let Some(s) = solid::build(&self.sk, opts) else {
            self.status = "Nada para exportar: desenhe uma forma 'Base'.".into();
            return;
        };
        // face escolhida para a mesa (o modo automático já virou a peça no build)
        let s = if self.print_face == printcheck::PrintFace::Auto {
            s
        } else {
            printcheck::reorient(&s, self.print_face.down(false))
        };
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let (path, bytes) = if three_mf {
            (
                format!("{base}.3mf"),
                export::to_3mf(&s, &base, self.export_color.then_some(self.material.color)),
            )
        } else {
            (format!("{base}.stl"), Ok(s.to_stl()))
        };
        self.status = match bytes.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                self.exported_version = Some(self.solid_version);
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
                self.sel_guide = None;
                self.focus_content();
                self.status = format!("Projeto aberto: {}", self.project_path);
            }
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }
}
