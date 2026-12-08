//! Instâncias, hierarquia e transformações do documento.
//!
//! Convenções conferidas em FreeCAD/src/App/Link.cpp: getTransform(),
//! getScaleVector() e getTrueLinkedObject(). O BREP já inclui o Placement
//! da própria forma (PropertyPartShape::SaveDocFile); só os pais são somados.

use super::{
    FcPart, FcRead, TessParams, brep,
    document::{FcObject, FcStd},
    tessellate,
};
use glam::DMat4;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

struct Reader<'a> {
    params: &'a TessParams,
    docs: HashMap<PathBuf, FcStd>,
    meshes: HashMap<MeshKey, Result<tessellate::Tess, String>>,
    stack: HashSet<(PathBuf, String)>,
    emitted: HashSet<String>,
    result: FcRead,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MeshKey {
    path: PathBuf,
    file: String,
    /// Faces selecionadas (índices internos) para links com subelemento.
    faces: Option<Vec<usize>>,
}

pub(super) fn read(path: &str, params: &TessParams) -> Result<FcRead, String> {
    let path =
        std::fs::canonicalize(path).map_err(|e| format!("não foi possível ler o arquivo: {e}"))?;
    let doc = FcStd::open(&path.to_string_lossy())?;
    let children: HashSet<&str> = doc
        .objects
        .iter()
        .flat_map(|o| o.group.iter().chain(o.element_list.iter()))
        .map(String::as_str)
        .collect();
    let roots: Vec<String> = doc
        .objects
        .iter()
        .filter(|o| !children.contains(o.name.as_str()))
        .map(|o| o.name.clone())
        .collect();
    let mut r = Reader {
        params,
        docs: HashMap::from([(path.clone(), doc)]),
        meshes: HashMap::new(),
        stack: HashSet::new(),
        emitted: HashSet::new(),
        result: FcRead {
            parts: vec![],
            notes: vec![],
        },
    };
    for name in roots {
        r.visit(&path, &name, DMat4::IDENTITY, false, None, None);
    }
    if crate::jobs::cancelada() {
        return Err(crate::jobs::CANCELADO.into());
    }
    if r.result.parts.is_empty() {
        let notas: Vec<&str> = r.result.notes.iter().take(3).map(String::as_str).collect();
        let resto = r.result.notes.len().saturating_sub(notas.len());
        let mut msg = notas.join("; ");
        if resto > 0 {
            msg.push_str(&format!("; e mais {resto}"));
        }
        if msg.is_empty() {
            msg.push_str("sem formas visíveis ou hierarquia circular");
        }
        return Err(format!("nenhum objeto visível pôde virar malha ({msg})"));
    }
    Ok(r.result)
}

impl Reader<'_> {
    fn object(&mut self, path: &Path, name: &str) -> Result<FcObject, String> {
        if !self.docs.contains_key(path) {
            let doc = FcStd::open(&path.to_string_lossy())
                .map_err(|e| format!("{}: {e}", path.display()))?;
            self.docs.insert(path.to_path_buf(), doc);
        }
        self.docs[path]
            .objects
            .iter()
            .find(|o| o.name == name)
            .cloned()
            .ok_or_else(|| format!("objeto '{name}' não encontrado em {}", path.display()))
    }

    /// `alias` mantém o nome da instância, não o da forma compartilhada.
    /// `sub` restringe a malha às faces indicadas por um link.
    fn visit(
        &mut self,
        path: &Path,
        name: &str,
        parent: DMat4,
        force: bool,
        alias: Option<(String, String)>,
        sub: Option<Vec<String>>,
    ) {
        if crate::jobs::cancelada() {
            return;
        }
        if let Err(e) = self.walk(path, name, parent, force, alias, sub) {
            self.result.notes.push(format!("{name}: {e}"));
        }
    }

    fn walk(
        &mut self,
        path: &Path,
        name: &str,
        parent: DMat4,
        force: bool,
        alias: Option<(String, String)>,
        sub: Option<Vec<String>>,
    ) -> Result<(), String> {
        let o = self.object(path, name)?;
        if !force && !o.visible {
            return Ok(());
        }
        let stack_key = (path.to_path_buf(), name.to_string());
        if self.stack.len() >= 128 || !self.stack.insert(stack_key.clone()) {
            return Err("referência circular ou hierarquia profunda demais".into());
        }
        let result = self.expand(path, &o, parent, alias, sub);
        self.stack.remove(&stack_key);
        result
    }

    fn expand(
        &mut self,
        path: &Path,
        o: &FcObject,
        parent: DMat4,
        alias: Option<(String, String)>,
        sub: Option<Vec<String>>,
    ) -> Result<(), String> {
        let (id, label) = alias
            .clone()
            .unwrap_or_else(|| (o.name.clone(), o.label.clone()));
        if let Some(link) = &o.link {
            if !o.scale.is_finite() || o.scale.abs().min_element() < 1e-12 {
                return Err("escala inválida no link".into());
            }
            let source = match &link.file {
                Some(file) => {
                    std::fs::canonicalize(path.parent().unwrap_or(Path::new(".")).join(file))
                        .map_err(|e| format!("arquivo ligado '{file}' indisponível: {e}"))?
                }
                None => path.to_path_buf(),
            };
            let target = self.object(&source, &link.object)?;
            let mut transform = parent * o.placement * DMat4::from_scale(o.scale);
            if !o.link_transform {
                transform *= target.placement.inverse();
            }
            let sub = if link.subelements.is_empty() {
                sub
            } else {
                Some(link.subelements.clone())
            };
            // Um array não é uma forma única: cada elemento é uma instância
            // própria, com o Placement gravado no LinkElement.
            if !o.element_list.is_empty() || o.element_count != 0 {
                if o.element_list.is_empty() {
                    return Err("array de links sem lista de elementos".into());
                }
                for child in &o.element_list {
                    let el = self.object(path, child)?;
                    let child_alias =
                        Some((format!("{id}/{child}"), format!("{label} / {}", el.label)));
                    self.visit(path, child, transform, false, child_alias, sub.clone());
                }
                return Ok(());
            }
            // A instância tem visibilidade própria, mesmo quando a origem está oculta.
            return self.walk(
                &source,
                &link.object,
                transform,
                true,
                Some((id, label)),
                sub,
            );
        }
        if o.type_name.starts_with("App::Link") {
            return Err("link sem objeto de origem".into());
        }
        if let Some(file) = &o.shape_file {
            if self.emitted.contains(&id) {
                return Ok(());
            }
            let faces = match sub {
                Some(names) if !names.is_empty() => Some(tessellate::face_indices(&names)?),
                _ => None,
            };
            let key = MeshKey {
                path: path.to_path_buf(),
                file: file.clone(),
                faces: faces.clone(),
            };
            if !self.meshes.contains_key(&key) {
                let mesh = (|| {
                    let text = self.docs.get_mut(path).unwrap().read_text(file)?;
                    if text.trim().is_empty() {
                        return Err("sem geometria".into());
                    }
                    let b = brep::parse(&text)?;
                    match &faces {
                        Some(faces) => tessellate::tessellate_faces(&b, self.params, faces),
                        None => tessellate::tessellate(&b, self.params),
                    }
                })();
                self.meshes.insert(key.clone(), mesh);
            }
            let t = self.meshes[&key].as_ref().map_err(Clone::clone)?;
            if !t.skipped.is_empty() {
                return Err(format!(
                    "{} face(s) não puderam ser trianguladas; peça incompleta ignorada",
                    t.skipped.len()
                ));
            }
            let mut mesh = t.mesh.clone();
            for v in &mut mesh.verts {
                *v = parent.transform_point3(v.as_dvec3()).as_vec3();
            }
            // Reflexão (escala negativa) inverte a orientação geométrica.
            if parent.determinant() < 0.0 {
                for t in &mut mesh.tris {
                    t.swap(1, 2);
                }
            }
            self.emitted.insert(id.clone());
            self.result.parts.push(FcPart {
                name: id,
                label,
                closed: tessellate::is_closed(&mesh),
                mesh,
            });
            // Body e operação final representam a mesma peça. Não importar os
            // membros do Body de novo, nem vazá-los quando o Body está oculto.
        } else if o.is_container() {
            if sub.is_some() {
                return Err("subelemento aponta para um contêiner sem forma".into());
            }
            let transform = parent * o.placement;
            for child in &o.group {
                let child_alias = alias
                    .as_ref()
                    .map(|(id, label)| (format!("{id}/{child}"), format!("{label} / {child}")));
                self.visit(path, child, transform, false, child_alias, None);
            }
        }
        Ok(())
    }
}
