//! Exportação 3MF (formato que o Bambu Studio abre direto), em mm.

use crate::solid::Solid;
use std::io::Write;

/// 3MF do sólido. Com `color`, o objeto leva um material base com essa cor de
/// exibição (`displaycolor`), que visualizadores padrão mostram; o Bambu Studio
/// pode preferir o filamento escolhido nele.
/// Atalho para uma peça só (usado nos testes e na linha de comando).
pub fn to_3mf(solid: &Solid, title: &str, color: Option<[u8; 3]>) -> Result<Vec<u8>, String> {
    to_3mf_parts(&[(title, solid, color)], title)
}

/// O que entra na exportação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ExportScope {
    /// Só a caixa (ou a peça desenhada), como sempre foi.
    #[default]
    Box,
    /// A caixa já combinada com os objetos (cortes e fusões), mais os objetos soltos.
    Combination,
    /// Só os objetos importados (os selecionados, ou todos se nada estiver selecionado).
    Objects,
}

impl ExportScope {
    pub const ALL: [ExportScope; 3] = [
        ExportScope::Box,
        ExportScope::Combination,
        ExportScope::Objects,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportScope::Box => "Só a caixa",
            ExportScope::Combination => "Caixa combinada + objetos",
            ExportScope::Objects => "Só os objetos",
        }
    }
}

/// Junta várias peças numa malha só (para o STL, que tem um único objeto).
pub fn merge(parts: &[&Solid]) -> Solid {
    let mut out = Solid {
        verts: vec![],
        tris: vec![],
        edges: vec![],
    };
    for p in parts {
        let base = out.verts.len() as u32;
        out.verts.extend(p.verts.iter().copied());
        out.tris.extend(
            p.tris
                .iter()
                .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
        );
        out.edges
            .extend(p.edges.iter().map(|e| [e[0] + base, e[1] + base]));
    }
    out
}

/// 3MF com um objeto por peça `(nome, sólido, cor)`; as peças com cor ganham
/// um material base (`displaycolor`) cada uma.
pub fn to_3mf_parts(
    parts: &[(&str, &Solid, Option<[u8; 3]>)],
    title: &str,
) -> Result<Vec<u8>, String> {
    if parts.is_empty() {
        return Err("Nada para exportar.".into());
    }
    let total: usize = parts.iter().map(|p| p.1.verts.len() + p.1.tris.len()).sum();
    let mut model = String::with_capacity(total * 48 + 512);
    model.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
    );
    model.push_str(&format!(
        "<metadata name=\"Title\">{}</metadata>\n",
        xml_escape(title)
    ));
    model.push_str("<metadata name=\"Application\">modelador3d</metadata>\n");
    model.push_str("<resources>\n");
    let colored: Vec<&(&str, &Solid, Option<[u8; 3]>)> =
        parts.iter().filter(|p| p.2.is_some()).collect();
    if !colored.is_empty() {
        model.push_str("<basematerials id=\"1\">\n");
        for (name, _, c) in &colored {
            let [r, g, b] = c.unwrap();
            model.push_str(&format!(
                "<base name=\"{}\" displaycolor=\"#{r:02X}{g:02X}{b:02X}\"/>\n",
                xml_escape(name)
            ));
        }
        model.push_str("</basematerials>\n");
    }
    // com materiais o id 1 é a lista deles; os objetos começam em 2
    let first_id = if colored.is_empty() { 1 } else { 2 };
    let mut ids = vec![];
    let mut next_color = 0;
    for (k, (name, solid, color)) in parts.iter().enumerate() {
        let id = first_id + k;
        ids.push(id);
        if color.is_some() {
            model.push_str(&format!(
                "<object id=\"{id}\" name=\"{}\" pid=\"1\" pindex=\"{next_color}\" type=\"model\">\n<mesh>\n<vertices>\n",
                xml_escape(name)
            ));
            next_color += 1;
        } else {
            model.push_str(&format!(
                "<object id=\"{id}\" name=\"{}\" type=\"model\">\n<mesh>\n<vertices>\n",
                xml_escape(name)
            ));
        }
        for v in solid.stl_vertices() {
            model.push_str(&format!(
                "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>\n",
                v.x, v.y, v.z
            ));
        }
        model.push_str("</vertices>\n<triangles>\n");
        for t in &solid.tris {
            model.push_str(&format!(
                "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
                t[0], t[1], t[2]
            ));
        }
        model.push_str("</triangles>\n</mesh>\n</object>\n");
    }
    model.push_str("</resources>\n<build>\n");
    for id in ids {
        model.push_str(&format!("<item objectid=\"{id}\"/>\n"));
    }
    model.push_str("</build>\n</model>\n");

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
        <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\n\
        </Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
        <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>";

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in [
            ("[Content_Types].xml", content_types),
            ("_rels/.rels", rels),
            ("3D/3dmodel.model", model.as_str()),
        ] {
            zip.start_file(name, opts).map_err(|e| e.to_string())?;
            zip.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf.into_inner())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::*;
    use crate::solid::{BuildOpts, build};
    use glam::Vec2;

    #[test]
    fn gera_zip_valido_com_o_modelo() {
        let mut sk = Sketches::default();
        sk.view_mut(ViewKind::Front).push(Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(10.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        ));
        let s = build(&sk, BuildOpts::default()).unwrap();
        let bytes = to_3mf(&s, "teste", None).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut m = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
        assert!(m.contains("unit=\"millimeter\""));
        assert_eq!(m.matches("<triangle ").count(), s.tris.len());
        assert!(!m.contains("basematerials"), "sem cor, sem material");
        assert!(m.contains("<item objectid=\"1\"/>"));
    }

    #[test]
    fn cor_vira_material_base_com_displaycolor() {
        let mut sk = Sketches::default();
        for v in [ViewKind::Front, ViewKind::Top] {
            sk.view_mut(v).push(Shape::new(
                Geometry::Rect {
                    min: Vec2::new(0.0, -10.0),
                    max: Vec2::new(10.0, 0.0),
                    corner: Corner::default(),
                },
                Op::Add,
            ));
        }
        let s = build(&sk, BuildOpts::default()).unwrap();
        let bytes = to_3mf(&s, "Caixa & tampa", Some([125, 170, 235])).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut m = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
        assert!(m.contains("displaycolor=\"#7DAAEB\""), "{m}");
        assert!(m.contains("<basematerials id=\"1\">"));
        assert!(m.contains("<object id=\"2\" name=\"Caixa &amp; tampa\" pid=\"1\" pindex=\"0\""));
        assert!(
            m.contains("<item objectid=\"2\"/>"),
            "o item aponta o objeto colorido"
        );
        assert!(m.contains("Caixa &amp; tampa"), "nome escapado");
        assert_eq!(m.matches("<triangle ").count(), s.tris.len());
    }

    fn bloco(l: f32) -> Solid {
        let mut sk = Sketches::default();
        for v in [ViewKind::Front, ViewKind::Top] {
            sk.view_mut(v).push(Shape::new(
                Geometry::Rect {
                    min: Vec2::new(0.0, -l),
                    max: Vec2::new(l, 0.0),
                    corner: Corner::default(),
                },
                Op::Add,
            ));
        }
        build(&sk, BuildOpts::default()).unwrap()
    }

    fn ler_modelo(bytes: Vec<u8>) -> String {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut m = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
        m
    }

    #[test]
    fn varias_pecas_viram_varios_objetos_com_suas_cores() {
        let (a, b, c) = (bloco(10.0), bloco(5.0), bloco(3.0));
        let bytes = to_3mf_parts(
            &[
                ("Caixa", &a, Some([10, 20, 30])),
                ("Sensor", &b, None),
                ("Placa", &c, Some([200, 100, 50])),
            ],
            "conjunto",
        )
        .unwrap();
        let m = ler_modelo(bytes);
        assert_eq!(m.matches("<object ").count(), 3);
        assert_eq!(m.matches("<item ").count(), 3);
        assert_eq!(m.matches("<base ").count(), 2, "só as peças coloridas");
        assert!(m.contains("pid=\"1\" pindex=\"0\"") && m.contains("pindex=\"1\""));
        assert_eq!(
            m.matches("<triangle ").count(),
            a.tris.len() + b.tris.len() + c.tris.len()
        );
        assert!(
            m.contains("name=\"Sensor\" type=\"model\""),
            "sem cor, sem pid"
        );
        // os ids dos itens apontam objetos que existem (2, 3 e 4)
        for id in [2, 3, 4] {
            assert!(m.contains(&format!("<item objectid=\"{id}\"/>")), "{id}");
        }
        assert!(to_3mf_parts(&[], "x").is_err());
    }

    #[test]
    fn juntar_pecas_soma_malhas_sem_misturar_indices() {
        let (a, b) = (bloco(10.0), bloco(5.0));
        let j = merge(&[&a, &b]);
        assert_eq!(j.verts.len(), a.verts.len() + b.verts.len());
        assert_eq!(j.tris.len(), a.tris.len() + b.tris.len());
        assert!(
            j.tris
                .iter()
                .flatten()
                .all(|i| (*i as usize) < j.verts.len())
        );
        assert!((j.volume().abs() - (a.volume().abs() + b.volume().abs())).abs() < 0.5);
    }
}
