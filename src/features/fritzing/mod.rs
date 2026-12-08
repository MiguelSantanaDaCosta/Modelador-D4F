//! Leitura de peças e projetos do Fritzing.
//!
//! - Peça (.fzp + SVG de PCB): título, tags, família, pacote, tamanho (do SVG) e pinos.
//! - Peça empacotada (.fzpz): zip com o .fzp e os SVGs.
//! - Projeto (.fzz): zip com o .fz (placa, posição/rotação das peças, furos de fixação).
//!
//! O Fritzing NÃO guarda altura das peças: ela é estimada pelo tipo (e fica marcada
//! como estimada para você conferir). Posições vêm da vista PCB (90 dpi).

mod ui;

use crate::mold::{Component, Pin, PlacedMold};
use glam::Vec3;
use roxmltree::Document;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Imagem de uma peça. Fica no disco na biblioteca ou embutida num `.fzpz`.
#[derive(Clone, Debug)]
struct ImageSource {
    path: Option<PathBuf>,
    inline: Option<String>,
}

impl ImageSource {
    fn from_path(path: PathBuf) -> Option<Self> {
        path.is_file().then_some(Self {
            path: Some(path),
            inline: None,
        })
    }

    fn text(&self) -> Option<String> {
        if let Some(s) = &self.inline {
            Some(s.clone())
        } else {
            std::fs::read_to_string(self.path.as_ref()?).ok()
        }
    }
}

/// Vista usada como prévia na escolha de componentes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewKind {
    Breadboard,
    Schematic,
    Icon,
    Pcb,
}

impl PreviewKind {
    pub const ALL: [PreviewKind; 4] = [
        PreviewKind::Breadboard,
        PreviewKind::Schematic,
        PreviewKind::Icon,
        PreviewKind::Pcb,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PreviewKind::Breadboard => "Aparência",
            PreviewKind::Schematic => "Esquema elétrico",
            PreviewKind::Icon => "Ícone",
            PreviewKind::Pcb => "Pegada PCB",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PreviewKind::Breadboard => "Como a peça aparece montada",
            PreviewKind::Schematic => "Símbolo e pinos elétricos",
            PreviewKind::Icon => "Ícone pequeno da biblioteca",
            PreviewKind::Pcb => "Contorno usado para dimensionar a caixa",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            PreviewKind::Breadboard => "breadboard",
            PreviewKind::Schematic => "schematic",
            PreviewKind::Icon => "icon",
            PreviewKind::Pcb => "pcb",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PartInfo {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub family: String,
    pub package: String,
    /// Tamanho da pegada na PCB (largura, profundidade) em mm
    pub size_mm: Option<(f32, f32)>,
    images: HashMap<PreviewKind, ImageSource>,
    /// svgId do pino -> nome do conector
    pin_names: HashMap<String, String>,
    buses: Vec<Vec<String>>,
    haystack: String,
}

#[derive(Default)]
pub struct Index {
    pub parts: Vec<PartInfo>,
    by_id: HashMap<String, usize>,
}

pub struct FzpData {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub family: String,
    pub package: String,
    pub pcb_image: Option<String>,
    pub schematic_image: Option<String>,
    pub breadboard_image: Option<String>,
    pub icon_image: Option<String>,
    pub pin_names: HashMap<String, String>,
    pub buses: Vec<Vec<String>>,
}

// ------------------------------------------------------------------ fzp

pub fn parse_fzp(text: &str) -> Option<FzpData> {
    let doc = Document::parse(text).ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "module" {
        return None;
    }
    let id = root.attribute("moduleId")?.to_string();
    let child_text = |n: roxmltree::Node, name: &str| -> String {
        n.children()
            .find(|c| c.has_tag_name(name))
            .and_then(|c| c.text())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let title = child_text(root, "title");
    let tags = root
        .descendants()
        .filter(|n| n.has_tag_name("tag"))
        .filter_map(|n| n.text())
        .map(|t| t.trim().to_string())
        .collect();
    let prop = |name: &str| -> String {
        root.descendants()
            .find(|n| n.has_tag_name("property") && n.attribute("name") == Some(name))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let view_image = |tag: &str| {
        root.descendants()
            .filter(|n| n.has_tag_name(tag))
            .find_map(|v| v.children().find(|c| c.has_tag_name("layers")))
            .and_then(|l| l.attribute("image"))
            .map(|s| s.to_string())
    };
    let pcb_image = view_image("pcbView");
    let schematic_image = view_image("schematicView");
    let breadboard_image = view_image("breadboardView");
    let icon_image = view_image("iconView");
    let mut pin_names = HashMap::new();
    for c in root
        .descendants()
        .filter(|n| n.has_tag_name("connector") && n.attribute("id").is_some())
    {
        let name = c
            .attribute("name")
            .or(c.attribute("id"))
            .unwrap_or("")
            .to_string();
        for p in c.descendants().filter(|n| n.has_tag_name("p")) {
            if let Some(sid) = p.attribute("svgId") {
                pin_names.insert(sid.to_string(), name.clone());
            }
        }
    }
    let buses = root
        .descendants()
        .filter(|n| n.has_tag_name("bus"))
        .map(|b| {
            b.children()
                .filter_map(|n| n.attribute("connectorId").map(str::to_owned))
                .collect()
        })
        .collect();
    Some(FzpData {
        id,
        title,
        tags,
        family: prop("family"),
        package: prop("package"),
        pcb_image,
        schematic_image,
        breadboard_image,
        icon_image,
        pin_names,
        buses,
    })
}

// ------------------------------------------------------------------ svg

fn tag_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let mut from = 0;
    while let Some(i) = tag[from..].find(&key) {
        let pos = from + i;
        let ok = pos == 0 || tag.as_bytes()[pos - 1].is_ascii_whitespace();
        if ok {
            let start = pos + key.len();
            let end = tag[start..].find('"')? + start;
            return Some(&tag[start..end]);
        }
        from = pos + key.len();
    }
    None
}

fn parse_len(s: &str, illustrator: bool) -> Option<f32> {
    let s = s.trim();
    let end = s
        .find(|c: char| {
            !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E' || c == '+')
        })
        .unwrap_or(s.len());
    let v: f32 = s[..end].parse().ok()?;
    let px = 25.4 / if illustrator { 72.0 } else { 90.0 };
    let f = match s[end..].trim() {
        "in" => 25.4,
        "mm" => 1.0,
        "cm" => 10.0,
        "mil" => 0.0254,
        "pt" => 25.4 / 72.0,
        "pc" => 25.4 / 6.0,
        "" | "px" => px,
        _ => return None,
    };
    Some(v * f)
}

/// Tamanho do SVG em mm, lendo só o começo do arquivo.
pub fn svg_size_mm(head: &str) -> Option<(f32, f32)> {
    let start = head.find("<svg")?;
    let end = head[start..].find('>')? + start;
    // Normaliza apenas as aspas dos atributos; Fritzing aceita ambas.
    let normalized = head[start..end].replace('\'', "\"");
    let tag = normalized.as_str();
    let illustrator = head.contains("Adobe Illustrator");
    let w = tag_attr(tag, "width").and_then(|v| parse_len(v, illustrator));
    let h = tag_attr(tag, "height").and_then(|v| parse_len(v, illustrator));
    match (w, h) {
        (Some(w), Some(h)) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 => Some((w, h)),
        _ => {
            let vb: Vec<f32> = tag_attr(tag, "viewBox")?
                .split([' ', ','])
                .filter_map(|x| x.parse().ok())
                .collect();
            if vb.len() == 4 && vb[2] > 0.0 && vb[3] > 0.0 {
                let px = 25.4 / if illustrator { 72.0 } else { 90.0 };
                Some((vb[2] * px, vb[3] * px))
            } else {
                None
            }
        }
    }
}

fn read_head(path: &Path, n: usize) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; n];
    let got = f.read(&mut buf).ok()?;
    buf.truncate(got);
    Some(String::from_utf8_lossy(&buf).to_string())
}

/// Pinos (círculos/retângulos com id "connectorN...") do SVG de PCB, em mm.
pub fn svg_pins(svg: &str, names: &HashMap<String, String>) -> Vec<Pin> {
    let Ok(doc) = Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    ) else {
        return vec![];
    };
    let Some((w_mm, h_mm)) = svg_size_mm(svg) else {
        return vec![];
    };
    let root = doc.root_element();
    let illustrator = svg.contains("Adobe Illustrator");
    let (sx, sy, ox, oy) = match root.attribute("viewBox").map(|v| {
        v.split([' ', ','])
            .filter_map(|x| x.parse::<f32>().ok())
            .collect::<Vec<_>>()
    }) {
        Some(vb) if vb.len() == 4 && vb[2] > 0.0 && vb[3] > 0.0 => {
            (w_mm / vb[2], h_mm / vb[3], vb[0], vb[1])
        }
        _ => {
            let px = 25.4 / if illustrator { 72.0 } else { 90.0 };
            (px, px, 0.0, 0.0)
        }
    };
    let num = |n: roxmltree::Node, a: &str| {
        n.attribute(a)
            .and_then(|v| v.trim_end_matches("px").parse::<f32>().ok())
    };
    let mut out = vec![];
    for n in doc.descendants().filter(|n| n.is_element()) {
        let Some(id) = n.attribute("id") else {
            continue;
        };
        if !id.starts_with("connector") {
            continue;
        }
        let (cx, cy, d) = match n.tag_name().name() {
            "circle" => match (num(n, "cx"), num(n, "cy"), num(n, "r")) {
                (Some(x), Some(y), Some(r)) => (x, y, 2.0 * r),
                _ => continue,
            },
            "rect" => match (num(n, "x"), num(n, "y"), num(n, "width"), num(n, "height")) {
                (Some(x), Some(y), Some(w), Some(h)) => (x + w / 2.0, y + h / 2.0, w.max(h)),
                _ => continue,
            },
            _ => continue,
        };
        let mut point = glam::Vec2::new(cx, cy);
        // SVG: transformação do elemento, seguida das transformações dos pais.
        for ancestor in n.ancestors() {
            if let Some(t) = ancestor
                .attribute("transform")
                .and_then(|t| t.parse::<svgtypes::Transform>().ok())
            {
                point = glam::Vec2::new(
                    (t.a * point.x as f64 + t.c * point.y as f64 + t.e) as f32,
                    (t.b * point.x as f64 + t.d * point.y as f64 + t.f) as f32,
                );
            }
        }
        let (x, z, d) = ((point.x - ox) * sx, (point.y - oy) * sy, d * sx.max(sy));
        if x < -1.0 || z < -1.0 || x > w_mm + 1.0 || z > h_mm + 1.0 {
            continue;
        }
        let number: String = id["connector".len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let pin_id = format!("connector{number}");
        if out.iter().any(|p: &Pin| p.id == pin_id) {
            continue;
        }
        out.push(Pin {
            id: pin_id,
            name: names.get(id).cloned().unwrap_or_else(|| id.to_string()),
            x,
            z,
            d,
        });
    }
    out
}

// ------------------------------------------------------------------ índice

impl PartInfo {
    fn build(fz: FzpData, images: HashMap<PreviewKind, ImageSource>) -> PartInfo {
        let head = images
            .get(&PreviewKind::Pcb)
            .and_then(|s| match (&s.inline, &s.path) {
                (Some(s), _) => Some(s.clone()),
                (None, Some(p)) => read_head(p, 6000),
                _ => None,
            });
        let size_mm = head.as_deref().and_then(svg_size_mm);
        let haystack = format!(
            "{} {} {} {} {}",
            fz.title,
            fz.tags.join(" "),
            fz.family,
            fz.package,
            fz.id
        )
        .to_lowercase();
        PartInfo {
            id: fz.id,
            title: fz.title,
            tags: fz.tags,
            family: fz.family,
            package: fz.package,
            size_mm,
            images,
            pin_names: fz.pin_names,
            buses: fz.buses,
            haystack,
        }
    }

    fn svg_text(&self) -> Option<String> {
        self.images.get(&PreviewKind::Pcb)?.text()
    }

    /// SVG de uma das vistas do Fritzing, quando disponível.
    pub fn preview_svg(&self, kind: PreviewKind) -> Option<String> {
        self.images.get(&kind)?.text()
    }

    pub fn has_preview(&self, kind: PreviewKind) -> bool {
        self.images.contains_key(&kind)
    }

    /// Nomes dos conectores/pinos, sem repetir e em ordem estável.
    pub fn pin_labels(&self) -> Vec<String> {
        let mut names: Vec<String> = self.pin_names.values().cloned().collect();
        names.sort();
        names.dedup();
        names
    }
}

impl Index {
    pub fn add(&mut self, p: PartInfo) {
        if let Some(&i) = self.by_id.get(&p.id) {
            self.parts[i] = p;
        } else {
            self.by_id.insert(p.id.clone(), self.parts.len());
            self.parts.push(p);
        }
    }

    pub fn get(&self, id: &str) -> Option<&PartInfo> {
        self.by_id.get(id).map(|&i| &self.parts[i])
    }

    /// Todos os termos precisam aparecer (título, tags, família, pacote). Menores títulos primeiro.
    pub fn search(&self, query: &str, limit: usize) -> Vec<usize> {
        let terms: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        let mut hits: Vec<usize> = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.size_mm.is_some() && terms.iter().all(|t| p.haystack.contains(t.as_str()))
            })
            .map(|(i, _)| i)
            .collect();
        hits.sort_by_key(|&i| self.parts[i].title.len());
        hits.truncate(limit);
        hits
    }
}

fn local_images(root: &Path, sub: &str, fz: &FzpData) -> HashMap<PreviewKind, ImageSource> {
    let mut images = HashMap::new();
    for (kind, image) in [
        (PreviewKind::Pcb, &fz.pcb_image),
        (PreviewKind::Schematic, &fz.schematic_image),
        (PreviewKind::Breadboard, &fz.breadboard_image),
        (PreviewKind::Icon, &fz.icon_image),
    ] {
        if let Some(src) = image
            .as_ref()
            .and_then(|img| ImageSource::from_path(root.join("svg").join(sub).join(img)))
        {
            images.insert(kind, src);
        }
    }
    images
}

/// Indexa `core`, `contrib` e `user` da pasta de peças do Fritzing.
pub fn scan(root: &Path) -> Index {
    let mut idx = Index::default();
    for sub in ["core", "contrib", "user"] {
        let Ok(rd) = std::fs::read_dir(root.join(sub)) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "fzp"))
            .collect();
        files.sort();
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else {
                continue;
            };
            let Some(fz) = parse_fzp(&text) else { continue };
            let images = local_images(root, sub, &fz);
            idx.add(PartInfo::build(fz, images));
        }
    }
    // Pacotes adicionados pelo usuário continuam disponíveis na próxima abertura.
    if let Ok(entries) = std::fs::read_dir(root.join("packages")) {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "fzpz")
                && let Ok(parts) = load_fzpz(&entry.path())
            {
                for part in parts {
                    idx.add(part);
                }
            }
        }
    }
    idx
}

pub fn keep_package(path: &Path, root: &Path) -> Result<(), String> {
    use std::hash::{Hash, Hasher};
    let data = crate::safeio::ler(path, crate::safeio::MAX_MODELO)?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hash);
    let dir = root.join("packages");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{:016x}.fzpz", hash.finish())), data)
        .map_err(|e| e.to_string())
}

/// Pasta padrão onde as peças foram extraídas.
pub fn default_parts_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("modelador3d").join("fritzing-parts")
}

// ------------------------------------------------------------------ zips

fn zip_names(z: &mut zip::ZipArchive<std::fs::File>) -> Vec<String> {
    (0..z.len())
        .filter_map(|i| {
            z.by_index(i)
                .ok()
                .and_then(|f| f.name().ok().map(|n| n.to_string()))
        })
        .collect()
}

fn read_zip_entry(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = z.by_name(name).ok()?;
    // 64 MiB bastam para qualquer .fz/.fzp/.svg legítimo; o teto barra zip bombs
    let bytes = crate::safeio::ler_de(&mut f, 64 << 20).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn zip_images(
    z: &mut zip::ZipArchive<std::fs::File>,
    names: &[String],
    fz: &FzpData,
) -> HashMap<PreviewKind, ImageSource> {
    let mut images = HashMap::new();
    for (kind, image) in [
        (PreviewKind::Pcb, &fz.pcb_image),
        (PreviewKind::Schematic, &fz.schematic_image),
        (PreviewKind::Breadboard, &fz.breadboard_image),
        (PreviewKind::Icon, &fz.icon_image),
    ] {
        let Some(img) = image else { continue };
        let base = img.rsplit('/').next().unwrap_or(img).to_lowercase();
        let folder = kind.folder();
        let Some(entry) = names.iter().find(|e| {
            let l = e.to_lowercase();
            l.ends_with(&base) && l.contains(folder)
        }) else {
            continue;
        };
        if let Some(svg) = read_zip_entry(z, entry) {
            images.insert(
                kind,
                ImageSource {
                    path: None,
                    inline: Some(svg),
                },
            );
        }
    }
    images
}

/// Lê peças (.fzp + SVG) que estão dentro de um zip (.fzpz, ou peças customizadas de um .fzz).
fn parts_in_zip(z: &mut zip::ZipArchive<std::fs::File>) -> Vec<PartInfo> {
    let names = zip_names(z);
    let mut out = vec![];
    for n in names.iter().filter(|n| n.to_lowercase().ends_with(".fzp")) {
        let Some(text) = read_zip_entry(z, n) else {
            continue;
        };
        let Some(fz) = parse_fzp(&text) else { continue };
        let images = zip_images(z, &names, &fz);
        out.push(PartInfo::build(fz, images));
    }
    out
}

pub fn load_fzpz(path: &Path) -> Result<Vec<PartInfo>, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let parts = parts_in_zip(&mut z);
    if parts.is_empty() {
        Err("Nenhuma peça (.fzp) encontrada no arquivo".into())
    } else {
        Ok(parts)
    }
}

// ------------------------------------------------------------------ componentes

/// Altura estimada (mm acima da placa) pelo tipo de peça. O Fritzing não informa altura.
pub fn guess_height(title: &str, family: &str, package: &str) -> f32 {
    let t = format!("{title} {family} {package}").to_lowercase();
    let has = |ks: &[&str]| ks.iter().any(|k| t.contains(k));
    if has(&["electrolytic", "eletrol"]) {
        11.0
    } else if has(&["relay"]) {
        15.5
    } else if has(&["barrel", "dc jack", "power jack"]) {
        11.0
    } else if has(&["usb"]) {
        6.5
    } else if has(&["pin header", "header", "socket"]) {
        8.5
    } else if has(&["buzzer"]) {
        9.0
    } else if has(&["tactile", "pushbutton", "push button", "button"]) {
        5.0
    } else if has(&["led"]) && has(&["5mm", "5 mm"]) {
        8.6
    } else if has(&["led"]) && has(&["3mm", "3 mm"]) {
        6.0
    } else if has(&["to-220", "to220", "to-92", "to92"]) {
        4.5
    } else if has(&[
        "soic", "sot", "smd", "0603", "0805", "1206", "qfn", "tqfp", "qfp",
    ]) {
        1.8
    } else if has(&["dip", "sip"]) {
        4.5
    } else if has(&["resistor"]) {
        2.5
    } else if has(&["capacitor"]) {
        5.0
    } else {
        10.0
    }
}

fn is_port(title: &str, family: &str, package: &str) -> bool {
    let t = format!("{title} {family} {package}").to_lowercase();
    [
        "usb",
        "barrel",
        "dc jack",
        "power jack",
        "rj45",
        "ethernet",
        "hdmi",
        "sd card",
        "micro sd",
        "audio jack",
        "slide switch",
        "toggle switch",
    ]
    .iter()
    .any(|k| t.contains(k))
}

pub fn to_component(p: &PartInfo) -> Option<Component> {
    let (w, d) = p.size_mm?;
    if !w.is_finite() || !d.is_finite() || w <= 0.0 || d <= 0.0 {
        return None;
    }
    let h = guess_height(&p.title, &p.family, &p.package);
    let mut c = crate::mold::custom_component(&p.title, Vec3::new(w, h, d));
    c.source = Some(p.id.clone());
    c.height_guessed = true;
    c.buses = p.buses.clone();
    c.port = is_port(&p.title, &p.family, &p.package);
    c.port_kind = crate::ports::infer_component(&p.title, &p.family, &p.package);
    if let Some(svg) = p.svg_text() {
        c.pins = svg_pins(&svg, &p.pin_names);
    }
    Some(c)
}

/// Rasteriza um SVG do Fritzing num RGBA para a prévia da interface.
///
/// O fundo claro é intencional: os esquemas usam traços escuros e ficariam
/// invisíveis sobre o tema escuro do aplicativo.
pub fn render_svg(svg: &str, width: u32, height: u32, background: [u8; 4]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    // Carregar as fontes do sistema é caro; a base fica compartilhada entre prévias.
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    });
    // Alguns SVGs do Fritzing pedem "Droid Sans". A substituição evita fontes
    // variáveis que alguns sistemas rasterizam de forma inconsistente.
    // SVGs vêm de pacotes de terceiros: nunca abrir caminhos do disco por
    // `<image href="/etc/...">`. Só imagens embutidas (data:) são aceitas.
    let options = resvg::usvg::Options {
        fontdb: fonts.clone(),
        style_sheet: Some(
            "text { font-family: 'Noto Sans', 'DejaVu Sans', 'Liberation Sans', sans-serif; }"
                .to_string(),
        ),
        image_href_resolver: resvg::usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| None),
            ..Default::default()
        },
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size();
    if !size.width().is_finite()
        || !size.height().is_finite()
        || size.width() <= 0.0
        || size.height() <= 0.0
    {
        return None;
    }
    let pad = 8.0;
    let scale = ((width as f32 - 2.0 * pad) / size.width())
        .min((height as f32 - 2.0 * pad) / size.height())
        .max(0.01);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    pixmap.fill(resvg::tiny_skia::Color::from_rgba8(
        background[0],
        background[1],
        background[2],
        background[3],
    ));
    let dx = (width as f32 - size.width() * scale) / 2.0;
    let dy = (height as f32 - size.height() * scale) / 2.0;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap.data().to_vec())
}

// ------------------------------------------------------------------ projeto .fzz

pub struct Imported {
    pub molds: Vec<PlacedMold>,
    /// Peças não encontradas na biblioteca (usadas com caixa genérica)
    pub missing: Vec<String>,
    pub skipped: usize,
    pub wires: usize,
    pub board: Option<(f32, f32)>,
    pub holes: usize,
    pub nets: Vec<crate::circuit::Net>,
}

const PX_MM: f32 = 25.4 / 90.0;
const BOARD_THICKNESS: f32 = 1.6;

fn parse_hole_diameter(v: &str) -> Option<f32> {
    // "3.2mm,0mm" / ".125in,.0in" -> primeiro valor
    let first = v.split(',').next()?.trim();
    parse_len(first, false)
}

pub fn import_fzz(path: &Path, index: &Index) -> Result<Imported, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let fz_name = zip_names(&mut z)
        .into_iter()
        .find(|n| n.to_lowercase().ends_with(".fz"))
        .ok_or("O arquivo .fzz não contém o projeto (.fz)")?;
    let text = read_zip_entry(&mut z, &fz_name).ok_or("Não foi possível ler o projeto (.fz)")?;
    let custom = parts_in_zip(&mut z);
    import_text(&text, &custom, index)
}

fn import_text(text: &str, custom: &[PartInfo], index: &Index) -> Result<Imported, String> {
    let doc = Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .map_err(|e| format!("XML inválido: {e}"))?;

    struct Item {
        id: String,
        instance: String,
        title: String,
        x: f32,
        y: f32,
        m: Option<[f32; 6]>, // m11 m12 m21 m22 m31 m32
        bottom: bool,
        props: HashMap<String, String>,
    }
    let mut items: Vec<Item> = vec![];
    let mut wires = 0usize;
    let mut skipped = 0usize;

    for inst in doc.descendants().filter(|n| n.has_tag_name("instance")) {
        let Some(id) = inst.attribute("moduleIdRef") else {
            continue;
        };
        if id == "WireModuleID" {
            wires += 1;
            continue;
        }
        let low = id.to_lowercase();
        if id == "NoteModuleID"
            || low.contains("logo")
            || low.contains("image")
            || low.contains("groundplane")
            || low.contains("copperfill")
            || id == "ViaModuleID"
            || low.contains("jumper")
            || low.contains("pad") && !low.contains("pcb")
        {
            skipped += 1;
            continue;
        }
        let Some(pcb) = inst.descendants().find(|n| {
            n.has_tag_name("pcbView") && n.parent().is_some_and(|p| p.has_tag_name("views"))
        }) else {
            skipped += 1; // só existe no protoboard/esquemático
            continue;
        };
        let Some(geom) = pcb.children().find(|c| c.has_tag_name("geometry")) else {
            continue;
        };
        let fl = |a: &str| {
            geom.attribute(a)
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0)
        };
        let m = geom
            .children()
            .find(|c| c.has_tag_name("transform"))
            .map(|t| {
                let g = |a: &str, d: f32| {
                    t.attribute(a)
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(d)
                };
                [
                    g("m11", 1.0),
                    g("m12", 0.0),
                    g("m21", 0.0),
                    g("m22", 1.0),
                    g("m31", 0.0),
                    g("m32", 0.0),
                ]
            });
        let title = inst
            .children()
            .find(|c| c.has_tag_name("title"))
            .and_then(|c| c.text())
            .unwrap_or("")
            .to_string();
        let props = inst
            .children()
            .filter(|c| c.has_tag_name("property"))
            .filter_map(|c| {
                Some((
                    c.attribute("name")?.to_string(),
                    c.attribute("value")?.to_string(),
                ))
            })
            .collect();
        items.push(Item {
            id: id.to_string(),
            instance: inst.attribute("modelIndex").unwrap_or("").into(),
            title,
            x: fl("x"),
            y: fl("y"),
            m,
            bottom: pcb.attribute("bottom") == Some("true"),
            props,
        });
    }

    // Placa
    let is_board = |id: &str| id.contains("PCBModuleID");
    let board_item = items.iter().find(|i| is_board(&i.id));
    let board = board_item.and_then(|b| {
        let w = b.props.get("width")?.parse::<f32>().ok()?;
        let h = b.props.get("height")?.parse::<f32>().ok()?;
        Some((b.x * PX_MM, b.y * PX_MM, w, h))
    });

    // Retângulo de cada peça (mm), antes de normalizar a origem
    struct Placed {
        instance: String,
        title: String,
        part_title: String,
        comp: Component,
        min: (f32, f32),
        basis: [f32; 4],
        bottom: bool,
    }
    let mut placed: Vec<Placed> = vec![];
    let mut holes_abs: Vec<(f32, f32, f32)> = vec![];
    let mut missing: Vec<String> = vec![];

    for it in items.iter().filter(|i| !is_board(&i.id)) {
        if it.id == "HoleModuleID" {
            let d = it
                .props
                .get("hole size")
                .and_then(|v| parse_hole_diameter(v))
                .unwrap_or(3.2);
            let ring = index
                .get("HoleModuleID")
                .and_then(|p| p.size_mm)
                .map(|s| s.0)
                .unwrap_or(d);
            holes_abs.push((it.x * PX_MM + ring / 2.0, it.y * PX_MM + ring / 2.0, d));
            continue;
        }
        let part = custom
            .iter()
            .find(|p| p.id == it.id)
            .or_else(|| index.get(&it.id));
        // Protoboards existem na vista breadboard, mas não são peças montadas
        // sobre a PCB. Elas continuam no grafo elétrico, sem virar molde físico.
        if it.id.ends_with("BreadboardModuleID")
            || part.is_some_and(|p| p.family.eq_ignore_ascii_case("breadboard"))
        {
            skipped += 1;
            continue;
        }
        if part.is_some_and(|p| p.size_mm.is_none()) {
            skipped += 1; // peça conhecida sem footprint de PCB (protoboard, etc.)
            continue;
        }
        let comp = match part.and_then(to_component) {
            Some(c) => c,
            None => {
                if !missing.contains(&it.id) {
                    missing.push(it.id.clone());
                }
                let mut c = crate::mold::custom_component(&it.id, Vec3::new(8.0, 5.0, 8.0));
                c.height_guessed = true;
                c
            }
        };
        let (w_px, d_px) = (comp.size.x / PX_MM, comp.size.z / PX_MM);
        let (mut min_x, mut min_y) = (it.x, it.y);
        let mut basis = [1.0, 0.0, 0.0, 1.0];
        if let Some([m11, m12, m21, m22, m31, m32]) = it.m {
            let corners =
                [(0.0, 0.0), (w_px, 0.0), (w_px, d_px), (0.0, d_px)].map(|(lx, ly): (f32, f32)| {
                    (
                        it.x + lx * m11 + ly * m21 + m31,
                        it.y + lx * m12 + ly * m22 + m32,
                    )
                });
            min_x = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min);
            min_y = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min);
            basis = [m11, m12, m21, m22];
        }
        let part_title = part
            .map(|p| p.title.clone())
            .unwrap_or_else(|| it.id.clone());
        placed.push(Placed {
            instance: it.instance.clone(),
            title: it.title.clone(),
            part_title,
            comp,
            min: (min_x * PX_MM, min_y * PX_MM),
            basis,
            bottom: it.bottom,
        });
    }

    // Origem: canto da placa (ou das peças)
    let (ox, oz) = match board {
        Some((x, y, _, _)) => (x, y),
        None => (
            placed.iter().map(|p| p.min.0).fold(f32::MAX, f32::min),
            placed.iter().map(|p| p.min.1).fold(f32::MAX, f32::min),
        ),
    };
    let ox = if ox == f32::MAX { 0.0 } else { ox };
    let oz = if oz == f32::MAX { 0.0 } else { oz };

    let mut molds = vec![];
    let mut base_y = 0.0;
    if let Some((_, _, w, h)) = board {
        let mut c = crate::mold::custom_component(
            &format!("Placa PCB {w:.1}×{h:.1} mm"),
            Vec3::new(w, BOARD_THICKNESS, h),
        );
        c.holes = holes_abs
            .iter()
            .map(|(x, z, d)| crate::mold::MountHole {
                mark: true,
                x: x - ox,
                z: z - oz,
                diameter: *d,
            })
            .filter(|hl| hl.x >= -1.0 && hl.z >= -1.0 && hl.x <= w + 1.0 && hl.z <= h + 1.0)
            .collect();
        let mut m = PlacedMold::new(c);
        m.pos = Vec3::ZERO;
        molds.push(m);
        base_y = BOARD_THICKNESS;
    }
    let holes = molds.first().map(|m| m.comp.holes.len()).unwrap_or(0);
    for p in placed {
        let mut c = p.comp;
        c.name = if p.title.is_empty() {
            p.part_title
        } else {
            format!("{} · {}", p.title, p.part_title)
        };
        let h = c.size.y;
        let mut m = PlacedMold::new(c);
        m.instance = p.instance;
        m.basis = p.basis;
        m.pos = Vec3::new(
            p.min.0 - ox,
            if p.bottom { -h } else { base_y },
            p.min.1 - oz,
        );
        molds.push(m);
    }

    // Protoboards sem footprint ainda contribuem com barramentos elétricos.
    let mut graph_molds = molds.clone();
    for inst in doc.descendants().filter(|n| n.has_tag_name("instance")) {
        let Some(id) = inst.attribute("moduleIdRef") else {
            continue;
        };
        let Some(instance) = inst.attribute("modelIndex") else {
            continue;
        };
        if graph_molds.iter().any(|m| m.instance == instance) {
            continue;
        }
        if let Some(p) = custom.iter().find(|p| p.id == id).or_else(|| index.get(id))
            && !p.buses.is_empty()
        {
            let mut c = crate::mold::custom_component(&p.title, Vec3::ONE);
            c.buses = p.buses.clone();
            let mut m = PlacedMold::new(c);
            m.instance = instance.into();
            graph_molds.push(m);
        }
    }
    let mut nets = crate::circuit::from_document(&doc, &graph_molds);
    for net in &mut nets {
        net.terminals
            .retain(|t| molds.iter().any(|m| m.instance == t.instance));
    }
    nets.retain(|n| n.terminals.len() >= 2);
    Ok(Imported {
        molds,
        missing,
        skipped,
        wires,
        board: board.map(|b| (b.2, b.3)),
        holes,
        nets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_part(id: &str, title: &str) -> PartInfo {
        let fz = FzpData {
            id: id.into(),
            title: title.into(),
            tags: vec![],
            family: "Sensor".into(),
            package: "THT".into(),
            pcb_image: Some("pcb/test.svg".into()),
            schematic_image: None,
            breadboard_image: None,
            icon_image: None,
            pin_names: HashMap::new(),
            buses: vec![],
        };
        let mut images = HashMap::new();
        images.insert(
            PreviewKind::Pcb,
            ImageSource {
                path: None,
                inline: Some(r#"<svg width="10mm" height="5mm"></svg>"#.into()),
            },
        );
        PartInfo::build(fz, images)
    }

    #[test]
    fn tamanho_do_svg_em_varias_unidades() {
        let ai = "<!-- Adobe Illustrator --><svg width=\"194.592px\" height=\"151.2px\" viewBox=\"0 0 194.592 151.2\">";
        let (w, h) = svg_size_mm(ai).unwrap();
        assert!(
            (w - 68.65).abs() < 0.1 && (h - 53.34).abs() < 0.1,
            "{w} {h}"
        );
        let (w, h) = svg_size_mm("<svg width=\"1in\" height=\"0.5in\">").unwrap();
        assert!((w - 25.4).abs() < 1e-3 && (h - 12.7).abs() < 1e-3);
        let (w, _) = svg_size_mm("<svg xmlns=\"x\" width=\"20mm\" height=\"10mm\">").unwrap();
        assert!((w - 20.0).abs() < 1e-3);
        assert!(
            svg_size_mm("<svg width=\"90px\" height=\"45px\">")
                .map(|s| (s.0 - 25.4).abs() < 1e-3)
                .unwrap()
        );
        assert_eq!(
            svg_size_mm("<svg width='10mm' height='20mm'>"),
            Some((10.0, 20.0))
        );
    }

    #[test]
    fn pinos_transformados_escala_viewbox_e_origem() {
        let svg = r#"<svg width="40mm" height="20mm" viewBox="10 20 200 100">
          <g transform="translate(20,30)"><g transform="scale(2)">
          <circle id="connector0pin" cx="5" cy="5" r="1"/>
          </g></g></svg>"#;
        let pins = svg_pins(svg, &HashMap::new());
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].id, "connector0");
        assert!((pins[0].x - 4.0).abs() < 0.001 && (pins[0].z - 4.0).abs() < 0.001);
    }

    #[test]
    fn projeto_embutido_preserva_ligacoes_sem_biblioteca_externa() {
        let part = parse_fzp(
            r#"<module moduleId="P"><title>Placa</title>
          <views><pcbView><layers image="pcb/p.svg"/></pcbView></views></module>"#,
        )
        .unwrap();
        let mut images = HashMap::new();
        images.insert(
            PreviewKind::Pcb,
            ImageSource {
                path: None,
                inline: Some(
                    r#"<svg width="10mm" height="5mm" viewBox="0 0 10 5"><circle id="connector0pin" cx="1" cy="2" r="0.5"/></svg>"#
                        .into(),
                ),
            },
        );
        let custom = vec![PartInfo::build(part, images)];
        let project = r#"<module><instances>
          <instance moduleIdRef="P" modelIndex="1"><title>A</title><views><pcbView><geometry x="0" y="0"/>
            <connectors><connector connectorId="connector0"><connects><connect modelIndex="3" connectorId="connector0"/></connects></connector></connectors>
          </pcbView></views></instance>
          <instance moduleIdRef="P" modelIndex="2"><title>B</title><views><pcbView><geometry x="90" y="0"/></pcbView></views></instance>
          <instance moduleIdRef="WireModuleID" modelIndex="3"><views><pcbView><connectors>
            <connector connectorId="connector1"><connects><connect modelIndex="2" connectorId="connector0"/></connects></connector>
          </connectors></pcbView></views></instance>
        </instances></module>"#;
        let imported = import_text(project, &custom, &Index::default()).unwrap();
        assert_eq!(imported.molds.len(), 2);
        assert_eq!(imported.nets.len(), 1);
        assert_eq!(imported.nets[0].terminals.len(), 2);
        assert!((imported.molds[1].pos.x - 25.4).abs() < 0.001);
    }

    #[test]
    fn le_fzp_minimo() {
        let x = r#"<module moduleId="abc"><title>Teste</title><tags><tag>a</tag><tag>b</tag></tags>
            <properties><property name="family">fam</property><property name="package">DIP</property></properties>
            <views><pcbView><layers image="pcb/x.svg"/></pcbView></views>
            <connectors><connector id="connector0" name="VCC"><views><pcbView><p svgId="connector0pin"/></pcbView></views></connector></connectors></module>"#;
        let f = parse_fzp(x).unwrap();
        assert_eq!(
            (f.id.as_str(), f.title.as_str(), f.package.as_str()),
            ("abc", "Teste", "DIP")
        );
        assert_eq!(f.pcb_image.as_deref(), Some("pcb/x.svg"));
        assert_eq!(
            f.pin_names.get("connector0pin").map(|s| s.as_str()),
            Some("VCC")
        );
    }

    #[test]
    fn fzp_descobre_aparencia_esquema_e_icone() {
        let fz = parse_fzp(
            r#"<module moduleId="x"><title>X</title><views>
              <breadboardView><layers image="breadboard/x.svg"/></breadboardView>
              <schematicView><layers image="schematic/x.svg"/></schematicView>
              <iconView><layers image="icon/x.svg"/></iconView>
              <pcbView><layers image="pcb/x.svg"/></pcbView>
            </views></module>"#,
        )
        .unwrap();
        assert_eq!(fz.breadboard_image.as_deref(), Some("breadboard/x.svg"));
        assert_eq!(fz.schematic_image.as_deref(), Some("schematic/x.svg"));
        assert_eq!(fz.icon_image.as_deref(), Some("icon/x.svg"));
    }

    #[test]
    fn drop_de_peca_fritzing_centraliza_no_cursor() {
        use glam::Vec2;
        let mut app = crate::App::new();
        app.fz_rx = None;
        let fz = FzpData {
            id: "drop-teste".into(),
            title: "Sensor de drop".into(),
            tags: vec![],
            family: "Sensor".into(),
            package: "THT".into(),
            pcb_image: Some("pcb/drop.svg".into()),
            schematic_image: None,
            breadboard_image: None,
            icon_image: None,
            pin_names: HashMap::new(),
            buses: vec![],
        };
        let mut images = HashMap::new();
        images.insert(
            PreviewKind::Pcb,
            ImageSource {
                path: None,
                inline: Some("<svg width=\"10mm\" height=\"5mm\"></svg>".into()),
            },
        );
        app.fz_index.add(PartInfo::build(fz, images));
        app.drop_payload(
            crate::DragPayload::Fritzing(0),
            crate::sketch::ViewKind::Top,
            Vec2::new(30.0, -20.0),
            0.0,
        );
        let m = app.molds.last().expect("molde adicionado");
        assert!((m.pos.x - 25.0).abs() < 1e-4, "x={}", m.pos.x);
        assert!((m.pos.z - 17.5).abs() < 1e-4, "z={}", m.pos.z);
        assert!(
            m.comp.height_guessed,
            "drop sem altura explícita é estimado"
        );
        assert_eq!(app.sel_mold, Some(0));

        // Altura igual à estimativa continua marcada; um valor diferente é
        // considerado conferido pelo usuário.
        let idx = app.add_fz_part(0, Some(10.0), None).unwrap();
        assert!(app.molds[idx].comp.height_guessed);
        let idx = app.add_fz_part(0, Some(12.0), None).unwrap();
        assert!(!app.molds[idx].comp.height_guessed);
    }

    #[test]
    fn adicionar_peca_fritzing_registra_um_unico_undo() {
        let mut app = crate::App::new();
        app.fz_rx = None;
        app.fz_index.add(test_part("undo-teste", "Peça undo"));
        let undo = app.undo.len();

        assert!(app.add_fz_part(usize::MAX, None, None).is_none());
        assert_eq!(
            app.undo.len(),
            undo,
            "índice inválido não entra no histórico"
        );
        assert!(app.molds.is_empty());

        let idx = app.add_fz_part(0, None, None).expect("peça adicionada");
        assert_eq!(idx, 0);
        assert_eq!(app.undo.len(), undo + 1);
        assert_eq!(app.molds.len(), 1);

        app.do_undo();
        assert!(app.molds.is_empty());
        assert_eq!(app.undo.len(), undo);
    }

    #[test]
    fn drop_de_peca_inexistente_nao_altera_projeto_nem_undo() {
        use glam::Vec2;
        let mut app = crate::App::new();
        app.fz_rx = None;
        let undo = app.undo.len();
        app.drop_payload(
            crate::DragPayload::Fritzing(42),
            crate::sketch::ViewKind::Top,
            Vec2::ZERO,
            0.0,
        );
        assert_eq!(app.undo.len(), undo);
        assert!(app.molds.is_empty());
    }

    #[test]
    fn reindexar_limpa_lista_selecao_e_previa_antes_de_concluir() {
        let mut app = crate::App::new();
        app.fz_rx = None;
        app.fz_index.add(test_part("reindex-teste", "Peça reindex"));
        app.fz_results = vec![0];
        app.fz_sel = Some(0);
        app.preview_large = Some((0, PreviewKind::Pcb));
        app.fz_dir = std::env::temp_dir()
            .join(format!("modelador3d-vazio-{}", std::process::id()))
            .to_string_lossy()
            .into_owned();

        app.start_index();
        assert!(app.fz_index.parts.is_empty());
        assert!(app.fz_results.is_empty());
        assert_eq!(app.fz_sel, None);
        assert!(app.preview_large.is_none());
        assert!(app.fz_rx.is_some());
    }

    #[test]
    fn concluir_reindexacao_fecha_previa_antiga() {
        let mut app = crate::App::new();
        app.fz_rx = None;
        app.preview_large = Some((0, PreviewKind::Pcb));
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Index::default()).unwrap();
        app.fz_rx = Some(rx);

        app.poll_index(&crate::egui::Context::default());
        assert!(app.fz_rx.is_none());
        assert!(app.preview_large.is_none());
    }

    #[test]
    fn interface_mostra_previas_sem_janela() {
        let mut app = crate::App::new();
        app.fz_rx = None;
        let fz = parse_fzp(
            r#"<module moduleId="previa"><title>Sensor de teste</title>
              <properties><property name="family">Sensor</property></properties>
              <views><pcbView><layers image="pcb/p.svg"/></pcbView></views></module>"#,
        )
        .unwrap();
        let mut images = HashMap::new();
        images.insert(
            PreviewKind::Pcb,
            ImageSource {
                path: None,
                inline: Some(
                    r##"<svg width="10mm" height="5mm"><rect width="10" height="5" fill="#284"/></svg>"##
                        .into(),
                ),
            },
        );
        images.insert(
            PreviewKind::Breadboard,
            ImageSource {
                path: None,
                inline: Some(
                    r##"<svg width="10mm" height="5mm"><circle cx="5" cy="2.5" r="2" fill="#c33"/></svg>"##
                        .into(),
                ),
            },
        );
        images.insert(
            PreviewKind::Schematic,
            ImageSource {
                path: None,
                inline: Some(
                    r##"<svg width="10mm" height="5mm"><path d="M1 1 L9 4" stroke="#000"/></svg>"##
                        .into(),
                ),
            },
        );
        app.fz_index.add(PartInfo::build(fz, images));
        app.fz_results = app.fz_index.search("", 10);
        app.fz_sel = Some(0);
        app.tab = crate::Tab::Fritz;
        let ctx = crate::egui::Context::default();
        let mut out = ctx.run_ui(
            crate::egui::RawInput {
                screen_rect: Some(crate::egui::Rect::from_min_size(
                    crate::egui::Pos2::ZERO,
                    crate::egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        assert!(app.preview_cache.len() >= 2, "prévias não foram geradas");
        app.preview_large = Some((0, PreviewKind::Schematic));
        let mut out = ctx.run_ui(
            crate::egui::RawInput {
                screen_rect: Some(crate::egui::Rect::from_min_size(
                    crate::egui::Pos2::ZERO,
                    crate::egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty(), "janela de prévia não desenhou");
    }

    #[test]
    fn rasteriza_esquema_com_fundo_claro() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm">
          <rect x="5" y="5" width="30" height="20" fill="#111"/></svg>"##;
        let px = render_svg(svg, 80, 60, [255, 255, 255, 255]).unwrap();
        assert_eq!(px.len(), 80 * 60 * 4);
        assert_eq!(&px[0..4], &[255, 255, 255, 255]);
        assert!(
            px.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[0] < 60 && p[3] == 255),
            "o desenho não apareceu"
        );
    }

    #[test]
    fn altura_estimada_por_tipo() {
        assert_eq!(guess_height("Electrolytic Capacitor", "", ""), 11.0);
        assert_eq!(guess_height("IC", "", "DIP-8"), 4.5);
        assert_eq!(guess_height("Coisa", "", ""), 10.0);
    }

    fn parts_dir() -> Option<PathBuf> {
        let d = default_parts_dir();
        d.join("core").exists().then_some(d)
    }

    #[test]
    fn indexa_biblioteca_real_e_acha_arduino_uno() {
        let Some(d) = parts_dir() else { return };
        let idx = scan(&d);
        assert!(idx.parts.len() > 1000, "só {} peças", idx.parts.len());
        let hits = idx.search("arduino uno", 10);
        assert!(!hits.is_empty());
        let uno = hits
            .iter()
            .map(|&i| &idx.parts[i])
            .find(|p| p.title.contains("Uno"))
            .unwrap();
        let (w, h) = uno.size_mm.unwrap();
        assert!(
            (w - 68.6).abs() < 1.5 && (h - 53.3).abs() < 1.5,
            "{w} x {h}"
        );
        let c = to_component(uno).unwrap();
        assert!(!c.pins.is_empty(), "sem pinos");
    }

    #[test]
    fn importa_projeto_fzz_real() {
        let Some(d) = parts_dir() else { return };
        let ex = d
            .parent()
            .unwrap()
            .join("exemplos/sketches/core/VoltageRegulator_7800series.fzz");
        if !ex.exists() {
            return;
        }
        let idx = scan(&d);
        let imp = import_fzz(&ex, &idx).unwrap();
        let (bw, bh) = imp.board.unwrap();
        assert!(
            (bw - 32.97).abs() < 0.1 && (bh - 18.77).abs() < 0.1,
            "{bw} {bh}"
        );
        assert!(imp.molds.len() >= 3, "{} moldes", imp.molds.len());
        assert!(imp.wires > 0);
        // as peças ficam sobre a placa
        let board = &imp.molds[0];
        let (lo, hi) = board.body_box();
        for m in &imp.molds[1..] {
            let (plo, _) = m.body_box();
            assert!(
                plo.x > lo.x - 8.0
                    && plo.x < hi.x + 8.0
                    && plo.z > lo.z - 8.0
                    && plo.z < hi.z + 8.0,
                "{} em {plo:?}",
                m.comp.name
            );
        }
    }
}

#[cfg(test)]
mod tests_todos {
    use super::*;

    #[test]
    fn importa_todos_os_exemplos_sem_erro() {
        let d = default_parts_dir();
        let ex = d.parent().unwrap().join("exemplos/sketches/core");
        if !d.join("core").exists() || !ex.exists() {
            return;
        }
        let idx = scan(&d);
        let (mut ok, mut falhas, mut sem_placa, mut faltando) = (0, vec![], 0, 0);
        for e in std::fs::read_dir(&ex).unwrap().flatten() {
            if e.path().extension().is_some_and(|x| x == "fzz") {
                match import_fzz(&e.path(), &idx) {
                    Ok(i) => {
                        ok += 1;
                        sem_placa += i.board.is_none() as usize;
                        faltando += i.missing.len();
                        for m in &i.molds {
                            let s = m.comp.size;
                            assert!(
                                s.x > 0.0 && s.y > 0.0 && s.z > 0.0 && s.x < 2000.0 && s.z < 2000.0,
                                "{:?} {:?}",
                                e.path(),
                                s
                            );
                        }
                    }
                    Err(err) => falhas.push(format!("{:?}: {err}", e.file_name())),
                }
            }
        }
        eprintln!("ok={ok} sem_placa={sem_placa} pecas_faltando={faltando} falhas={falhas:?}");
        assert!(falhas.is_empty(), "{falhas:?}");
    }
}

#[cfg(test)]
mod tests_fluxo_completo {
    use super::*;
    use crate::enclosure::{EncParams, Part, generate, layout};
    use crate::sketch::Sketches;
    use crate::solid::{BuildOpts, build};

    /// Projeto real do Fritzing -> moldes -> caixa e tampa -> sólidos válidos que envolvem tudo.
    #[test]
    fn projetos_reais_com_placa_viram_caixa_e_tampa() {
        let d = default_parts_dir();
        let ex = d.parent().unwrap().join("exemplos/sketches/core");
        if !d.join("core").exists() || !ex.exists() {
            return;
        }
        let idx = scan(&d);
        let mut testados = 0;
        for e in std::fs::read_dir(&ex).unwrap().flatten() {
            if !e.path().extension().is_some_and(|x| x == "fzz") {
                continue;
            }
            let Ok(imp) = import_fzz(&e.path(), &idx) else {
                continue;
            };
            if imp.board.is_none() {
                continue;
            }
            let p = EncParams::default();
            let l = layout(&imp.molds, &p).unwrap();
            for part in [Part::Base, Part::Lid] {
                let g = generate(&imp.molds, &p, part, 0).unwrap();
                let mut sk = Sketches::default();
                for (v, s) in g.shapes {
                    sk.view_mut(v).push(s);
                }
                let s = build(&sk, BuildOpts::default())
                    .unwrap_or_else(|| panic!("{:?} {:?}: sem sólido", e.file_name(), part));
                let (lo, hi) = s.bounds();
                let d = hi - lo;
                assert!(
                    s.volume() > 1.0 && d.x < 600.0 && d.z < 600.0,
                    "{:?} {:?} vol {} dim {d:?}",
                    e.file_name(),
                    part,
                    s.volume()
                );
                if part == Part::Base {
                    // o mesmo sólido que vai para a impressão gera STL válido
                    let stl = s.to_stl();
                    let tris = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
                    assert!(
                        tris > 0 && stl.len() == 84 + 50 * tris,
                        "{:?}: STL vazio ou inválido",
                        e.file_name()
                    );
                    // todos os componentes dentro da cavidade
                    for m in &imp.molds {
                        let (a, b) = m.body_box();
                        assert!(
                            a.x >= l.cav_min.x - 1e-3
                                && b.x <= l.cav_max.x + 1e-3
                                && a.z >= l.cav_min.z - 1e-3
                                && b.z <= l.cav_max.z + 1e-3
                        );
                    }
                }
            }
            testados += 1;
        }
        assert!(testados >= 3, "só {testados} projetos com placa testados");
        eprintln!("{testados} projetos reais -> caixa + tampa OK");
    }
}
