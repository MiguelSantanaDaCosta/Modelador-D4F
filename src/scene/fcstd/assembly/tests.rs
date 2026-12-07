use super::*;
use glam::Vec3;
use std::io::Write;

const CUBE: &str = include_str!("../fixtures/cubo.brp");
const SHAPE: &str = r#"<Property name="Shape"><Part file="cube.brp"/></Property>"#;
const PLACEMENT: &str =
    r#"<Property name="Placement"><PropertyPlacement Px="20.5" Pz="28"/></Property>"#;
const HIDDEN: &str = r#"<Property name="Visibility"><Bool value="false"/></Property>"#;

struct Files(PathBuf);
impl Files {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("fcstd-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, objects: &[(&str, &str, String)]) -> PathBuf {
        let mut xml = String::from("<Document><Objects>");
        for (name, typ, _) in objects {
            xml += &format!(r#"<Object name="{name}" type="{typ}"/>"#);
        }
        xml += "</Objects><ObjectData>";
        for (name, _, props) in objects {
            xml += &format!(r#"<Object name="{name}"><Properties>{props}</Properties></Object>"#);
        }
        xml += "</ObjectData></Document>";
        let path = self.0.join(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, content) in [("Document.xml", xml.as_str()), ("cube.brp", CUBE)] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn group(names: &[&str]) -> String {
    format!(
        r#"<Property name="Group"><LinkList>{}</LinkList></Property>"#,
        names
            .iter()
            .map(|s| format!(r#"<Link value="{s}"/>"#))
            .collect::<String>()
    )
}

fn bounds(p: &FcPart) -> (Vec3, Vec3) {
    p.mesh.verts.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), v| (lo.min(*v), hi.max(*v)),
    )
}

#[test]
fn pais_posicionam_o_body_sem_duplicar_a_forma_ou_vazar_filhos_ocultos() {
    let files = Files::new("hierarquia");
    let path = files.write("assembly.FCStd", &[
        ("Assembly", "Assembly::AssemblyObject", format!("{}{}", group(&["Body"]),
            r#"<Property name="Placement"><PropertyPlacement Px="100" Q2="0.7071067811865476" Q3="0.7071067811865476"/></Property>"#)),
        ("Body", "PartDesign::Body", format!("{SHAPE}{PLACEMENT}{}", group(&["Pad"]))),
        ("Pad", "PartDesign::Pad", SHAPE.into()),
        ("Hidden", "App::Part", format!("{HIDDEN}{}", group(&["HiddenShape"]))),
        ("HiddenShape", "Part::Feature", SHAPE.into()),
    ]);
    let r = read(path.to_str().unwrap(), &TessParams::default()).unwrap();
    assert_eq!(r.parts.len(), 1, "{:?}", r.notes);
    assert_eq!(r.parts[0].name, "Body");
    let (lo, hi) = bounds(&r.parts[0]);
    assert!((lo - Vec3::new(88.0, 20.5, 28.0)).length() < 1e-4, "{lo:?}");
    assert!(
        (hi - Vec3::new(100.0, 23.0, 30.5)).length() < 1e-4,
        "{hi:?}"
    );
}

#[test]
fn links_externos_preservam_rotacao_escala_reflexao_e_link_transform() {
    let files = Files::new("links");
    files.write(
        "origem.FCStd",
        &[(
            "Source",
            "Part::Feature",
            format!("{SHAPE}{PLACEMENT}{HIDDEN}"),
        )],
    );
    let link =
        r#"<Property name="LinkedObject"><XLink file="origem.FCStd" name="Source"/></Property>"#;
    let path = files.write("assembly.FCStd", &[
        ("Reflected", "App::Link", format!("{link}{}",
            r#"<Property name="LinkTransform"><Bool value="false"/></Property>
            <Property name="Placement"><PropertyPlacement Px="50" Py="20" Q2="0.7071067811865476" Q3="0.7071067811865476"/></Property>
            <Property name="LinkPlacement"><PropertyPlacement Px="999"/></Property>
            <Property name="Scale"><Float value="9"/></Property>
            <Property name="ScaleVector"><PropertyVector valueX="-2" valueY="3" valueZ="1"/></Property>"#)),
        ("Transformed", "App::Link", format!("{link}{}",
            r#"<Property name="LinkTransform"><Bool value="true"/></Property>
            <Property name="LinkPlacement"><PropertyPlacement Px="100"/></Property>"#)),
    ]);
    let r = read(path.to_str().unwrap(), &TessParams::default()).unwrap();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    assert_eq!(r.parts.len(), 2);
    let (lo, hi) = bounds(&r.parts[0]);
    assert!((lo - Vec3::new(14.0, 15.0, 0.0)).length() < 1e-4, "{lo:?}");
    assert!((hi - Vec3::new(50.0, 20.0, 2.5)).length() < 1e-4, "{hi:?}");
    assert!(r.parts[0].closed);
    let v = crate::objects::signed_volume(&r.parts[0].mesh);
    assert!((v - 450.0).abs() < 1e-3, "{v}");
    let (lo, _) = bounds(&r.parts[1]);
    assert!((lo - Vec3::new(120.5, 0.0, 28.0)).length() < 1e-4, "{lo:?}");
}

#[test]
fn array_de_links_instancia_cada_elemento_com_seu_placement() {
    let files = Files::new("array");
    let path = files.write(
        "array.FCStd",
        &[
            ("Box", "Part::Feature", format!("{SHAPE}{HIDDEN}")),
            (
                "Array",
                "App::Link",
                r#"<Property name="LinkedObject"><XLink file="" name="Box"/></Property>
                <Property name="LinkTransform"><Bool value="true"/></Property>
                <Property name="LinkPlacement"><PropertyPlacement Px="100"/></Property>
                <Property name="ElementCount"><Integer value="2"/></Property>
                <Property name="ElementList"><LinkList><Link value="Array_i0"/><Link value="Array_i1"/></LinkList></Property>"#
                    .into(),
            ),
            (
                "Array_i0",
                "App::LinkElement",
                r#"<Property name="LinkedObject"><XLink file="" name="Box"/></Property>
                <Property name="Placement"><PropertyPlacement Px="0"/></Property>"#
                    .into(),
            ),
            (
                "Array_i1",
                "App::LinkElement",
                r#"<Property name="LinkedObject"><XLink file="" name="Box"/></Property>
                <Property name="Placement"><PropertyPlacement Px="5"/></Property>"#
                    .into(),
            ),
        ],
    );
    let r = read(path.to_str().unwrap(), &TessParams::default()).unwrap();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    assert_eq!(r.parts.len(), 2, "{:?}", r.notes);
    assert_eq!(r.parts[0].name, "Array/Array_i0");
    assert_eq!(r.parts[1].name, "Array/Array_i1");
    assert!(r.parts.iter().all(|p| p.closed));
    let (lo0, _) = bounds(&r.parts[0]);
    let (lo1, _) = bounds(&r.parts[1]);
    assert!((lo1.x - lo0.x - 5.0).abs() < 1e-4, "{lo0:?} {lo1:?}");
}

#[test]
fn link_com_subelemento_importa_apenas_as_faces_indicadas() {
    let files = Files::new("subelemento");
    let path = files.write(
        "sub.FCStd",
        &[
            ("Box", "Part::Feature", format!("{SHAPE}{HIDDEN}")),
            (
                "FaceLink",
                "App::Link",
                r#"<Property name="LinkedObject"><XLink file="" name="Box" sub="Face1"/></Property>"#
                    .into(),
            ),
        ],
    );
    let r = read(path.to_str().unwrap(), &TessParams::default()).unwrap();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    assert_eq!(r.parts.len(), 1, "{:?}", r.notes);
    let p = &r.parts[0];
    assert_eq!(p.name, "FaceLink");
    assert!(!p.closed);
    let (lo, hi) = bounds(p);
    assert!((lo.x - hi.x).abs() < 1e-4, "{lo:?}..{hi:?}");
    assert!(hi.y - lo.y > 1.0 && hi.z - lo.z > 1.0, "{lo:?}..{hi:?}");
}

#[test]
fn link_com_subelemento_invalido_gera_aviso_e_nao_importa_a_peca() {
    let files = Files::new("subelemento-invalido");
    let path = files.write(
        "sub.FCStd",
        &[
            ("Box", "Part::Feature", format!("{SHAPE}{HIDDEN}")),
            (
                "Aresta",
                "App::Link",
                r#"<Property name="LinkedObject"><XLink file="" name="Box" sub="Edge1"/></Property>"#
                    .into(),
            ),
            (
                "ForaDaFaixa",
                "App::Link",
                r#"<Property name="LinkedObject"><XLink file="" name="Box" sub="Face99"/></Property>"#
                    .into(),
            ),
        ],
    );
    let r = read(path.to_str().unwrap(), &TessParams::default());
    assert!(r.is_err());
    let notes = r.err().unwrap();
    assert!(notes.contains("Edge1"), "{notes}");
    assert!(
        notes.contains("Face99") || notes.contains("face 99"),
        "{notes}"
    );
}

#[test]
fn link_interno_para_grupo_instancia_os_filhos_e_avisa_origem_ausente_e_ciclo() {
    let files = Files::new("erros");
    let path = files.write("assembly.FCStd", &[
        ("Group", "App::Part", format!("{HIDDEN}{}", group(&["Source"]))),
        ("Source", "Part::Feature", SHAPE.into()),
        ("Instance", "App::Link", r#"<Property name="LinkedObject"><Link value="Group"/></Property>"#.into()),
        ("Missing", "App::Link", r#"<Property name="LinkedObject"><XLink file="ausente.FCStd" name="Source"/></Property>"#.into()),
        ("Cycle", "App::Link", r#"<Property name="LinkedObject"><Link value="Cycle"/></Property>"#.into()),
    ]);
    let r = read(path.to_str().unwrap(), &TessParams::default()).unwrap();
    assert_eq!(r.parts.len(), 1);
    assert_eq!(r.parts[0].name, "Instance/Source");
    assert!(r.notes.iter().any(|s| s.contains("ausente.FCStd")));
    assert!(r.notes.iter().any(|s| s.contains("circular")));
}
