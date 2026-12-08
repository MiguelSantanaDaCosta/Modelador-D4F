//! Contêiner `.FCStd` (um zip) e seu `Document.xml`: lista os objetos com
//! rótulo, visibilidade e o arquivo da forma (`*.brp`).

use crate::safeio::{MAX_ENTRADA_ZIP, MAX_MODELO, ler_de};
use glam::{DMat4, DQuat, DVec3};

#[derive(Clone, Debug, PartialEq)]
pub struct FcLink {
    pub file: Option<String>,
    pub object: String,
    /// Faces ou outros subelementos do objeto ligado (ex.: `Face1`).
    pub subelements: Vec<String>,
}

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
    pub placement: DMat4,
    pub group: Vec<String>,
    pub link: Option<FcLink>,
    pub link_transform: bool,
    pub scale: DVec3,
    pub element_count: usize,
    /// Elementos de um link em array (`ElementList`), na ordem do FreeCAD.
    pub element_list: Vec<String>,
}

impl FcObject {
    pub fn is_container(&self) -> bool {
        matches!(
            self.type_name.as_str(),
            "App::Part"
                | "Assembly::AssemblyObject"
                | "App::DocumentObjectGroup"
                | "PartDesign::Body"
        )
    }
}

fn placement(n: roxmltree::Node<'_, '_>) -> Result<DMat4, String> {
    let num = |key, default| -> Result<f64, String> {
        let v = n
            .attribute(key)
            .map_or(Ok(default), str::parse::<f64>)
            .map_err(|_| format!("posição inválida: {key}"))?;
        if v.is_finite() {
            Ok(v)
        } else {
            Err(format!("posição não finita: {key}"))
        }
    };
    let q = DQuat::from_xyzw(
        num("Q0", 0.0)?,
        num("Q1", 0.0)?,
        num("Q2", 0.0)?,
        num("Q3", 1.0)?,
    );
    if q.length_squared() < 1e-20 {
        return Err("rotação inválida no documento".into());
    }
    Ok(DMat4::from_rotation_translation(
        q.normalize(),
        DVec3::new(num("Px", 0.0)?, num("Py", 0.0)?, num("Pz", 0.0)?),
    ))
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
        let mut transform = DMat4::IDENTITY;
        let mut link_placement = None;
        let mut group = vec![];
        let mut link = None;
        // Em FreeCAD, `linkTransform()` vale true quando a propriedade não existe.
        let mut link_transform = true;
        let mut scale = 1.0;
        let mut scale_vector = None;
        let mut element_count = 0;
        let mut element_list = vec![];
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
                        visible = v == "true" || v == "1";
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
                Some("Placement" | "LinkPlacement") => {
                    if let Some(n) = p.children().find(|n| n.has_tag_name("PropertyPlacement")) {
                        let t = placement(n)?;
                        if p.attribute("name") == Some("LinkPlacement") {
                            link_placement = Some(t);
                        } else {
                            transform = t;
                        }
                    }
                }
                Some("Group") => {
                    group = p
                        .descendants()
                        .filter(|n| n.has_tag_name("Link"))
                        .filter_map(|n| n.attribute("value"))
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                Some("LinkedObject") => {
                    if let Some(n) = p
                        .children()
                        .find(|n| n.has_tag_name("Link") || n.has_tag_name("XLink"))
                    {
                        if let Some(name) = n
                            .attribute("value")
                            .or_else(|| n.attribute("name"))
                            .filter(|s| !s.is_empty())
                        {
                            let mut subelements: Vec<String> = n
                                .attribute("sub")
                                .filter(|s| !s.is_empty())
                                .into_iter()
                                .flat_map(|s| s.split(','))
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                                .collect();
                            subelements.extend(
                                n.descendants()
                                    .filter(|s| s.has_tag_name("Sub"))
                                    .filter_map(|s| s.attribute("value"))
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string),
                            );
                            link = Some(FcLink {
                                file: n
                                    .attribute("file")
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string),
                                object: name.to_string(),
                                subelements,
                            });
                        }
                    }
                }
                Some("LinkTransform") => {
                    link_transform = p.children().any(|n| {
                        n.has_tag_name("Bool") && matches!(n.attribute("value"), Some("true" | "1"))
                    });
                }
                Some("Scale") => {
                    if let Some(v) = p
                        .children()
                        .find(|n| n.has_tag_name("Float"))
                        .and_then(|n| n.attribute("value"))
                    {
                        scale = v.parse::<f64>().map_err(|_| "escala inválida")?;
                    }
                }
                Some("ScaleVector") => {
                    if let Some(n) = p.children().find(|n| n.has_tag_name("PropertyVector")) {
                        let mut v = [1.0; 3];
                        for (i, key) in ["valueX", "valueY", "valueZ"].into_iter().enumerate() {
                            v[i] = n
                                .attribute(key)
                                .unwrap_or("1")
                                .parse::<f64>()
                                .map_err(|_| "escala inválida")?;
                        }
                        scale_vector = Some(DVec3::from_array(v));
                    }
                }
                Some("ElementCount") => {
                    element_count = p
                        .children()
                        .find(|n| n.has_tag_name("Integer"))
                        .and_then(|n| n.attribute("value"))
                        .unwrap_or("0")
                        .parse()
                        .map_err(|_| "quantidade inválida de instâncias")?;
                }
                Some("ElementList") => {
                    element_list = p
                        .descendants()
                        .filter(|n| n.has_tag_name("Link"))
                        .filter_map(|n| n.attribute("value"))
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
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
            placement: if link_transform {
                link_placement.unwrap_or(transform)
            } else {
                transform
            },
            group,
            link,
            link_transform,
            scale: scale_vector.unwrap_or(DVec3::splat(scale)),
            element_count,
            element_list,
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
            String::from_utf8(ler_de(&mut f, MAX_ENTRADA_ZIP)?)
                .map_err(|_| "Document.xml não é UTF-8".to_string())?
        };
        let mut objects = parse_document(&xml)?;
        // Documentos antigos guardam Visibility apenas no GuiDocument.xml.
        if let Ok(mut gui) = zip.by_name("GuiDocument.xml") {
            let text = String::from_utf8_lossy(&ler_de(&mut gui, MAX_ENTRADA_ZIP)?).into_owned();
            let doc = roxmltree::Document::parse(&text)
                .map_err(|e| format!("GuiDocument.xml inválido: {e}"))?;
            for vp in doc.descendants().filter(|n| n.has_tag_name("ViewProvider")) {
                if let Some(o) = objects
                    .iter_mut()
                    .find(|o| Some(o.name.as_str()) == vp.attribute("name"))
                {
                    for p in vp.descendants().filter(|n| {
                        n.has_tag_name("Property") && n.attribute("name") == Some("Visibility")
                    }) {
                        if let Some(v) = p
                            .children()
                            .find(|n| n.has_tag_name("Bool"))
                            .and_then(|n| n.attribute("value"))
                        {
                            o.visible = matches!(v, "true" | "1");
                        }
                    }
                }
            }
        }
        Ok(FcStd { zip, objects })
    }

    pub fn open(path: &str) -> Result<Self, String> {
        let bytes = crate::safeio::ler(path, MAX_MODELO)
            .map_err(|e| format!("não foi possível ler o arquivo: {e}"))?;
        Self::from_bytes(bytes)
    }

    /// Texto de um arquivo interno (ex.: um BREP). Vazio se o arquivo está vazio.
    pub fn read_text(&mut self, name: &str) -> Result<String, String> {
        let mut f = self
            .zip
            .by_name(name)
            .map_err(|_| format!("arquivo '{name}' não está no FCStd"))?;
        let b = ler_de(&mut f, MAX_ENTRADA_ZIP)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    /// Objetos visíveis que têm forma.
    /// Usado pelos diagnósticos de BREP isolado; a importação resolve a hierarquia.
    #[cfg(test)]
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

    const XML_HIERARQUIA: &str = r#"<?xml version='1.0' encoding='utf-8'?>
<Document SchemaVersion="4">
  <Objects Count="4">
    <Object type="App::Part" name="Conjunto" id="1"/>
    <Object type="App::Link" name="Copia" id="2"/>
    <Object type="Part::Box" name="Origem" id="3"/>
    <Object type="Part::Box" name="Solto" id="4"/>
  </Objects>
  <ObjectData Count="4">
    <Object name="Conjunto"><Properties Count="3">
      <Property name="Label" type="App::PropertyString"><String value="Conjunto"/></Property>
      <Property name="Placement" type="App::PropertyPlacement">
        <PropertyPlacement Px="10" Py="20" Pz="30" Q0="0" Q1="0" Q2="0.7071067811865476" Q3="0.7071067811865476"/>
      </Property>
      <Property name="Group" type="App::PropertyLinkList">
        <LinkList count="2"><Link value="Copia"/><Link value="Origem"/></LinkList>
      </Property>
    </Properties></Object>
    <Object name="Copia"><Properties Count="5">
      <Property name="Label" type="App::PropertyString"><String value="Cópia"/></Property>
      <Property name="Placement" type="App::PropertyPlacement">
        <PropertyPlacement Px="1" Py="2" Pz="3"/>
      </Property>
      <Property name="LinkPlacement" type="App::PropertyPlacement">
        <PropertyPlacement Px="5" Py="6" Pz="7" Q0="0" Q1="0" Q2="0" Q3="1"/>
      </Property>
      <Property name="LinkedObject" type="App::PropertyXLink">
        <XLink file="pecas.FCStd" value="Origem" stamp="abc"><Sub value="Face1"/></XLink>
      </Property>
      <Property name="LinkTransform" type="App::PropertyBool"><Bool value="true"/></Property>
    </Properties></Object>
    <Object name="Origem"><Properties Count="2">
      <Property name="Label" type="App::PropertyString"><String value="Origem"/></Property>
      <Property name="Scale" type="App::PropertyFloat"><Float value="2.5"/></Property>
      <Property name="ScaleVector" type="App::PropertyVector">
        <PropertyVector valueX="2" valueY="3" valueZ="4"/>
      </Property>
      <Property name="ElementCount" type="App::PropertyInteger"><Integer value="3"/></Property>
    </Properties></Object>
    <Object name="Solto"><Properties Count="1">
      <Property name="Label" type="App::PropertyString"><String value="Solto"/></Property>
    </Properties></Object>
  </ObjectData>
</Document>"#;

    #[test]
    fn le_placement_link_escala_grupo_e_instancias() {
        let o = parse_document(XML_HIERARQUIA).unwrap();
        let conjunto = &o[0];
        assert!(conjunto.is_container());
        assert_eq!(conjunto.group, ["Copia", "Origem"]);
        let p = conjunto.placement.transform_point3(glam::DVec3::X);
        assert!((p - glam::DVec3::new(10.0, 21.0, 30.0)).length() < 1e-9);

        let copia = &o[1];
        assert!(!copia.is_container());
        // LinkPlacement substitui o Placement da instância.
        assert_eq!(
            copia.placement.transform_point3(glam::DVec3::ZERO),
            glam::DVec3::new(5.0, 6.0, 7.0)
        );
        let link = copia.link.as_ref().unwrap();
        assert_eq!(link.file.as_deref(), Some("pecas.FCStd"));
        assert_eq!(link.object, "Origem");
        assert_eq!(link.subelements, ["Face1"]);
        assert!(copia.link_transform);

        let origem = &o[2];
        assert_eq!(origem.scale, glam::DVec3::new(2.0, 3.0, 4.0));
        assert_eq!(origem.element_count, 3);
        // A escala vetorial tem prioridade sobre a escala uniforme.
        assert_eq!(origem.placement, glam::DMat4::IDENTITY);
        assert_eq!(o[3].scale, glam::DVec3::ONE);
        assert_eq!(o[3].element_count, 0);
        assert!(o[3].link.is_none());
    }

    #[test]
    fn link_transform_decide_entre_placement_e_link_placement() {
        // Sem a propriedade, o FreeCAD considera LinkTransform verdadeiro.
        let sem = XML_HIERARQUIA.replace(
            r#"<Property name="LinkTransform" type="App::PropertyBool"><Bool value="true"/></Property>"#,
            "",
        );
        let copia = &parse_document(&sem).unwrap()[1];
        assert!(copia.link_transform);
        assert_eq!(
            copia.placement.transform_point3(glam::DVec3::ZERO),
            glam::DVec3::new(5.0, 6.0, 7.0)
        );

        let falso = XML_HIERARQUIA.replace(r#"<Bool value="true"/>"#, r#"<Bool value="false"/>"#);
        let copia = &parse_document(&falso).unwrap()[1];
        assert!(!copia.link_transform);
        assert_eq!(
            copia.placement.transform_point3(glam::DVec3::ZERO),
            glam::DVec3::new(1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn recusa_placement_invalido() {
        let xml = XML_HIERARQUIA.replace(r#"Px="10""#, r#"Px="nan""#);
        assert!(parse_document(&xml).unwrap_err().contains("não finita"));
        let xml = XML_HIERARQUIA.replace(
            r#"Q0="0" Q1="0" Q2="0.7071067811865476" Q3="0.7071067811865476""#,
            r#"Q0="0" Q1="0" Q2="0" Q3="0""#,
        );
        assert!(parse_document(&xml).unwrap_err().contains("rotação"));
    }

    #[test]
    fn gui_document_complementa_a_visibilidade() {
        let gui = r#"<?xml version='1.0' encoding='utf-8'?>
<Document SchemaVersion="1">
  <ViewProviderData Count="2">
    <ViewProvider name="Box"><Properties Count="1">
      <Property name="Visibility" type="App::PropertyBool"><Bool value="true"/></Property>
    </Properties></ViewProvider>
    <ViewProvider name="Cut"><Properties Count="1">
      <Property name="Visibility" type="App::PropertyBool"><Bool value="false"/></Property>
    </Properties></ViewProvider>
  </ViewProviderData>
</Document>"#;
        let f =
            FcStd::from_bytes(zip_com(&[("Document.xml", XML), ("GuiDocument.xml", gui)])).unwrap();
        let visivel = |nome: &str| f.objects.iter().find(|o| o.name == nome).unwrap().visible;
        assert!(
            visivel("Box"),
            "o GuiDocument mostra a caixa escondida no documento"
        );
        assert!(
            !visivel("Cut"),
            "o GuiDocument esconde o corte visível no documento"
        );
        assert!(
            visivel("Sketch"),
            "sem entrada no GuiDocument, mantém o documento"
        );
    }

    #[test]
    fn le_array_de_link_e_subelemento_no_atributo_sub() {
        let xml = r#"<Document><Objects>
  <Object type="App::Link" name="Array" id="1"/>
  <Object type="Part::Feature" name="Box" id="2"/>
</Objects><ObjectData>
  <Object name="Array"><Properties>
    <Property name="ElementCount" type="App::PropertyIntegerConstraint"><Integer value="3"/></Property>
    <Property name="ElementList" type="App::PropertyLinkList">
      <LinkList count="3"><Link value="Array_i0"/><Link value="Array_i1"/><Link value="Array_i2"/></LinkList>
    </Property>
    <Property name="LinkedObject" type="App::PropertyXLink">
      <XLink file="" name="Box" sub="Face1"/>
    </Property>
  </Properties></Object>
  <Object name="Box"><Properties/></Object>
</ObjectData></Document>"#;
        let o = parse_document(xml).unwrap();
        assert_eq!(o[0].element_count, 3);
        assert_eq!(o[0].element_list, ["Array_i0", "Array_i1", "Array_i2"]);
        let link = o[0].link.as_ref().unwrap();
        assert_eq!(link.object, "Box");
        assert_eq!(link.subelements, ["Face1"]);
        assert!(o[0].link_transform);
    }

    #[test]
    fn le_varios_subelementos_do_link() {
        let xml = r#"<Document><Objects>
  <Object type="App::Link" name="Link" id="1"/>
  <Object type="Part::Feature" name="Box" id="2"/>
</Objects><ObjectData>
  <Object name="Link"><Properties>
    <Property name="LinkedObject" type="App::PropertyXLink">
      <XLink file="" name="Box" count="2">
        <Sub value="Face1"/><Sub value="Face2"/>
      </XLink>
    </Property>
  </Properties></Object>
  <Object name="Box"><Properties/></Object>
</ObjectData></Document>"#;
        let o = parse_document(xml).unwrap();
        let link = o[0].link.as_ref().unwrap();
        assert_eq!(link.subelements, ["Face1", "Face2"]);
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
