//! Importação de modelos e reanexação das malhas ao abrir ou desfazer.

use super::*;

impl App {
    /// Importa um STL ou OBJ como objeto 3D novo e o seleciona.
    pub(crate) fn import_model(&mut self, path: &str) {
        let path = expand_path(path).to_string_lossy().to_string();
        match objects::load_model(&path) {
            Ok(mesh) => {
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Objeto")
                    .to_string();
                self.push_undo();
                self.next_object_id += 1;
                let mut o = Object3D::new(self.next_object_id, &name, &path, mesh);
                // novos objetos entram ao lado dos existentes (sem se sobrepor)
                if let Some(hi) = self
                    .objects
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
                self.objects.push(o);
                self.sel_objects = vec![id];
                self.selected = None;
                self.sel_mold = None;
                self.sel_guide = None;
                self.tab = Tab::Objects;
                self.status = format!(
                    "Objeto importado: {name} ({:.1} × {:.1} × {:.1} mm, {tris} triângulos).",
                    size.x, size.z, size.y
                );
            }
            Err(e) => self.status = format!("Não foi possível importar: {e}"),
        }
    }

    /// Reanexa as malhas depois de abrir/restaurar um projeto: reaproveita as
    /// que já estavam na memória (mesmo id e origem) e relê as outras do disco.
    pub(crate) fn attach_meshes(&mut self, old: &[Object3D]) {
        let mut falhas = vec![];
        for o in &mut self.objects {
            if o.mesh.is_some() {
                continue;
            }
            let antigo = old.iter().find(|x| x.id == o.id && x.source == o.source);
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
                match objects::load_model(&o.source) {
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
        let ids: Vec<u32> = self.objects.iter().map(|o| o.id).collect();
        self.sel_objects.retain(|i| ids.contains(i));
        self.next_object_id = self
            .next_object_id
            .max(ids.iter().copied().max().unwrap_or(0));
    }
}
