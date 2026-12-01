//! Exportação 3MF (formato que o Bambu Studio abre direto), em mm.

use crate::solid::Solid;
use std::io::Write;

pub fn to_3mf(solid: &Solid, title: &str) -> Result<Vec<u8>, String> {
    let vs = solid.stl_vertices();
    let mut model = String::with_capacity(vs.len() * 48 + solid.tris.len() * 48 + 512);
    model.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
    );
    model.push_str(&format!(
        "<metadata name=\"Title\">{}</metadata>\n",
        xml_escape(title)
    ));
    model.push_str("<metadata name=\"Application\">modelador3d</metadata>\n");
    model.push_str("<resources>\n<object id=\"1\" type=\"model\">\n<mesh>\n<vertices>\n");
    for v in &vs {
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
    model.push_str("</triangles>\n</mesh>\n</object>\n</resources>\n<build>\n<item objectid=\"1\"/>\n</build>\n</model>\n");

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
        let bytes = to_3mf(&s, "teste").unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut m = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
        assert!(m.contains("unit=\"millimeter\""));
        assert_eq!(m.matches("<triangle ").count(), s.tris.len());
    }
}
