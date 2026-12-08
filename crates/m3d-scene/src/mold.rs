//! Moldes de componentes: só servem de referência para dimensionar a caixa.
//! Não entram na exportação.
//!
//! Coordenadas locais do componente: X = comprimento, Y = altura (para cima),
//! Z = profundidade; a origem é o canto mínimo do corpo.
//! Todas as medidas da biblioteca interna são aproximadas: confira com um
//! paquímetro e ajuste (os valores são editáveis).

use super::ports;
use crate::sketch::ViewKind;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Face {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

impl Face {
    pub fn dir(self) -> Vec3 {
        match self {
            Face::PosX => Vec3::X,
            Face::NegX => -Vec3::X,
            Face::PosY => Vec3::Y,
            Face::NegY => -Vec3::Y,
            Face::PosZ => Vec3::Z,
            Face::NegZ => -Vec3::Z,
        }
    }
}

/// Valor padrão de `mark`: itens existentes continuam marcando a caixa.
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Connector {
    pub name: String,
    /// Gera recorte na caixa/tampa.
    #[serde(default = "yes")]
    pub mark: bool,
    /// Perfil da abertura; `Auto` descobre pelo nome.
    #[serde(default)]
    pub kind: ports::PortKind,
    pub face: Face,
    pub min: Vec3,
    pub max: Vec3,
}

/// Grupo de itens que o componente pode marcar na caixa.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkGroup {
    Ports,
    Screens,
    Screws,
}

impl MarkGroup {
    pub const ALL: [MarkGroup; 3] = [MarkGroup::Ports, MarkGroup::Screens, MarkGroup::Screws];

    pub fn label(self) -> &'static str {
        match self {
            MarkGroup::Ports => "Portas",
            MarkGroup::Screens => "Telas",
            MarkGroup::Screws => "Parafusos",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MountHole {
    /// Gera suporte/furo piloto na caixa.
    #[serde(default = "yes")]
    pub mark: bool,
    /// Posição no plano da placa (coordenadas locais X e Z)
    pub x: f32,
    pub z: f32,
    pub diameter: f32,
}

/// Pino/terminal (posição no plano da placa), vindo do Fritzing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub d: f32,
}

#[derive(Clone, Default, Debug)]
pub struct MeshData {
    pub verts: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Component {
    pub name: String,
    /// Tamanho do corpo (X, Y, Z)
    pub size: Vec3,
    pub connectors: Vec<Connector>,
    pub holes: Vec<MountHole>,
    /// Se veio de um STL importado: caminho do arquivo (recarregado ao abrir o projeto)
    #[serde(default)]
    pub stl_path: Option<String>,
    /// Pinos (Fritzing)
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default)]
    pub buses: Vec<Vec<String>>,
    /// moduleId do Fritzing, se veio de lá
    #[serde(default)]
    pub source: Option<String>,
    /// A altura foi estimada (o Fritzing não guarda altura): confira e ajuste.
    #[serde(default)]
    pub height_guessed: bool,
    /// Peça que fica na parede da caixa (USB, jack, botão...): gera recorte automático.
    #[serde(default)]
    pub port: bool,
    /// Perfil da abertura quando a peça é uma porta de parede.
    #[serde(default)]
    pub port_kind: ports::PortKind,
    /// Contorno da placa no plano X–Z do componente (mm, a partir do canto do
    /// corpo). Vazio = o retângulo do corpo. A caixa gerada acompanha o contorno.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Vec2>,
    #[serde(skip)]
    pub mesh: Option<std::sync::Arc<MeshData>>,
}

impl Component {
    fn connector_group(c: &Connector) -> MarkGroup {
        if ports::resolve_connector(c.kind, &c.name) == ports::PortKind::Screen {
            MarkGroup::Screens
        } else {
            MarkGroup::Ports
        }
    }

    /// (marcados, total) de um grupo.
    pub fn mark_count(&self, g: MarkGroup) -> (usize, usize) {
        match g {
            MarkGroup::Screws => (
                self.holes.iter().filter(|h| h.mark).count(),
                self.holes.len(),
            ),
            _ => {
                let it = self
                    .connectors
                    .iter()
                    .filter(|c| Self::connector_group(c) == g);
                (it.clone().filter(|c| c.mark).count(), it.count())
            }
        }
    }

    /// Liga ou desliga todos os itens de um grupo.
    pub fn set_marks(&mut self, g: MarkGroup, on: bool) {
        match g {
            MarkGroup::Screws => self.holes.iter_mut().for_each(|h| h.mark = on),
            _ => {
                for c in self
                    .connectors
                    .iter_mut()
                    .filter(|c| Self::connector_group(c) == g)
                {
                    c.mark = on;
                }
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PlacedMold {
    pub comp: Component,
    /// Canto mínimo do corpo, em coordenadas do modelo
    pub pos: Vec3,
    /// Rotações de 90° em torno de Y
    pub rot: u8,
    pub visible: bool,
    /// A caixa é gerada em volta deste componente (desmarque para deixá-lo de fora).
    #[serde(default = "yes")]
    pub in_box: bool,
    /// Identificador da instância importada; independente da ordem na lista.
    #[serde(default)]
    pub instance: String,
    /// Transformação planar importada (rotação, reflexão e escala do Fritzing).
    #[serde(default = "identity_basis")]
    pub basis: [f32; 4],
}

fn identity_basis() -> [f32; 4] {
    [1.0, 0.0, 0.0, 1.0]
}

impl PlacedMold {
    pub fn new(comp: Component) -> Self {
        PlacedMold {
            comp,
            pos: Vec3::ZERO,
            rot: 0,
            visible: true,
            in_box: true,
            instance: String::new(),
            basis: identity_basis(),
        }
    }

    /// Entra na caixa gerada: visível e marcado como "na caixa".
    pub fn boxed(&self) -> bool {
        self.visible && self.in_box
    }

    fn rotate(&self, p: Vec3) -> Vec3 {
        let [a, b, c, d] = self.basis;
        let mut q = Vec3::new(a * p.x + c * p.z, p.y, b * p.x + d * p.z);
        for _ in 0..self.rot % 4 {
            q = Vec3::new(q.z, q.y, -q.x);
        }
        q
    }

    fn offset(&self) -> Vec3 {
        let size = self.comp.size;
        let lo = [
            Vec3::ZERO,
            Vec3::new(size.x, 0.0, 0.0),
            Vec3::new(0.0, 0.0, size.z),
            size,
        ]
        .into_iter()
        .map(|p| self.rotate(p))
        .fold(Vec3::splat(f32::INFINITY), Vec3::min);
        self.pos - lo
    }

    /// Direção em coordenadas do modelo (só rotação, sem deslocamento).
    pub fn world_dir(&self, d: Vec3) -> Vec3 {
        self.rotate(d)
    }

    pub fn to_world(&self, p: Vec3) -> Vec3 {
        self.rotate(p) + self.offset()
    }

    /// Contorno da placa visto de cima (x, -z), anti-horário, ou `None` sem contorno.
    pub fn outline_top(&self) -> Option<Vec<Vec2>> {
        if self.comp.outline.len() < 3 {
            return None;
        }
        let mut v: Vec<Vec2> = self
            .comp
            .outline
            .iter()
            .map(|q| {
                let w = self.to_world(Vec3::new(q.x, 0.0, q.y));
                Vec2::new(w.x, -w.z)
            })
            .collect();
        let area: f32 = (0..v.len())
            .map(|i| v[i].perp_dot(v[(i + 1) % v.len()]))
            .sum();
        if area < 0.0 {
            v.reverse();
        }
        Some(v)
    }

    /// Define o contorno a partir de um polígono visto de cima (x, -z).
    pub fn set_outline_from_top(&mut self, pts: &[Vec2]) {
        let col = |v: Vec3| self.rotate(v);
        let m = glam::Mat3::from_cols(col(Vec3::X), col(Vec3::Y), col(Vec3::Z));
        let inv = m.inverse();
        let off = self.offset();
        self.comp.outline = pts
            .iter()
            .map(|p| {
                let local = inv * (Vec3::new(p.x, 0.0, -p.y) - off);
                Vec2::new(local.x, local.z)
            })
            .collect();
    }

    pub fn world_box(&self, min: Vec3, max: Vec3) -> (Vec3, Vec3) {
        let corners = [
            min,
            Vec3::new(max.x, min.y, min.z),
            Vec3::new(min.x, min.y, max.z),
            Vec3::new(max.x, min.y, max.z),
            max,
            Vec3::new(min.x, max.y, min.z),
            Vec3::new(max.x, max.y, min.z),
            Vec3::new(min.x, max.y, max.z),
        ];
        corners.into_iter().map(|p| self.to_world(p)).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }

    pub fn body_box(&self) -> (Vec3, Vec3) {
        self.world_box(Vec3::ZERO, self.comp.size)
    }

    /// Vista em que a face do conector aparece de frente.
    pub fn connector_view(&self, c: &Connector) -> ViewKind {
        let mut d = c.face.dir();
        d = self.rotate(d);
        if d.x.abs() > 0.5 {
            ViewKind::Right
        } else if d.y.abs() > 0.5 {
            ViewKind::Top
        } else {
            ViewKind::Front
        }
    }
}

/// Retângulo (min, max) de uma caixa 3D vista de uma das vistas.
pub fn view_rect(kind: ViewKind, lo: Vec3, hi: Vec3) -> (Vec2, Vec2) {
    match kind {
        ViewKind::Front => (Vec2::new(lo.x, lo.y), Vec2::new(hi.x, hi.y)),
        ViewKind::Top => (Vec2::new(lo.x, -hi.z), Vec2::new(hi.x, -lo.z)),
        ViewKind::Right => (Vec2::new(-hi.z, lo.y), Vec2::new(-lo.z, hi.y)),
    }
}

/// Ponto do modelo -> coordenadas (u, v) de uma vista.
pub fn view_point(kind: ViewKind, p: Vec3) -> Vec2 {
    match kind {
        ViewKind::Front => Vec2::new(p.x, p.y),
        ViewKind::Top => Vec2::new(p.x, -p.z),
        ViewKind::Right => Vec2::new(-p.z, p.y),
    }
}

/// Coordenadas (u, v) de uma vista -> ponto do modelo, na profundidade dada.
pub fn world_point(kind: ViewKind, p: Vec2, depth: f32) -> Vec3 {
    match kind {
        ViewKind::Front => Vec3::new(p.x, p.y, depth),
        ViewKind::Top => Vec3::new(p.x, depth, -p.y),
        ViewKind::Right => Vec3::new(depth, p.y, -p.x),
    }
}

fn conn(name: &str, face: Face, min: [f32; 3], max: [f32; 3]) -> Connector {
    Connector {
        mark: true,
        name: name.into(),
        kind: ports::PortKind::Auto,
        face,
        min: Vec3::from(min),
        max: Vec3::from(max),
    }
}

fn comp(
    name: &str,
    size: [f32; 3],
    connectors: Vec<Connector>,
    holes: Vec<MountHole>,
) -> Component {
    Component {
        name: name.into(),
        size: Vec3::from(size),
        connectors,
        holes,
        stl_path: None,
        pins: vec![],
        buses: vec![],
        source: None,
        height_guessed: false,
        port: false,
        port_kind: ports::PortKind::Auto,
        outline: vec![],
        mesh: None,
    }
}

fn hole(x: f32, z: f32, d: f32) -> MountHole {
    MountHole {
        mark: true,
        x,
        z,
        diameter: d,
    }
}

/// Biblioteca interna (medidas aproximadas — confira antes de imprimir).
pub fn builtin_library() -> Vec<Component> {
    use Face::*;
    // Arduino: furos em mils convertidos; Z local = 53.34 - y da figura
    let uno_z = |y: f32| 53.34 - y;
    vec![
        comp(
            "ESP32 DevKit V1 (30 pinos)",
            [51.5, 8.0, 28.5],
            vec![conn("micro-USB", NegX, [-1.0, 1.6, 10.5], [5.5, 4.6, 18.0])],
            vec![],
        ),
        comp(
            "ESP32-S3 DevKitC-1",
            [69.0, 9.0, 25.5],
            vec![
                conn("USB-C (UART)", NegX, [-1.0, 1.6, 4.0], [5.0, 4.8, 12.5]),
                conn("USB-C (nativa)", NegX, [-1.0, 1.6, 13.0], [5.0, 4.8, 21.5]),
            ],
            vec![],
        ),
        comp(
            "Arduino Uno R3",
            [68.6, 14.0, 53.4],
            vec![
                conn(
                    "USB-B",
                    NegX,
                    [-6.0, 1.6, uno_z(44.5)],
                    [14.0, 13.6, uno_z(32.0)],
                ),
                conn(
                    "Jack DC",
                    NegX,
                    [-2.5, 1.6, uno_z(15.5)],
                    [14.0, 13.0, uno_z(1.5)],
                ),
            ],
            vec![
                hole(13.97, uno_z(2.54), 3.2),
                hole(15.24, uno_z(50.8), 3.2),
                hole(66.04, uno_z(7.62), 3.2),
                hole(66.04, uno_z(35.56), 3.2),
            ],
        ),
        comp(
            "Arduino Nano",
            [43.2, 9.0, 18.5],
            vec![conn("mini-USB", NegX, [-1.0, 1.6, 5.0], [6.0, 4.6, 13.5])],
            vec![],
        ),
        comp(
            "Raspberry Pi Pico",
            [51.0, 4.5, 21.0],
            vec![conn("micro-USB", NegX, [-1.0, 1.0, 6.0], [5.0, 4.0, 15.0])],
            vec![
                hole(4.8, 2.0, 2.1),
                hole(46.2, 2.0, 2.1),
                hole(4.8, 19.0, 2.1),
                hole(46.2, 19.0, 2.1),
            ],
        ),
        comp(
            "Raspberry Pi 4B",
            [85.0, 17.0, 56.0],
            vec![
                conn("USB-C energia", NegZ, [7.0, 1.6, -1.0], [18.0, 5.6, 5.0]),
                conn("micro-HDMI 0", NegZ, [20.0, 1.6, -1.0], [27.5, 4.6, 5.0]),
                conn("micro-HDMI 1", NegZ, [34.0, 1.6, -1.0], [41.5, 4.6, 5.0]),
                conn("Ethernet", PosX, [70.0, 1.6, 3.0], [86.5, 15.0, 19.0]),
                // Quatro portas USB-A (2×2); antes era um único bloco que abria
                // um buraco grande demais na parede.
                conn("USB-A 3.0 (1)", PosX, [70.0, 1.6, 22.0], [86.5, 7.4, 37.75]),
                conn("USB-A 3.0 (2)", PosX, [70.0, 1.6, 37.75], [86.5, 7.4, 53.5]),
                conn(
                    "USB-A 2.0 (1)",
                    PosX,
                    [70.0, 7.4, 22.0],
                    [86.5, 13.2, 37.75],
                ),
                conn(
                    "USB-A 2.0 (2)",
                    PosX,
                    [70.0, 7.4, 37.75],
                    [86.5, 13.2, 53.5],
                ),
            ],
            vec![
                hole(3.5, 3.5, 2.7),
                hole(61.5, 3.5, 2.7),
                hole(3.5, 52.5, 2.7),
                hole(61.5, 52.5, 2.7),
            ],
        ),
        comp(
            "Wemos D1 Mini",
            [34.2, 6.5, 25.6],
            vec![conn("micro-USB", NegX, [-1.0, 1.6, 9.0], [5.5, 4.6, 16.5])],
            vec![],
        ),
        comp(
            "OLED 0.96\" I2C (SSD1306)",
            [27.3, 4.0, 27.8],
            vec![conn(
                "Janela do display",
                PosY,
                [1.15, 1.2, 4.5],
                [26.15, 4.5, 18.5],
            )],
            vec![
                hole(2.0, 2.0, 2.0),
                hole(25.3, 2.0, 2.0),
                hole(2.0, 25.8, 2.0),
                hole(25.3, 25.8, 2.0),
            ],
        ),
        comp(
            "Sensor HC-SR04",
            [45.0, 20.0, 15.0],
            vec![
                conn("Transdutor 1", PosZ, [3.9, 1.9, 1.2], [20.1, 18.1, 16.0]),
                conn("Transdutor 2", PosZ, [24.9, 1.9, 1.2], [41.1, 18.1, 16.0]),
            ],
            vec![],
        ),
        comp(
            "TP4056 (USB-C)",
            [28.0, 4.5, 17.0],
            vec![conn("USB-C", NegX, [-1.0, 1.0, 4.0], [7.0, 4.5, 13.0])],
            vec![],
        ),
        comp("Step-down LM2596", [43.0, 14.0, 21.0], vec![], vec![]),
        comp("Módulo relé 1 canal", [50.0, 19.0, 26.0], vec![], vec![]),
    ]
}

/// Componente em branco para o usuário preencher.
pub fn custom_component(name: &str, size: Vec3) -> Component {
    comp(name, size.to_array(), vec![], vec![])
}

/// Carrega componentes extras de `moldes/*.json`.
pub fn load_user_library(dir: &str) -> Vec<Component> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "json")
                && let Ok(s) = crate::safeio::ler_texto(e.path(), 1 << 20)
                && let Ok(c) = serde_json::from_str::<Component>(&s)
            {
                out.push(c);
            }
        }
    }
    out
}

/// Lê STL (binário ou ASCII). Converte Z-para-cima (STL) para Y-para-cima (modelo)
/// e põe o canto mínimo na origem. Retorna (tamanho, malha).
pub fn load_stl(path: &str) -> Result<(Vec3, MeshData), String> {
    let data = crate::safeio::ler(path, crate::safeio::MAX_MODELO)?;
    let mut raw: Vec<Vec3> = vec![];
    let is_binary = data.len() >= 84 && {
        let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        data.len() == 84 + 50 * n
    };
    if is_binary {
        let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        for t in 0..n {
            let base = 84 + t * 50 + 12;
            for v in 0..3 {
                let o = base + v * 12;
                let f = |k: usize| {
                    f32::from_le_bytes([
                        data[o + k],
                        data[o + k + 1],
                        data[o + k + 2],
                        data[o + k + 3],
                    ])
                };
                raw.push(Vec3::new(f(0), f(4), f(8)));
            }
        }
    } else {
        let text = String::from_utf8_lossy(&data);
        for line in text.lines() {
            let mut it = line.split_whitespace();
            if it.next() == Some("vertex") {
                let c: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
                if c.len() == 3 {
                    raw.push(Vec3::new(c[0], c[1], c[2]));
                }
            }
        }
    }
    if raw.len() < 3 || !raw.len().is_multiple_of(3) {
        return Err("STL inválido ou vazio".into());
    }
    if !raw
        .iter()
        .all(|v| v.is_finite() && v.abs().max_element() < 1e9)
    {
        return Err("STL com coordenada inválida (NaN, infinito ou absurda)".into());
    }
    let conv: Vec<Vec3> = raw.iter().map(|v| Vec3::new(v.x, v.z, -v.y)).collect();
    let lo = conv.iter().fold(Vec3::splat(f32::MAX), |a, b| a.min(*b));
    let hi = conv.iter().fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
    let verts: Vec<Vec3> = conv.iter().map(|v| *v - lo).collect();
    let tris = (0..verts.len() as u32 / 3)
        .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
        .collect();
    Ok((hi - lo, MeshData { verts, tris }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ponto_do_modelo_e_ponto_da_vista_sao_inversos() {
        for k in ViewKind::ALL {
            for p in [Vec2::new(3.0, -7.5), Vec2::ZERO, Vec2::new(-12.0, 4.0)] {
                let w = world_point(k, p, 9.0);
                assert!((view_point(k, w) - p).length() < 1e-5, "{k:?} {p:?}");
                assert!((w[k.depth_axis()] - 9.0).abs() < 1e-5, "{k:?}");
            }
        }
    }

    #[test]
    fn biblioteca_infere_perfis_de_saida_pelo_nome() {
        let lib = builtin_library();
        let uno = lib.iter().find(|c| c.name.contains("Arduino Uno")).unwrap();
        let usb = uno.connectors.iter().find(|c| c.name == "USB-B").unwrap();
        assert_eq!(
            ports::resolve_connector(usb.kind, &usb.name),
            ports::PortKind::UsbB
        );
        let oled = lib.iter().find(|c| c.name.contains("OLED")).unwrap();
        let janela = &oled.connectors[0];
        assert_eq!(
            ports::resolve_connector(janela.kind, &janela.name),
            ports::PortKind::Screen
        );
        let pi = lib
            .iter()
            .find(|c| c.name.contains("Raspberry Pi 4"))
            .unwrap();
        let usb_a = pi
            .connectors
            .iter()
            .filter(|c| c.name.starts_with("USB-A"))
            .count();
        assert_eq!(usb_a, 4, "as quatro portas USB-A devem ser separadas");
    }

    #[test]
    fn transformacao_importada_refletida_ou_obliqua_preserva_origem() {
        let mut m = PlacedMold::new(custom_component("x", Vec3::new(10.0, 2.0, 4.0)));
        m.pos = Vec3::new(5.0, 7.0, 9.0);
        m.basis = [-1.0, 0.0, 0.0, 1.0];
        assert_eq!(m.to_world(Vec3::ZERO), Vec3::new(15.0, 7.0, 9.0));
        let k = std::f32::consts::FRAC_1_SQRT_2;
        m.basis = [k, k, -k, k];
        let (lo, hi) = m.body_box();
        assert!((lo - m.pos).length() < 0.001);
        assert!((hi.x - lo.x - 14.0 * k).abs() < 0.001);
        assert!((hi.z - lo.z - 14.0 * k).abs() < 0.001);
    }

    #[test]
    fn rotacao_mantem_canto_minimo() {
        let mut m = PlacedMold::new(custom_component("x", Vec3::new(10.0, 2.0, 4.0)));
        m.pos = Vec3::new(5.0, 1.0, 7.0);
        for r in 0..4 {
            m.rot = r;
            let (lo, hi) = m.body_box();
            assert!((lo - m.pos).length() < 1e-4, "rot {r}: {lo:?}");
            let d = hi - lo;
            let esperado = if r % 2 == 0 {
                Vec3::new(10.0, 2.0, 4.0)
            } else {
                Vec3::new(4.0, 2.0, 10.0)
            };
            assert!((d - esperado).length() < 1e-4);
        }
    }
}
