use super::*;

impl App {
    pub(crate) fn export(&mut self, three_mf: bool) {
        let opts = self.build_opts();
        let pieces = match self.export_pieces(opts, true) {
            Ok(p) => p,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let refs: Vec<&Solid> = pieces.iter().map(|p| &p.solid).collect();
        let all = export::merge(&refs);
        let (path, bytes) = if three_mf {
            let color = self.print.color;
            let parts: Vec<(&str, &Solid, Option<[u8; 3]>)> = pieces
                .iter()
                .map(|p| (p.name.as_str(), &p.solid, color.then_some(p.color)))
                .collect();
            (format!("{base}.3mf"), export::to_3mf_parts(&parts, &base))
        } else {
            (format!("{base}.stl"), Ok(all.to_stl()))
        };
        self.status = match bytes.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                self.print.exported_version = Some(self.solid_version);
                let (lo, hi) = all.bounds();
                let d = hi - lo;
                let v = self.profile.volume;
                let fits = d.x <= v[0] && d.z <= v[1] && d.y <= v[2];
                let fit_note = if fits {
                    ""
                } else {
                    "  ATENÇÃO: NÃO CABE na mesa da impressora"
                };
                if self.print.scope == ExportScope::Box {
                    format!(
                        "Exportado {path}: {:.1}×{:.1}×{:.1} mm, folga {:.2} mm, escala {:.2}%{fit_note}",
                        d.x,
                        d.z,
                        d.y,
                        opts.clearance.max(0.0),
                        (opts.scale - 1.0) * 100.0,
                    )
                } else {
                    let overlap = self.keep_overlaps();
                    let aviso =
                        if overlap.is_empty() || self.print.scope != ExportScope::Combination {
                            String::new()
                        } else {
                            format!(
                                "  ATENÇÃO: se interpenetram (modo Manter): {}",
                                overlap.join(", ")
                            )
                        };
                    format!(
                        "Exportado {path}: {} peça(s), {:.1}×{:.1}×{:.1} mm{fit_note}{aviso}",
                        pieces.len(),
                        d.x,
                        d.z,
                        d.y,
                    )
                }
            }
            Err(e) => format!("Erro ao exportar: {e}"),
        };
    }

    /// Objetos que invadem a caixa mas estão em modo Manter (as peças se
    /// interpenetrariam na impressão): nome e volume.
    pub(crate) fn keep_overlaps(&self) -> Vec<String> {
        self.obj
            .list
            .iter()
            .filter(|o| o.visible && o.box_mode == crate::combine::BoxMode::Keep)
            .filter_map(|o| {
                let ov = self.obj.combined.overlaps.get(&o.id)?;
                Some(format!("{} ({:.0} mm³)", o.name, ov.volume))
            })
            .collect()
    }

    pub(crate) fn save_project(&mut self) {
        let p = self.project();
        self.status = match super::persistence::serializar(&p)
            .and_then(|s| crate::safeio::gravar_atomico(&self.project_path, s.as_bytes()))
        {
            Ok(_) => {
                self.marcar_salvo();
                format!("Projeto salvo: {}", self.project_path)
            }
            Err(e) => format!("Erro ao salvar: {e}"),
        };
    }

    pub(crate) fn load_project(&mut self) {
        let res = crate::safeio::ler_texto(&self.project_path, crate::safeio::MAX_PROJETO)
            .and_then(|s| super::persistence::ler_projeto(&s));
        match res {
            Ok((p, original)) => {
                let mut msg = format!("Projeto aberto: {}", self.project_path);
                if original < super::persistence::SCHEMA_ATUAL {
                    msg.push_str(&format!(
                        " (formato {original} atualizado para {}; salve para gravar no novo formato)",
                        super::persistence::SCHEMA_ATUAL
                    ));
                }
                self.aplicar_projeto(p, msg);
                self.marcar_salvo();
            }
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }

    /// Troca o projeto atual por `p` (aberto de arquivo ou recuperado do autosave).
    pub(crate) fn aplicar_projeto(&mut self, mut p: Project, status: String) {
        for m in &mut p.molds {
            if let Some(path) = m.comp.stl_path.clone()
                && let Ok((_, mesh)) = mold::load_stl(&path)
            {
                m.comp.mesh = Some(std::rc::Rc::new(mesh));
            }
        }
        self.restore_project(p);
        self.undo.clear();
        self.redo.clear();
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.focus_content();
        self.status = status;
    }
}
