use super::*;

/// O que fazer quando o usuário confirmar a substituição de um arquivo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AcaoConfirmada {
    Salvar,
    Exportar(bool),
}

/// Resumo de uma exportação concluída (calculado fora da interface).
pub(crate) struct Exportado {
    path: String,
    pecas: usize,
    tamanho: Vec3,
}

impl App {
    /// Exporta STL ou 3MF. A montagem das peças e a gravação rodam numa cópia de
    /// trabalho, fora da thread da interface.
    pub(crate) fn export(&mut self, three_mf: bool) {
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let destino = format!("{base}.{}", if three_mf { "3mf" } else { "stl" });
        if self.pedir_confirmacao(&destino, AcaoConfirmada::Exportar(three_mf)) {
            return;
        }
        self.export_agora(three_mf);
    }

    fn export_agora(&mut self, three_mf: bool) {
        let opts = self.build_opts();
        let base = self
            .file
            .trim_end_matches(".stl")
            .trim_end_matches(".3mf")
            .to_string();
        let colorir = self.print.color;
        let versao = self.solid_version;
        self.chrome
            .gravados
            .push(format!("{base}.{}", if three_mf { "3mf" } else { "stl" }));
        self.status = format!("Exportando {base}…");
        self.executar_em_copia(
            "Exportando",
            move |w| w.exportar_arquivo(opts, three_mf, &base, colorir),
            move |app, r| app.concluir_exportacao(opts, versao, r),
        );
    }

    /// Monta as peças do escopo e grava o arquivo. Devolve um resumo para a mensagem.
    fn exportar_arquivo(
        &self,
        opts: BuildOpts,
        three_mf: bool,
        base: &str,
        colorir: bool,
    ) -> Result<Exportado, String> {
        let pieces = self.export_pieces(opts, true)?;
        let refs: Vec<&Solid> = pieces.iter().map(|p| &p.solid).collect();
        let all = export::merge(&refs);
        let (path, bytes) = if three_mf {
            let parts: Vec<(&str, &Solid, Option<[u8; 3]>)> = pieces
                .iter()
                .map(|p| (p.name.as_str(), &p.solid, colorir.then_some(p.color)))
                .collect();
            (format!("{base}.3mf"), export::to_3mf_parts(&parts, base))
        } else {
            (format!("{base}.stl"), Ok(all.to_stl()))
        };
        bytes
            .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
            .map_err(|e| format!("Erro ao exportar: {e}"))?;
        let (lo, hi) = all.bounds();
        Ok(Exportado {
            path,
            pecas: pieces.len(),
            tamanho: hi - lo,
        })
    }

    fn concluir_exportacao(&mut self, opts: BuildOpts, versao: u64, r: Result<Exportado, String>) {
        let ex = match r {
            Ok(ex) => ex,
            Err(e) if e == crate::jobs::CANCELADO => {
                self.status = "Exportação cancelada.".into();
                return;
            }
            Err(e) => {
                self.status = e;
                return;
            }
        };
        self.print.exported_version = Some(versao);
        let d = ex.tamanho;
        let path = &ex.path;
        let v = self.profile.volume;
        let fits = d.x <= v[0] && d.z <= v[1] && d.y <= v[2];
        let fit_note = if fits {
            ""
        } else {
            "  ATENÇÃO: NÃO CABE na mesa da impressora"
        };
        self.status = if self.print.scope == ExportScope::Box {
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
            let aviso = if overlap.is_empty() || self.print.scope != ExportScope::Combination {
                String::new()
            } else {
                format!(
                    "  ATENÇÃO: se interpenetram (modo Manter): {}",
                    overlap.join(", ")
                )
            };
            format!(
                "Exportado {path}: {} peça(s), {:.1}×{:.1}×{:.1} mm{fit_note}{aviso}",
                ex.pecas, d.x, d.z, d.y,
            )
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
        let destino = self.project_path.clone();
        if self.pedir_confirmacao(&destino, AcaoConfirmada::Salvar) {
            return;
        }
        self.save_project_agora();
    }

    /// Se `destino` já existe e não foi gravado ou aberto por esta sessão,
    /// pergunta antes de substituir (S-14) e devolve `true` (a ação espera).
    fn pedir_confirmacao(&mut self, destino: &str, acao: AcaoConfirmada) -> bool {
        let caminho = expand_path(destino);
        if !caminho.exists() || self.chrome.gravados.iter().any(|g| g == destino) {
            return false;
        }
        self.chrome.confirmar = Some((
            format!("O arquivo \"{destino}\" já existe. Substituir?"),
            acao,
        ));
        true
    }

    /// Janela de confirmação de sobrescrita.
    pub(crate) fn janela_de_confirmacao(&mut self, ctx: &egui::Context) {
        let Some((texto, acao)) = self.chrome.confirmar.clone() else {
            return;
        };
        let mut decisao = None;
        egui::Window::new("Substituir arquivo?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(&texto);
                ui.horizontal(|ui| {
                    if ui.button("Substituir").clicked() {
                        decisao = Some(true);
                    }
                    if ui.button("Cancelar").clicked() {
                        decisao = Some(false);
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            decisao = Some(false);
        }
        match decisao {
            Some(true) => {
                self.chrome.confirmar = None;
                match acao {
                    AcaoConfirmada::Salvar => {
                        let d = self.project_path.clone();
                        self.chrome.gravados.push(d);
                        self.save_project_agora();
                    }
                    AcaoConfirmada::Exportar(mf) => self.export_agora(mf),
                }
            }
            Some(false) => {
                self.chrome.confirmar = None;
                self.status = "Nada foi substituído.".into();
            }
            None => {}
        }
    }

    fn save_project_agora(&mut self) {
        let p = self.project();
        self.status = match super::persistence::serializar(&p)
            .and_then(|s| crate::safeio::gravar_atomico(&self.project_path, s.as_bytes()))
        {
            Ok(_) => {
                self.chrome.gravados.push(self.project_path.clone());
                self.marcar_salvo();
                format!("Projeto salvo: {}", self.project_path)
            }
            Err(e) => format!("Erro ao salvar: {e}"),
        };
    }

    /// Abre o projeto. Ler, migrar e religar as malhas (que podem reler FCStd e
    /// STL do disco) acontece numa cópia de trabalho; a interface só troca o estado.
    pub(crate) fn load_project(&mut self) {
        let caminho = self.project_path.clone();
        let destino = self.project_path.clone();
        self.status = format!("Abrindo {caminho}…");
        self.executar(
            "Abrindo projeto",
            move || {
                let texto = crate::safeio::ler_texto(&caminho, crate::safeio::MAX_PROJETO)?;
                let (mut p, original) = super::persistence::ler_projeto(&texto)?;
                for m in &mut p.molds {
                    if let Some(path) = m.comp.stl_path.clone()
                        && let Ok((_, mesh)) = mold::load_stl(&path)
                    {
                        m.comp.mesh = Some(std::sync::Arc::new(mesh));
                    }
                }
                let mut w = App::sem_janela();
                w.restore_project(p);
                Ok((w.project(), original))
            },
            move |app, r| match r {
                Ok((p, original)) => {
                    app.chrome.gravados.push(destino.clone());
                    let mut msg = format!("Projeto aberto: {destino}");
                    if original < super::persistence::SCHEMA_ATUAL {
                        msg.push_str(&format!(
                            " (formato {original} atualizado para {}; salve para gravar no novo formato)",
                            super::persistence::SCHEMA_ATUAL
                        ));
                    }
                    app.aplicar_projeto(p, msg);
                    app.marcar_salvo();
                }
                Err(e) if e == crate::jobs::CANCELADO => app.status = "Abertura cancelada.".into(),
                Err(e) => app.status = format!("Erro ao abrir: {e}"),
            },
        );
    }

    /// Troca o projeto atual por `p` (aberto de arquivo ou recuperado do autosave).
    pub(crate) fn aplicar_projeto(&mut self, mut p: Project, status: String) {
        for m in &mut p.molds {
            if m.comp.mesh.is_none()
                && let Some(path) = m.comp.stl_path.clone()
                && let Ok((_, mesh)) = mold::load_stl(&path)
            {
                m.comp.mesh = Some(std::sync::Arc::new(mesh));
            }
        }
        self.restore_project(p);
        self.history.limpar();
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.focus_content();
        self.status = status;
    }
}
