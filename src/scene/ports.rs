//! Perfis de saídas e janelas (USB, HDMI, sensores, telas).
//!
//! A geometria é centrada na origem e usada tanto pelo recorte automático dos
//! conectores quanto pelos ícones arrastáveis da interface. Este módulo não
//! depende de egui: só geometria 2D e classificação de nomes.

use crate::sketch::{Corner, Geometry};
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PortKind {
    /// Descobre o tipo pelo nome do conector/componente.
    #[default]
    Auto,
    /// Retângulo simples, sem perfil especial.
    Generic,
    UsbA,
    UsbB,
    UsbC,
    MicroUsb,
    MiniUsb,
    Hdmi,
    MicroHdmi,
    MiniHdmi,
    Rj45,
    Jack,
    Screen,
    SensorSlot,
    SensorCircle,
}

impl PortKind {
    pub const ALL: [PortKind; 15] = [
        PortKind::Auto,
        PortKind::Generic,
        PortKind::UsbA,
        PortKind::UsbB,
        PortKind::UsbC,
        PortKind::MicroUsb,
        PortKind::MiniUsb,
        PortKind::Hdmi,
        PortKind::MicroHdmi,
        PortKind::MiniHdmi,
        PortKind::Rj45,
        PortKind::Jack,
        PortKind::Screen,
        PortKind::SensorSlot,
        PortKind::SensorCircle,
    ];

    /// Perfis oferecidos na paleta de ícones (sem "Automático").
    pub const PALETTE: [PortKind; 12] = [
        PortKind::Hdmi,
        PortKind::UsbA,
        PortKind::UsbC,
        PortKind::MicroUsb,
        PortKind::MiniUsb,
        PortKind::UsbB,
        PortKind::Rj45,
        PortKind::Jack,
        PortKind::Screen,
        PortKind::SensorSlot,
        PortKind::SensorCircle,
        PortKind::Generic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PortKind::Auto => "Automático (pelo nome)",
            PortKind::Generic => "Genérico (retângulo)",
            PortKind::UsbA => "USB-A",
            PortKind::UsbB => "USB-B",
            PortKind::UsbC => "USB-C",
            PortKind::MicroUsb => "micro-USB",
            PortKind::MiniUsb => "mini-USB",
            PortKind::Hdmi => "HDMI",
            PortKind::MicroHdmi => "micro-HDMI",
            PortKind::MiniHdmi => "mini-HDMI",
            PortKind::Rj45 => "RJ45 / Ethernet",
            PortKind::Jack => "Jack de energia",
            PortKind::Screen => "Janela de tela",
            PortKind::SensorSlot => "Slot de sensor",
            PortKind::SensorCircle => "Sensor redondo",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PortKind::Auto => "Auto",
            PortKind::Generic => "Gen.",
            PortKind::UsbA => "USB-A",
            PortKind::UsbB => "USB-B",
            PortKind::UsbC => "USB-C",
            PortKind::MicroUsb => "micro",
            PortKind::MiniUsb => "mini",
            PortKind::Hdmi => "HDMI",
            PortKind::MicroHdmi => "µHDMI",
            PortKind::MiniHdmi => "miniHDMI",
            PortKind::Rj45 => "RJ45",
            PortKind::Jack => "Jack",
            PortKind::Screen => "Tela",
            PortKind::SensorSlot => "Slot",
            PortKind::SensorCircle => "Sensor",
        }
    }

    /// Medidas nominais da abertura (largura, altura) em mm.
    /// São aproximadas: o recorte automático usa a medida real do conector.
    pub fn nominal_size(self) -> (f32, f32) {
        match self {
            PortKind::Auto | PortKind::Generic => (10.0, 6.0),
            PortKind::UsbA => (13.0, 5.8),
            PortKind::UsbB => (12.0, 10.0),
            PortKind::UsbC => (9.0, 3.4),
            PortKind::MicroUsb => (7.0, 2.5),
            PortKind::MiniUsb => (8.5, 3.0),
            PortKind::Hdmi => (14.5, 5.0),
            PortKind::MicroHdmi => (7.0, 3.0),
            PortKind::MiniHdmi => (10.5, 3.2),
            PortKind::Rj45 => (15.5, 12.0),
            PortKind::Jack => (8.0, 8.0),
            PortKind::Screen => (26.0, 14.0),
            PortKind::SensorSlot => (12.0, 6.0),
            PortKind::SensorCircle => (16.0, 16.0),
        }
    }

    pub fn is_auto(self) -> bool {
        self == PortKind::Auto
    }
}

/// Perfil centrado em `center`, com largura e altura em mm.
///
/// A maioria dos perfis é um retângulo com cantos arredondados; USB, HDMI e
/// RJ45 ganham o contorno característico. A espessura é aplicada pelo chamador
/// no `span` da forma.
pub fn profile(kind: PortKind, center: Vec2, width: f32, height: f32) -> Geometry {
    let w = width.abs().max(0.1);
    let h = height.abs().max(0.1);
    let rect = |r: f32| Geometry::Rect {
        min: center - Vec2::new(w / 2.0, h / 2.0),
        max: center + Vec2::new(w / 2.0, h / 2.0),
        corner: Corner {
            size: r.min(w.min(h) / 2.0),
            chamfer: false,
        },
    };
    let poly = |pts: &[(f32, f32)]| Geometry::Poly {
        pts: pts
            .iter()
            .map(|(x, y)| center + Vec2::new(*x, *y))
            .collect(),
        corners: vec![Corner::default(); pts.len()],
    };
    match kind {
        PortKind::Auto | PortKind::Generic => rect(0.0),
        PortKind::UsbA => rect((h * 0.12).min(0.8)),
        PortKind::UsbB => rect((h * 0.12).min(1.2)),
        PortKind::UsbC => rect(h / 2.0),
        PortKind::MicroUsb => poly(&[
            (-w / 2.0, -h / 2.0),
            (w / 2.0, -h / 2.0),
            (w * 0.39, h / 2.0),
            (-w * 0.39, h / 2.0),
        ]),
        PortKind::MiniUsb => poly(&[
            (-w / 2.0, -h / 2.0),
            (w / 2.0, -h / 2.0),
            (w * 0.43, h / 2.0),
            (-w * 0.43, h / 2.0),
        ]),
        PortKind::Hdmi | PortKind::MicroHdmi | PortKind::MiniHdmi => {
            let c = (h * 0.22).min(w * 0.12).max(0.1);
            poly(&[
                (-w / 2.0, -h / 2.0 + c),
                (-w / 2.0 + c, -h / 2.0),
                (w / 2.0 - c, -h / 2.0),
                (w / 2.0, -h / 2.0 + c),
                (w / 2.0, h / 2.0),
                (-w / 2.0, h / 2.0),
            ])
        }
        PortKind::Rj45 => {
            let n = (w * 0.18).min(3.0);
            let d = (h * 0.18).min(1.5);
            poly(&[
                (-w / 2.0, h / 2.0),
                (w / 2.0, h / 2.0),
                (w / 2.0, -h / 2.0),
                (n, -h / 2.0),
                (n, -h / 2.0 + d),
                (-n, -h / 2.0 + d),
                (-n, -h / 2.0),
                (-w / 2.0, -h / 2.0),
            ])
        }
        PortKind::Jack | PortKind::SensorCircle => Geometry::Circle {
            center,
            radius: w.min(h) / 2.0,
        },
        PortKind::Screen => rect((h * 0.10).clamp(0.8, 3.0)),
        PortKind::SensorSlot => rect(h / 2.0),
    }
}

/// Descobre o perfil pelo nome do conector (ex.: "micro-USB", "HDMI", "Tela").
pub fn infer_connector(name: &str) -> PortKind {
    let n = name.to_lowercase().replace('_', "-").replace(' ', "-");
    if n.contains("micro-hdmi") || n.contains("microhdmi") {
        PortKind::MicroHdmi
    } else if n.contains("mini-hdmi") || n.contains("minihdmi") {
        PortKind::MiniHdmi
    } else if n.contains("hdmi") {
        PortKind::Hdmi
    } else if n.contains("usb-c") || n.contains("usbc") || n.contains("type-c") {
        PortKind::UsbC
    } else if n.contains("mini/micro") {
        PortKind::MiniUsb
    } else if n.contains("micro-usb") || n.contains("microusb") {
        PortKind::MicroUsb
    } else if n.contains("mini-usb") || n.contains("miniusb") {
        PortKind::MiniUsb
    } else if n.contains("usb-b") || n.contains("usbb") {
        PortKind::UsbB
    } else if n.contains("usb-a") || n.contains("usba") || n.contains("usb") {
        PortKind::UsbA
    } else if n.contains("rj45") || n.contains("ethernet") {
        PortKind::Rj45
    } else if n.contains("jack") || n.contains("barrel") || n.contains("dc-") {
        PortKind::Jack
    } else if n.contains("janela")
        || n.contains("display")
        || n.contains("tela")
        || n.contains("screen")
        || n.contains("oled")
        || n.contains("lcd")
    {
        PortKind::Screen
    } else if n.contains("transdutor")
        || n.contains("ultrassom")
        || n.contains("ultrasonic")
        || n.contains("hc-sr04")
    {
        PortKind::SensorCircle
    } else if n.contains("sensor") || n.contains("slot") || n.contains("fenda") {
        PortKind::SensorSlot
    } else {
        PortKind::Generic
    }
}

/// Classifica um componente inteiro. É mais conservador que o conector:
/// displays e sensores têm prioridade sobre "USB" no nome da família.
pub fn infer_component(title: &str, family: &str, package: &str) -> PortKind {
    let text = format!("{title} {family} {package}").to_lowercase();
    if text.contains("oled")
        || text.contains("display")
        || text.contains("lcd")
        || text.contains("tft")
        || text.contains("tela")
    {
        return PortKind::Screen;
    }
    if text.contains("hc-sr04")
        || text.contains("ultrassom")
        || text.contains("ultrasonic")
        || text.contains("transdutor")
    {
        return PortKind::SensorCircle;
    }
    let kind = infer_connector(&text);
    if kind == PortKind::Generic
        && (text.contains("sensor") || text.contains("pir") || text.contains("slot"))
    {
        return PortKind::SensorSlot;
    }
    kind
}

pub fn resolve_connector(kind: PortKind, name: &str) -> PortKind {
    if kind.is_auto() {
        infer_connector(name)
    } else {
        kind
    }
}

pub fn resolve_component(kind: PortKind, name: &str) -> PortKind {
    if kind.is_auto() {
        infer_component(name, "", "")
    } else {
        kind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(geom: &Geometry) -> (Vec2, Vec2) {
        crate::sketch::Shape::new(geom.clone(), crate::sketch::Op::Cut)
            .outline()
            .iter()
            .fold(
                (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                |(lo, hi), p| (lo.min(*p), hi.max(*p)),
            )
    }

    #[test]
    fn nomes_de_conector_viram_perfis() {
        assert_eq!(infer_connector("micro-USB"), PortKind::MicroUsb);
        assert_eq!(infer_connector("USB-C (UART)"), PortKind::UsbC);
        assert_eq!(infer_connector("USB-B"), PortKind::UsbB);
        assert_eq!(infer_connector("micro-HDMI 0"), PortKind::MicroHdmi);
        assert_eq!(infer_connector("HDMI"), PortKind::Hdmi);
        assert_eq!(infer_connector("Ethernet"), PortKind::Rj45);
        assert_eq!(infer_connector("Jack DC"), PortKind::Jack);
        assert_eq!(infer_connector("Janela do display"), PortKind::Screen);
        assert_eq!(infer_connector("Transdutor 1"), PortKind::SensorCircle);
        assert_eq!(infer_connector("USB (2x)"), PortKind::UsbA);
        assert_eq!(infer_connector("Saída desconhecida"), PortKind::Generic);
    }

    #[test]
    fn perfil_usb_c_e_arredondado_e_respeita_medidas() {
        let g = profile(PortKind::UsbC, Vec2::new(10.0, 5.0), 9.0, 3.4);
        let (lo, hi) = bounds(&g);
        assert!((lo.x - 5.5).abs() < 1e-4 && (hi.x - 14.5).abs() < 1e-4);
        assert!((lo.y - 3.3).abs() < 1e-4 && (hi.y - 6.7).abs() < 1e-4);
        match g {
            Geometry::Rect { corner, .. } => {
                assert!((corner.size - 1.7).abs() < 1e-4, "raio {}", corner.size);
            }
            _ => panic!("USB-C deveria ser retângulo arredondado"),
        }
    }

    #[test]
    fn perfis_de_hdmi_e_micro_usb_sao_poligonos() {
        for kind in [
            PortKind::Hdmi,
            PortKind::MicroHdmi,
            PortKind::MiniHdmi,
            PortKind::MicroUsb,
            PortKind::MiniUsb,
            PortKind::Rj45,
        ] {
            let g = profile(kind, Vec2::ZERO, 12.0, 5.0);
            assert!(
                matches!(g, Geometry::Poly { .. }),
                "{kind:?} deveria ser polígono"
            );
        }
    }

    #[test]
    fn perfil_de_sensor_e_tela_tem_o_formato_certo() {
        let sensor = profile(PortKind::SensorCircle, Vec2::ZERO, 16.0, 16.0);
        assert!(matches!(sensor, Geometry::Circle { radius, .. } if (radius - 8.0).abs() < 1e-4));
        let slot = profile(PortKind::SensorSlot, Vec2::ZERO, 12.0, 6.0);
        match slot {
            Geometry::Rect { corner, .. } => assert!((corner.size - 3.0).abs() < 1e-4),
            _ => panic!("slot deveria ser retângulo arredondado"),
        }
        let tela = profile(PortKind::Screen, Vec2::ZERO, 26.0, 14.0);
        match tela {
            Geometry::Rect { corner, .. } => assert!(corner.size >= 0.8),
            _ => panic!("tela deveria ser retângulo arredondado"),
        }
    }

    #[test]
    fn componente_oled_e_sensor_sao_reconhecidos() {
        assert_eq!(
            infer_component("OLED 0.96\" I2C (SSD1306)", "Display", "THT"),
            PortKind::Screen
        );
        assert_eq!(
            infer_component("Sensor HC-SR04", "Sensor", "THT"),
            PortKind::SensorCircle
        );
        assert_eq!(
            infer_component("Módulo USB-C", "Power", "SMD"),
            PortKind::UsbC
        );
        assert_eq!(
            resolve_connector(PortKind::Auto, "mini-USB"),
            PortKind::MiniUsb
        );
        assert_eq!(
            resolve_connector(PortKind::Generic, "micro-USB"),
            PortKind::Generic
        );
    }
}
