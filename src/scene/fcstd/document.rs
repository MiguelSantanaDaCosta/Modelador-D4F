//! Contêiner `.FCStd` (um zip) e seu `Document.xml`: lista os objetos com
//! rótulo, visibilidade e o arquivo da forma (`*.brp`).

use std::io::Read;

/// Um objeto do documento FreeCAD.
#[derive(Clone, Debug, PartialEq)]
pub struct FcObject {
    /// Nome interno (único no documento).
    pub name: String,
    /// Tipo (ex.: `Part::Cut`, `PartDesign::Body`).
    pub type_name: String,
    /// Rótulo mostrado ao usuário.
    pub label: String,
    pub visible: bool,
    /// Arquivo do BREP dentro do zip, se o objeto tem forma.
    pub shape_file: Option<String>,
}

/// Lê os objetos de um `Document.xml`.
pub fn parse_document(xml: &str) -> Result<Vec<FcObject>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("Document.xml inválido: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Document" {
        return Err("não é um documento FreeCAD (falta <Document>)".into());
    }
    // tipos, na lista <Objects>
    let mut types = std::collections::HashMap::new();
    if let Some(objs) = root.children().find(|n| n.has_tag_name("Objects")) {
        for o in objs.children().filter(|n| n.has_tag_name("Object")) {
            if let (Some(n), Some(t)) = (o.attribute("name"), o.attribute("type")) {
                types.insert(n.to_string(), t.to_string());
            }
        }
    }
    let data = root
        .children()
        .find(|n| n.has_tag_name("ObjectData"))
        .ok_or("o documento não tem <ObjectData>")?;
    let mut out = vec![];
    for o in data.children().filter(|n| n.has_tag_name("Object")) {
        let Some(name) = o.attribute("name") else {
            continue;
        };
        let mut label = name.to_string();
        let mut visible = true;
        let mut shape_file = None;
        let props = o.children().find(|n| n.has_tag_name("Properties"));
        for p in props
            .iter()
            .flat_map(|p| p.children())
            .filter(|n| n.has_tag_name("Property"))
        {
            match p.attribute("name") {
                Some("Label") => {
                    if let Some(v) = p
                        .children()
                        .find(|n| n.has_tag_name("String"))
                        .and_then(|n| n.attribute("value"))
                    {
                        label = v.to_string();
                    }
                }
                Some("Visibility") => {
                    if let Some(v) = p
                        .children()
                        .find(|n| n.has_tag_name("Bool"))
                        .and_then(|n| n.attribute("value"))
                    {
                        visible = v == "true";
                    }
                }
                Some("Shape") => {
                    shape_file = p
                        .children()
                        .find(|n| n.has_tag_name("Part"))
                        .and_then(|n| n.attribute("file"))
                        .filter(|f| !f.is_empty())
                        .map(str::to_string);
                }
                _ => {}
            }
        }
        out.push(FcObject {
            type_name: types.get(name).cloned().unwrap_or_default(),
            name: name.to_string(),
            label,
            visible,
            shape_file,
        });
    }
    Ok(out)
}

/// Arquivo `.FCStd` aberto.
pub struct FcStd {
    zip: zip::ZipArchive<std::io::Cursor<Vec<u8>>>,
    pub objects: Vec<FcObject>,
}

impl FcStd {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|e| format!("não é um arquivo FCStd (zip inválido): {e}"))?;
        let xml = {
            let mut f = zip
                .by_name("Document.xml")
                .map_err(|_| "o FCStd não tem Document.xml".to_string())?;
            let mut s = String::new();
            f.read_to_string(&mut s).map_err(|e| e.to_string())?;
            s
        };
        let objects = parse_document(&xml)?;
        Ok(FcStd { zip, objects })
    }

    pub fn open(path: &str) -> Result<Self, String> {
        let bytes =
            std::fs::read(path).map_err(|e| format!("não foi possível ler o arquivo: {e}"))?;
        Self::from_bytes(bytes)
    }

    /// Texto de um arquivo interno (ex.: um BREP). Vazio se o arquivo está vazio.
    pub fn read_text(&mut self, name: &str) -> Result<String, String> {
        let mut f = self
            .zip
            .by_name(name)
            .map_err(|_| format!("arquivo '{name}' não está no FCStd"))?;
        let mut b = vec![];
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    /// Objetos visíveis que têm forma.
    pub fn visible_shapes(&self) -> Vec<&FcObject> {
        self.objects
            .iter()
            .filter(|o| o.visible && o.shape_file.is_some())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const XML: &str = r#"<?xml version='1.0' encoding='utf-8'?>
<Document SchemaVersion="4">
  <Objects Count="3">
    <Object type="Part::Box" name="Box" id="1"/>
    <Object type="Sketcher::SketchObject" name="Sketch" id="2"/>
    <Object type="Part::Cut" name="Cut" id="3"/>
  </Objects>
  <ObjectData Count="3">
    <Object name="Box"><Properties Count="2">
      <Property name="Label" type="App::PropertyString"><String value="Caixa base"/></Property>
      <Property name="Shape" type="Part::PropertyPartShape"><Part ElementMap="0.4" file="Box.Shape.brp"/></Property>
      <Property name="Visibility" type="App::PropertyBool"><Bool value="false"/></Property>
    </Properties></Object>
    <Object name="Sketch"><Properties Count="1">
      <Property name="Label" type="App::PropertyString"><String value="Esboço"/></Property>
    </Properties></Object>
    <Object name="Cut"><Properties Count="3">
      <Property name="Label" type="App::PropertyString"><String value="Resultado"/></Property>
      <Property name="Shape" type="Part::PropertyPartShape"><Part file="Cut.Shape.brp"/></Property>
      <Property name="Visibility" type="App::PropertyBool"><Bool value="true"/></Property>
    </Properties></Object>
  </ObjectData>
</Document>"#;

    fn zip_com(arquivos: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, c) in arquivos {
                z.start_file(*n, o).unwrap();
                z.write_all(c.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn le_objetos_com_tipo_rotulo_visibilidade_e_forma() {
        let o = parse_document(XML).unwrap();
        assert_eq!(o.len(), 3);
        assert_eq!(o[0].type_name, "Part::Box");
        assert_eq!(o[0].label, "Caixa base");
        assert!(!o[0].visible);
        assert_eq!(o[0].shape_file.as_deref(), Some("Box.Shape.brp"));
        // sem a propriedade Visibility o objeto conta como visível; sem forma, sem arquivo
        assert_eq!(o[1].label, "Esboço");
        assert!(o[1].visible && o[1].shape_file.is_none());
        assert!(o[2].visible);
    }

    #[test]
    fn so_os_visiveis_com_forma_entram() {
        let f = FcStd::from_bytes(zip_com(&[
            ("Document.xml", XML),
            ("Cut.Shape.brp", "conteudo"),
        ]))
        .unwrap();
        let v = f.visible_shapes();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "Cut");
    }

    #[test]
    fn le_arquivos_internos_e_recusa_zip_ruim() {
        let mut f = FcStd::from_bytes(zip_com(&[
            ("Document.xml", XML),
            ("Cut.Shape.brp", "texto do brep"),
        ]))
        .unwrap();
        assert_eq!(f.read_text("Cut.Shape.brp").unwrap(), "texto do brep");
        assert!(
            f.read_text("nao-existe.brp")
                .unwrap_err()
                .contains("não está")
        );
        assert!(FcStd::from_bytes(b"isto nao e um zip".to_vec()).is_err());
        assert!(
            FcStd::from_bytes(zip_com(&[("outro.txt", "x")]))
                .err()
                .unwrap()
                .contains("Document.xml")
        );
        assert!(parse_document("<Outro/>").unwrap_err().contains("Document"));
        assert!(parse_document("<<<").is_err());
    }
}
