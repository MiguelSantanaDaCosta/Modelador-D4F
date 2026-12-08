//! Importação de modelos e reanexação das malhas ao abrir ou desfazer.

use super::*;

impl App {
    /// Importa um STL, OBJ ou FCStd como objeto 3D novo e o seleciona.
    pub(crate) fn import_model(&mut self, path: &str) {
        let path = expand_path(path).to_string_lossy().to_string();
        if path.to_ascii_lowercase().ends_with(".fcstd") {
            self.import_fcstd(&path);
            return;
        }
        match objects::load_model(&path) {
            Ok(mesh) => {
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Objeto")
                    .to_string();
                self.push_undo();
                self.obj.next_id += 1;
                let mut o = Object3D::new(self.obj.next_id, &name, &path, mesh);
                // novos objetos entram ao lado dos existentes (sem se sobrepor)
                if let Some(hi) = self
                    .obj
                    .list
                    .iter()
                    .filter_map(|o| o.bounds())
                    .map(|b| b.1.x)
                    .reduce(f32::max)
                {
                    let (lo, _) = o.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
                    o.pos.x = hi + 10.0 - lo.x;
                }
                let (lo, hi) = o.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
                let size = hi - lo;
                let tris = o.mesh.as_ref().map_or(0, |m| m.tris.len());
                let id = o.id;
                self.obj.list.push(o);
                self.obj.selected = vec![id];
                self.selected = None;
                self.sel_mold = None;
                self.sel_guide = None;
                self.tab = Tab::Objects;
                self.set_tool(Tool::Select);
                self.focus_content();
                self.status = format!(
                    "Objeto importado: {name} ({:.1} × {:.1} × {:.1} mm, {tris} triângulos).",
                    size.x, size.z, size.y
                );
            }
            Err(e) => self.status = format!("Não foi possível importar: {e}"),
        }
    }

    /// Importa um `.FCStd`: um objeto por peça visível, mantendo a posição
    /// relativa entre elas (o conjunto fica com o pivô na base, ao lado do que
    /// já existe).
    pub(crate) fn import_fcstd(&mut self, path: &str) {
        let tol = self.obj.fc_tol.clamp(0.005, 5.0);
        let params = fcstd::TessParams {
            tol: tol as f64,
            ..Default::default()
        };
        if self.obj.fc_job.is_some() {
            self.status = "Já há uma importação em andamento; aguarde ou cancele.".into();
            return;
        }
        let caminho = path.to_string();
        let job = crate::jobs::Job::spawn(format!("importar {path}"), move || {
            fcstd::read_file(&caminho, &params)
        });
        self.obj.fc_job = Some(super::FcJob {
            job,
            path: path.to_string(),
            tol,
        });
        self.status = format!("Importando {path}…");
        // nos testes e na linha de comando não há quadro para consultar o resultado
        #[cfg(test)]
        self.esperar_importacao();
    }

    /// Consulta a importação em segundo plano; conclui quando ela termina.
    pub(crate) fn poll_importacao(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.obj.fc_job else { return };
        match f.job.poll() {
            None => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Some(r) => {
                let f = self.obj.fc_job.take().expect("checado acima");
                self.concluir_importacao(&f.path, f.tol, r);
            }
        }
    }

    /// Bloqueia até a importação acabar (só testes e `native::run`).
    pub(crate) fn esperar_importacao(&mut self) {
        if let Some(f) = self.obj.fc_job.take() {
            let r = f.job.wait();
            self.concluir_importacao(&f.path, f.tol, r);
        }
    }

    pub(crate) fn cancelar_importacao(&mut self) {
        if let Some(f) = self.obj.fc_job.take() {
            f.job.cancel();
            self.status = "Importação cancelada.".into();
        }
    }

    fn concluir_importacao(&mut self, path: &str, tol: f32, r: Result<fcstd::FcRead, String>) {
        let lido = match r {
            Ok(r) => r,
            Err(e) if e == crate::jobs::CANCELADO => {
                self.status = "Importação cancelada.".into();
                return;
            }
            Err(e) => {
                self.status = format!("Não foi possível importar o FCStd: {e}");
                return;
            }
        };
        // para o modelo (Y para cima) e, no conjunto, o pivô na base
        let mut partes: Vec<(fcstd::FcPart, crate::mold::MeshData)> = lido
            .parts
            .into_iter()
            .map(|p| {
                let mut m = p.mesh.clone();
                objects::fc_to_model(&mut m);
                (p, m)
            })
            .collect();
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (_, m) in &partes {
            for v in &m.verts {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
        let grupo = Vec3::new((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0);
        self.push_undo();
        let (mut ids, mut abertas) = (vec![], vec![]);
        for (p, m) in partes.drain(..) {
            let mut mesh = m;
            let shift = objects::recenter(&mut mesh);
            self.obj.next_id += 1;
            let mut o = Object3D::new(self.obj.next_id, &p.label, path, mesh);
            o.pos = shift - grupo;
            o.part = Some(p.name.clone());
            o.tess_tol = tol;
            if !p.closed {
                abertas.push(p.label.clone());
            }
            ids.push(o.id);
            self.obj.list.push(o);
        }
        // o conjunto entra à direita do que já existia, sem se sobrepor
        let ja: Vec<u32> = self
            .obj
            .list
            .iter()
            .map(|o| o.id)
            .filter(|i| !ids.contains(i))
            .collect();
        let borda = self
            .obj
            .list
            .iter()
            .filter(|o| ja.contains(&o.id))
            .filter_map(|o| o.bounds())
            .map(|b| b.1.x)
            .reduce(f32::max);
        if let Some(hi) = borda {
            let novo_lo = self
                .obj
                .list
                .iter()
                .filter(|o| ids.contains(&o.id))
                .filter_map(|o| o.bounds())
                .map(|b| b.0.x)
                .reduce(f32::min)
                .unwrap_or(0.0);
            let dx = hi + 10.0 - novo_lo;
            for o in self.obj.list.iter_mut().filter(|o| ids.contains(&o.id)) {
                o.pos.x += dx;
            }
        }
        let nome = std::path::Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("arquivo")
            .to_string();
        let mut msg = format!("FCStd importado: {} objeto(s) de {nome}", ids.len());
        if !abertas.is_empty() {
            let nomes: Vec<&str> = abertas.iter().take(3).map(String::as_str).collect();
            let resto = abertas.len().saturating_sub(nomes.len());
            msg.push_str(&format!(
                "; {} com a malha aberta ({}",
                abertas.len(),
                nomes.join(", ")
            ));
            if resto > 0 {
                msg.push_str(&format!(" e mais {resto}"));
            }
            msg.push_str("); furos e combinações podem falhar");
        }
        if !lido.notes.is_empty() {
            msg.push_str(&format!(". Ignorado: {}", lido.notes.join("; ")));
        }
        self.obj.selected = ids;
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.tab = Tab::Objects;
        self.set_tool(Tool::Select);
        self.focus_content();
        self.status = msg;
    }

    /// Reanexa as malhas depois de abrir/restaurar um projeto: reaproveita as
    /// que já estavam na memória (mesmo id e origem) e relê as outras do disco.
    pub(crate) fn attach_meshes(&mut self, old: &[Object3D]) {
        let mut falhas = vec![];
        let mut fc_cache: std::collections::HashMap<(String, u32), Result<fcstd::FcRead, String>> =
            Default::default();
        for o in &mut self.obj.list {
            if o.mesh.is_some() {
                continue;
            }
            let antigo = old.iter().find(|x| {
                x.id == o.id && x.source == o.source && x.part == o.part && x.tess_tol == o.tess_tol
            });
            if let Some(orig) = antigo.and_then(|x| x.original.clone()) {
                o.original = Some(orig);
                let mesmas = antigo.is_some_and(|x| {
                    serde_json::to_string(&x.ops).ok() == serde_json::to_string(&o.ops).ok()
                });
                if let (true, Some(m)) = (mesmas, antigo.and_then(|x| x.mesh.clone())) {
                    o.mesh = Some(m);
                } else if let Err(e) = o.rebuild() {
                    falhas.push(format!("{}: {e}", o.name));
                }
            } else {
                let carregada = match &o.part {
                    Some(parte) => {
                        let tol = if o.tess_tol > 0.0 { o.tess_tol } else { 0.1 };
                        let chave = (o.source.clone(), tol.to_bits());
                        let lido = fc_cache.entry(chave).or_insert_with(|| {
                            fcstd::read_file(
                                &o.source,
                                &fcstd::TessParams {
                                    tol: tol as f64,
                                    ..Default::default()
                                },
                            )
                        });
                        match lido {
                            Ok(r) => r
                                .parts
                                .iter()
                                .find(|p| &p.name == parte)
                                .map(|p| {
                                    let mut m = p.mesh.clone();
                                    objects::fc_to_model(&mut m);
                                    objects::recenter(&mut m);
                                    m
                                })
                                .ok_or_else(|| format!("peça '{parte}' não está mais no arquivo")),
                            Err(e) => Err(e.clone()),
                        }
                    }
                    None => objects::load_model(&o.source),
                };
                match carregada {
                    Ok(m) => {
                        let m = std::rc::Rc::new(m);
                        o.original = Some(m.clone());
                        o.mesh = Some(m);
                        if let Err(e) = o.rebuild() {
                            falhas.push(format!("{}: {e}", o.name));
                        }
                    }
                    Err(e) => falhas.push(format!("{}: {e}", o.name)),
                }
            }
        }
        if !falhas.is_empty() {
            self.status = format!("Objeto(s) com problema: {}", falhas.join("; "));
        }
        let ids: Vec<u32> = self.obj.list.iter().map(|o| o.id).collect();
        self.obj.selected.retain(|i| ids.contains(i));
        self.obj.next_id = self.obj.next_id.max(ids.iter().copied().max().unwrap_or(0));
    }
}
