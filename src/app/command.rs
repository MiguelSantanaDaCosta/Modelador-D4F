//! Linha de comando e entrada dinâmica, no estilo do AutoCAD.
//!
//! Não há caixa de texto para clicar: com a vista em foco, o que se digita
//! vai para um buffer mostrado na faixa de dicas e junto ao cursor. Enter (ou
//! Espaço, quando o texto já é um comando) executa:
//! - um atalho (`REC`, `C`, `L`, `ZE`, `U`…) troca a ferramenta ou age;
//! - com um desenho em andamento, números são medidas (`40,20`, `15`, `10<45`).

use super::edicao::ModoEdicao;
use super::*;
use crate::render::Perspectiva;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cmd {
    Select,
    Rect,
    Circle,
    Slot,
    Polygon,
    Poly,
    Guide,
    ZoomExtents,
    ZoomWindow,
    Undo,
    Redo,
    Delete,
    Rotate,
    ToggleSnap,
    Editar(super::edicao::ModoEdicao),
    Persp(crate::render::Perspectiva),
}

/// Atalhos aceitos (português e inglês, como no AutoCAD).
pub(crate) fn alias(texto: &str) -> Option<Cmd> {
    Some(match texto.trim().to_uppercase().as_str() {
        "S" | "SEL" | "SELECIONAR" | "SELECT" => Cmd::Select,
        "REC" | "RET" | "RECT" | "RECTANG" | "RETANGULO" | "RETÂNGULO" => Cmd::Rect,
        "C" | "CI" | "CIR" | "CIRCULO" | "CÍRCULO" | "CIRCLE" => Cmd::Circle,
        "SL" | "RAN" | "RANHURA" | "SLOT" => Cmd::Slot,
        "POL" | "POLIGONO" | "POLÍGONO" | "POLYGON" => Cmd::Polygon,
        "L" | "LI" | "LINHA" | "LINE" | "PL" | "PLINE" | "POLILINHA" => Cmd::Poly,
        "XL" | "CONSTR" | "CONSTRUCAO" | "CONSTRUÇÃO" | "GUIA" => Cmd::Guide,
        "ZE" | "Z" | "ZOOM" | "ENQUADRAR" | "ZOOME" => Cmd::ZoomExtents,
        "ZW" | "ZJ" | "JANELA" | "ZOOMW" => Cmd::ZoomWindow,
        "U" | "UNDO" | "DESFAZER" => Cmd::Undo,
        "REDO" | "REFAZER" => Cmd::Redo,
        "DEL" | "APAGAR" | "ERASE" | "EXCLUIR" => Cmd::Delete,
        "R" | "RO" | "GIRAR" | "ROTATE" => Cmd::Rotate,
        "OS" | "OSNAP" | "SNAP" => Cmd::ToggleSnap,
        "M" | "MOVER" | "MOVE" => Cmd::Editar(ModoEdicao::Mover),
        "CO" | "COPIAR" | "COPY" | "CP" => Cmd::Editar(ModoEdicao::Copiar),
        "MI" | "ESPELHAR" | "MIRROR" => Cmd::Editar(ModoEdicao::Espelhar),
        "O" | "DESLOCAR" | "OFFSET" => Cmd::Editar(ModoEdicao::Deslocar),
        "F" | "FILETE" | "FILLET" => Cmd::Editar(ModoEdicao::Filete),
        "CHA" | "CHANFRO" | "CHAMFER" => Cmd::Editar(ModoEdicao::Chanfro),
        "TR" | "APARAR" | "TRIM" => Cmd::Editar(ModoEdicao::Aparar),
        "EX" | "ESTENDER" | "EXTEND" => Cmd::Editar(ModoEdicao::Estender),
        "ISO" | "ISO1" | "SEISO" => Cmd::Persp(Perspectiva::IsoFrenteDireita),
        "ISO2" | "SWISO" => Cmd::Persp(Perspectiva::IsoFrenteEsquerda),
        "ISO3" | "NEISO" => Cmd::Persp(Perspectiva::IsoTrasDireita),
        "ISO4" | "NWISO" => Cmd::Persp(Perspectiva::IsoTrasEsquerda),
        "CIMA" | "TOP" => Cmd::Persp(Perspectiva::Cima),
        "BAIXO" | "BOTTOM" => Cmd::Persp(Perspectiva::Baixo),
        "FRENTE" | "FRONT" => Cmd::Persp(Perspectiva::Frente),
        "TRAS" | "TRÁS" | "BACK" => Cmd::Persp(Perspectiva::Tras),
        "DIR" | "DIREITA" | "RIGHT" => Cmd::Persp(Perspectiva::Direita),
        "ESQ" | "ESQUERDA" | "LEFT" => Cmd::Persp(Perspectiva::Esquerda),
        _ => return None,
    })
}

/// Tabela de comandos para a ajuda (janela e `--help`).
pub(crate) const COMANDOS: [(&str, &str); 17] = [
    ("REC", "retângulo"),
    ("C", "círculo"),
    ("SL", "ranhura"),
    ("POL", "polígono regular"),
    ("L", "polilinha (C fecha)"),
    ("XL", "linha de construção"),
    ("S", "selecionar"),
    ("ZE / ZW", "enquadrar tudo / zoom por janela"),
    ("U / REDO", "desfazer / refazer"),
    ("DEL", "apagar a seleção"),
    ("R", "girar 90° a forma selecionada"),
    ("OS", "liga/desliga o snap de objeto"),
    ("M / CO", "mover / copiar a seleção com ponto base"),
    ("MI / O", "espelhar por um eixo / deslocar (offset)"),
    ("F / CHA", "filete / chanfro num vértice (digite o raio)"),
    ("TR / EX", "aparar / estender linhas de construção"),
    ("ISO/ISO2/ISO3/ISO4", "perspectivas isométricas do 3D"),
];

/// Medidas digitadas: `a`, `a,b`, `a<ângulo`, `D a` (diâmetro) e `#x,y` (absoluto).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Entrada {
    pub(crate) a: f32,
    pub(crate) b: Option<f32>,
    pub(crate) ang: Option<f32>,
    pub(crate) diametro: bool,
    pub(crate) absoluto: bool,
}

pub(crate) fn entrada(texto: &str) -> Option<Entrada> {
    let mut t = texto.trim();
    let mut e = Entrada {
        a: 0.0,
        b: None,
        ang: None,
        diametro: false,
        absoluto: false,
    };
    if let Some(r) = t.strip_prefix('#') {
        e.absoluto = true;
        t = r;
    }
    t = t.strip_prefix('@').unwrap_or(t).trim();
    if let Some(r) = t.strip_prefix(['d', 'D']) {
        e.diametro = true;
        t = r.trim();
    }
    let (medidas, ang) = match t.split_once('<') {
        Some((m, a)) => (m, Some(a.trim().parse::<f32>().ok()?)),
        None => (t, None),
    };
    e.ang = ang;
    let mut nums = medidas
        .split([',', ';', ' '])
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f32>().ok());
    e.a = nums.next()??;
    e.b = match nums.next() {
        Some(n) => Some(n?),
        None => None,
    };
    if nums.next().is_some() || !e.a.is_finite() || e.b.is_some_and(|b| !b.is_finite()) {
        return None;
    }
    Some(e)
}

/// Estado da linha de comando (só interface; não entra no projeto).
pub(crate) struct CommandLine {
    pub(crate) buf: String,
    pub(crate) last: Option<Cmd>,
    /// Vista e ponto (já com snap) sob o mouse da última vez.
    pub(crate) view: ViewKind,
    pub(crate) cursor: Vec2,
    /// Zoom por janela: o próximo arrasto numa vista define a área.
    pub(crate) zoom_window: bool,
    pub(crate) zoom_start: Option<(ViewKind, Vec2)>,
    /// Instante em que o buffer virou só "R": se nada vier depois, gira a forma.
    pub(crate) r_desde: Option<f64>,
}

/// Tempo (s) esperando mais letras depois de um "R" sozinho.
pub(crate) const ESPERA_R: f64 = 0.35;

impl Default for CommandLine {
    fn default() -> Self {
        CommandLine {
            buf: String::new(),
            last: None,
            view: ViewKind::Top,
            cursor: Vec2::ZERO,
            zoom_window: false,
            zoom_start: None,
            r_desde: None,
        }
    }
}

fn sinal(v: f32) -> f32 {
    if v < 0.0 { -1.0 } else { 1.0 }
}

impl App {
    fn desenhando(&self) -> bool {
        self.draft.is_some() || self.poly.is_some()
    }

    /// Lê o teclado quando nenhum campo de texto está ativo. Devolve `true`
    /// se consumiu a entrada (os atalhos de uma tecla não devem agir).
    pub(crate) fn command_input(&mut self, ui: &egui::Ui) -> bool {
        if ui.ctx().egui_wants_keyboard_input() {
            return false;
        }
        // "R" sozinho (nada digitado depois dele) gira a forma selecionada;
        // se vierem mais letras, é um comando (REC, REDO...).
        let agora = ui.input(|i| i.time);
        if let Some(t0) = self.chrome.cmd.r_desde {
            if !self.chrome.cmd.buf.eq_ignore_ascii_case("r") {
                self.chrome.cmd.r_desde = None;
            } else if agora - t0 >= ESPERA_R {
                self.chrome.cmd.r_desde = None;
                if self.selected.is_some() {
                    self.chrome.cmd.buf.clear();
                    self.rotate_selected();
                }
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(ESPERA_R));
            }
        }
        let events = ui.input(|i| i.events.clone());
        let mut consumido = false;
        for ev in events {
            let desenhando = self.desenhando();
            match ev {
                egui::Event::Text(t) => {
                    for ch in t.chars().filter(|c| !c.is_control()) {
                        if ch == ' ' {
                            if self.chrome.cmd.buf.is_empty() {
                                continue;
                            }
                            if alias(&self.chrome.cmd.buf).is_some() {
                                self.run_command();
                            } else {
                                self.chrome.cmd.buf.push(' ');
                            }
                            consumido = true;
                            continue;
                        }
                        let numero = ch.is_ascii_digit() || ".,-<;".contains(ch);
                        let pega = !self.chrome.cmd.buf.is_empty()
                            || ch.is_alphabetic()
                            || ch == '#'
                            || ch == '@'
                            || (desenhando && numero);
                        if pega && self.chrome.cmd.buf.chars().count() < 40 {
                            self.chrome.cmd.buf.push(ch);
                            consumido = true;
                            self.chrome.cmd.r_desde = self
                                .chrome
                                .cmd
                                .buf
                                .eq_ignore_ascii_case("r")
                                .then_some(agora);
                        }
                    }
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } if !self.chrome.cmd.buf.is_empty() => {
                    self.chrome.cmd.buf.pop();
                    consumido = true;
                }
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                } => {
                    if !self.chrome.cmd.buf.is_empty() {
                        self.run_command();
                        consumido = true;
                    } else if !desenhando && let Some(c) = self.chrome.cmd.last {
                        // Enter sozinho repete o último comando
                        self.exec_cmd(c);
                        consumido = true;
                    }
                }
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } if !self.chrome.cmd.buf.is_empty()
                    || self.chrome.cmd.zoom_window
                    || self.editando() =>
                {
                    self.cancelar_edicao();
                    self.chrome.cmd.buf.clear();
                    self.chrome.cmd.zoom_window = false;
                    self.chrome.cmd.zoom_start = None;
                    consumido = true;
                }
                _ => {}
            }
        }
        consumido
    }

    /// Executa o texto do buffer.
    pub(crate) fn run_command(&mut self) {
        let texto = std::mem::take(&mut self.chrome.cmd.buf);
        let up = texto.trim().to_uppercase();
        if self.poly.is_some() && matches!(up.as_str(), "C" | "FECHAR" | "CLOSE") {
            self.finish_poly();
            return;
        }
        if let Some(c) = alias(&texto) {
            self.exec_cmd(c);
            return;
        }
        match entrada(&texto) {
            Some(e) => match self.aplicar_entrada(e) {
                Ok(()) => {}
                Err(m) => self.status = m,
            },
            None => {
                self.status = format!(
                    "Comando desconhecido: {texto}. Tente REC, C, L, SL, POL, ZE, U ou uma medida (ex.: 40,20)."
                );
            }
        }
    }

    pub(crate) fn exec_cmd(&mut self, c: Cmd) {
        let ferramenta = match c {
            Cmd::Select => Some(Tool::Select),
            Cmd::Rect => Some(Tool::Rect),
            Cmd::Circle => Some(Tool::Circle),
            Cmd::Slot => Some(Tool::Slot),
            Cmd::Polygon => Some(Tool::Polygon),
            Cmd::Poly => Some(Tool::Poly),
            Cmd::Guide => Some(Tool::Guide),
            _ => None,
        };
        if let Some(t) = ferramenta {
            self.set_tool(t);
            self.status = format!(
                "{}: {}",
                super::ribbon::tool_name(t),
                super::flow::tool_hint(t)
            );
        }
        match c {
            Cmd::ZoomExtents => {
                self.focus_content();
                self.status = "Zoom: enquadrar tudo.".into();
            }
            Cmd::ZoomWindow => {
                self.chrome.cmd.zoom_window = true;
                self.status = "Zoom janela: arraste um retângulo numa vista (Esc cancela).".into();
            }
            Cmd::Undo => self.do_undo(),
            Cmd::Redo => self.do_redo(),
            Cmd::Delete => {
                self.delete_selected();
                return; // apagar nunca se repete sozinho
            }
            Cmd::Rotate => self.rotate_selected(),
            Cmd::Editar(m) => {
                self.iniciar_edicao(m);
                if self.chrome.edit.modo.is_none() {
                    return; // sem seleção: não vira "último comando"
                }
            }
            Cmd::Persp(p) => {
                self.view3d.usar_perspectiva(p);
                if !self.layout.visible(Pane::Iso) {
                    self.layout.show(Pane::Iso);
                }
                self.status = format!("Perspectiva 3D: {}.", p.nome());
            }
            Cmd::ToggleSnap => {
                self.obj_snap = !self.obj_snap;
                self.status = format!(
                    "Snap de objeto {}.",
                    if self.obj_snap { "ligado" } else { "desligado" }
                );
            }
            _ => {}
        }
        if !matches!(c, Cmd::Undo | Cmd::Redo) {
            self.chrome.cmd.last = Some(c);
        }
    }

    /// Aplica medidas digitadas ao desenho em andamento (ou marca o ponto inicial).
    pub(crate) fn aplicar_entrada(&mut self, e: Entrada) -> Result<(), String> {
        if self.editando() {
            return self.edicao_entrada(e);
        }
        let k = self.chrome.cmd.view;
        // sem desenho em andamento: x,y marca o primeiro ponto
        if !self.desenhando() {
            let (Some(y), true) = (e.b, e.ang.is_none()) else {
                return Err(
                    "Digite o ponto inicial como x,y (ex.: #10,20) ou clique na vista.".into(),
                );
            };
            let p = Vec2::new(e.a, y);
            match self.tool {
                Tool::Rect | Tool::Circle | Tool::Slot | Tool::Polygon | Tool::Guide => {
                    self.draft = Some((k, p));
                }
                Tool::Poly => self.poly = Some((k, vec![p])),
                _ => return Err("Escolha uma ferramenta de desenho (REC, C, L…).".into()),
            }
            self.status = format!(
                "Ponto inicial {:.1}, {:.1}. Digite a medida ou clique.",
                p.x, p.y
            );
            return Ok(());
        }
        if e.a <= 0.0 || e.b.is_some_and(|b| b <= 0.0) {
            return Err("A medida precisa ser maior que zero.".into());
        }
        // direção: o ângulo digitado ou a do mouse em relação ao ponto anterior
        let base = match (&self.draft, &self.poly) {
            (Some((_, p)), _) => *p,
            (None, Some((_, pts))) => *pts.last().unwrap_or(&Vec2::ZERO),
            _ => unreachable!(),
        };
        let para_mouse = self.chrome.cmd.cursor - base;
        let dir = match e.ang {
            Some(a) => Vec2::from_angle(a.to_radians()),
            None => para_mouse.try_normalize().unwrap_or(Vec2::X),
        };
        if let Some((kind, start)) = self.draft {
            let fim = match self.tool {
                Tool::Rect => {
                    let (w, h) = (e.a, e.b.unwrap_or(e.a));
                    start + Vec2::new(w * sinal(para_mouse.x), h * sinal(para_mouse.y))
                }
                Tool::Circle => start + Vec2::X * if e.diametro { e.a / 2.0 } else { e.a },
                Tool::Slot => {
                    if let Some(l) = e.b {
                        self.slot_width = l.clamp(0.1, 500.0);
                    }
                    start + dir * e.a
                }
                Tool::Polygon | Tool::Guide => start + dir * e.a,
                _ => return Err("Digite medidas só com uma ferramenta de desenho.".into()),
            };
            self.draft = None;
            let geom = match self.tool {
                Tool::Rect => Geometry::Rect {
                    min: start.min(fim),
                    max: start.max(fim),
                    corner: Corner::default(),
                },
                Tool::Circle => Geometry::Circle {
                    center: start,
                    radius: start.distance(fim),
                },
                Tool::Slot => self.slot_geometry(start, fim),
                Tool::Polygon => self.regular_geometry(start, fim),
                _ => {
                    self.add_guide(kind, start, fim);
                    return Ok(());
                }
            };
            self.add_shape(kind, Shape::new(geom, self.new_op));
            return Ok(());
        }
        // polilinha: o próximo ponto sai a `a` mm do último
        if let Some((_, pts)) = &mut self.poly {
            let ultimo = *pts.last().unwrap_or(&Vec2::ZERO);
            pts.push(ultimo + dir * e.a);
            self.status = format!("{} ponto(s). Enter fecha a forma.", pts.len());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atalhos_do_autocad_em_portugues_e_ingles() {
        assert_eq!(alias("rec"), Some(Cmd::Rect));
        assert_eq!(alias(" C "), Some(Cmd::Circle));
        assert_eq!(alias("l"), Some(Cmd::Poly));
        assert_eq!(alias("ZE"), Some(Cmd::ZoomExtents));
        assert_eq!(alias("u"), Some(Cmd::Undo));
        assert_eq!(alias("e"), None, "E sozinho não apaga nada");
        assert_eq!(alias("40,20"), None);
    }

    #[test]
    fn medidas_digitadas() {
        let e = entrada("40,20").unwrap();
        assert_eq!((e.a, e.b, e.ang), (40.0, Some(20.0), None));
        assert_eq!(entrada("15").unwrap().b, None);
        assert_eq!(entrada("@10<45").unwrap().ang, Some(45.0));
        assert!(entrada("d 12").unwrap().diametro);
        let p = entrada("#10,-5.5").unwrap();
        assert!(p.absoluto && p.b == Some(-5.5));
        assert_eq!(entrada("12 8").unwrap().b, Some(8.0));
        assert!(entrada("abc").is_none());
        assert!(entrada("1,2,3").is_none());
        assert!(entrada("nan").is_none());
    }

    fn desenho(tool: Tool) -> App {
        let mut a = App::new();
        a.set_tool(tool);
        a.chrome.cmd.view = ViewKind::Top;
        a
    }

    fn corre(a: &mut App, t: &str) {
        a.chrome.cmd.buf = t.to_string();
        a.run_command();
    }

    #[test]
    fn retangulo_por_medida_segue_o_quadrante_do_mouse() {
        let mut a = desenho(Tool::Rect);
        corre(&mut a, "#10,10"); // ponto inicial
        assert_eq!(a.draft, Some((ViewKind::Top, Vec2::new(10.0, 10.0))));
        a.chrome.cmd.cursor = Vec2::new(0.0, 0.0); // mouse para baixo e para a esquerda
        let n = a.sk.view(ViewKind::Top).len();
        corre(&mut a, "40,20");
        assert!(a.draft.is_none());
        let s = &a.sk.view(ViewKind::Top)[n];
        match &s.geom {
            Geometry::Rect { min, max, .. } => {
                assert_eq!(
                    (*min, *max),
                    (Vec2::new(-30.0, -10.0), Vec2::new(10.0, 10.0))
                );
            }
            g => panic!("{g:?}"),
        }
    }

    #[test]
    fn circulo_por_raio_ou_diametro_e_linha_por_comprimento_e_angulo() {
        let mut a = desenho(Tool::Circle);
        a.draft = Some((ViewKind::Top, Vec2::new(5.0, 5.0)));
        corre(&mut a, "d 20");
        let Geometry::Circle { center, radius } = a.sk.view(ViewKind::Top)[0].geom else {
            panic!()
        };
        assert_eq!((center, radius), (Vec2::new(5.0, 5.0), 10.0));

        let mut a = desenho(Tool::Guide);
        a.draft = Some((ViewKind::Top, Vec2::ZERO));
        corre(&mut a, "10<90");
        let (p, q) = a.guides.view(ViewKind::Top)[0];
        assert!(p.distance(Vec2::ZERO) < 1e-4 && q.distance(Vec2::new(0.0, 10.0)) < 1e-3);

        let mut a = desenho(Tool::Poly);
        corre(&mut a, "#0,0");
        a.chrome.cmd.cursor = Vec2::new(5.0, 0.0);
        corre(&mut a, "10");
        corre(&mut a, "10<90");
        let (_, pts) = a.poly.clone().unwrap();
        assert_eq!(pts.len(), 3);
        assert!(pts[2].distance(Vec2::new(10.0, 10.0)) < 1e-3, "{pts:?}");
        corre(&mut a, "c"); // fecha
        assert!(a.poly.is_none());
        assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
    }

    #[test]
    fn comandos_trocam_a_ferramenta_e_enter_repete() {
        let mut a = App::new();
        corre(&mut a, "REC");
        assert_eq!(a.tool, Tool::Rect);
        corre(&mut a, "c");
        assert_eq!(a.tool, Tool::Circle);
        a.set_tool(Tool::Select);
        a.exec_cmd(a.chrome.cmd.last.unwrap());
        assert_eq!(a.tool, Tool::Circle, "repetiu o último comando");
        corre(&mut a, "xyz");
        assert!(a.status.contains("desconhecido"));
        corre(&mut a, "5");
        assert!(a.status.contains("ferramenta") || a.status.contains("ponto inicial"));
    }
}

#[cfg(test)]
mod perspectivas {
    use super::*;

    #[test]
    fn perspectivas_apontam_a_camera_para_o_lado_certo() {
        let mut a = App::new();
        let casos = [
            ("frente", Vec3::Z),
            ("tras", -Vec3::Z),
            ("dir", Vec3::X),
            ("esq", -Vec3::X),
        ];
        for (cmd, esperado) in casos {
            a.chrome.cmd.buf = cmd.into();
            a.run_command();
            assert!(
                a.view3d.cam_dir().distance(esperado) < 1e-3,
                "{cmd}: {:?}",
                a.view3d.cam_dir()
            );
        }
        a.chrome.cmd.buf = "cima".into();
        a.run_command();
        assert!(a.view3d.cam_dir().y > 0.99);
        a.chrome.cmd.buf = "baixo".into();
        a.run_command();
        assert!(a.view3d.cam_dir().y < -0.99);
        a.view3d.usar_perspectiva(Perspectiva::IsoTrasEsquerda);
        let d = a.view3d.cam_dir();
        assert!(d.x < 0.0 && d.z < 0.0 && d.y > 0.0, "{d:?}");
        assert_eq!(Perspectiva::TODAS.len(), 10);
    }
}
