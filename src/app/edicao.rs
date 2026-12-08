//! Comandos de edição com ponto base, como no AutoCAD: mover (M), copiar (CO),
//! espelhar (MI), deslocar (O), filete (F), chanfro (CHA), aparar (TR) e
//! estender (EX). Cada um é um modo: o usuário clica (ou digita) e Esc sai.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ModoEdicao {
    Mover,
    Copiar,
    Espelhar,
    Deslocar,
    Filete,
    Chanfro,
    Aparar,
    Estender,
}

impl ModoEdicao {
    pub(crate) fn nome(self) -> &'static str {
        match self {
            ModoEdicao::Mover => "Mover",
            ModoEdicao::Copiar => "Copiar",
            ModoEdicao::Espelhar => "Espelhar",
            ModoEdicao::Deslocar => "Deslocar",
            ModoEdicao::Filete => "Filete",
            ModoEdicao::Chanfro => "Chanfro",
            ModoEdicao::Aparar => "Aparar",
            ModoEdicao::Estender => "Estender",
        }
    }

    /// Precisa de formas selecionadas antes de começar?
    fn usa_selecao(self) -> bool {
        matches!(
            self,
            ModoEdicao::Mover | ModoEdicao::Copiar | ModoEdicao::Espelhar | ModoEdicao::Deslocar
        )
    }
}

/// Estado do modo de edição em andamento.
pub(crate) struct Edicao {
    pub(crate) modo: Option<ModoEdicao>,
    /// Primeiro ponto (base do deslocamento ou 1º ponto do eixo) e a vista dele.
    pub(crate) base: Option<(ViewKind, Vec2)>,
    /// Distância do Deslocar ou raio do Filete/Chanfro (mm).
    pub(crate) valor: f32,
}

impl Default for Edicao {
    fn default() -> Self {
        Edicao {
            modo: None,
            base: None,
            valor: 3.0,
        }
    }
}

fn para_mundo(kind: ViewKind, d: Vec2) -> Vec3 {
    match kind {
        ViewKind::Top => Vec3::new(d.x, 0.0, -d.y),
        ViewKind::Front => Vec3::new(d.x, d.y, 0.0),
        ViewKind::Right => Vec3::new(0.0, d.y, -d.x),
    }
}

/// Pontos da reta `a`–`b` que cruzam o segmento `c`–`d`: parâmetro `t` em `a`–`b`
/// (de 0 a 1 dentro do segmento; fora dele, na reta).
fn cruza_na_reta(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<f32> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den.abs() < 1e-9 {
        return None;
    }
    let q = c - a;
    let t = q.perp_dot(s) / den;
    let u = q.perp_dot(r) / den;
    (-1e-4..=1.0 + 1e-4).contains(&u).then_some(t)
}

impl App {
    pub(crate) fn editando(&self) -> bool {
        self.chrome.edit.modo.is_some()
    }

    pub(crate) fn cancelar_edicao(&mut self) {
        if self.chrome.edit.modo.take().is_some() {
            self.chrome.edit.base = None;
            self.status = "Comando cancelado.".into();
        }
    }

    pub(crate) fn iniciar_edicao(&mut self, modo: ModoEdicao) {
        if modo.usa_selecao() && self.todas_selecionadas().is_empty() {
            self.status = format!(
                "{}: selecione formas antes (clique, Ctrl+clique ou janela).",
                modo.nome()
            );
            return;
        }
        self.set_tool(Tool::Select);
        self.chrome.edit.modo = Some(modo);
        self.chrome.edit.base = None;
        self.status = self.prompt_edicao();
    }

    /// Instrução do passo atual.
    pub(crate) fn prompt_edicao(&self) -> String {
        let e = &self.chrome.edit;
        let Some(m) = e.modo else {
            return String::new();
        };
        let passo = match (m, e.base.is_some()) {
            (ModoEdicao::Mover | ModoEdicao::Copiar, false) => "clique o ponto base".to_string(),
            (ModoEdicao::Mover, true) => {
                "clique o destino (ou digite dx,dy · distância<ângulo)".into()
            }
            (ModoEdicao::Copiar, true) => {
                "clique o destino de cada cópia (ou digite dx,dy); Esc termina".into()
            }
            (ModoEdicao::Espelhar, false) => "clique o 1º ponto do eixo".into(),
            (ModoEdicao::Espelhar, true) => {
                "clique o 2º ponto do eixo (cria a cópia espelhada)".into()
            }
            (ModoEdicao::Deslocar, _) => format!(
                "distância {:.1} mm (digite outra); clique do lado para onde deslocar",
                e.valor
            ),
            (ModoEdicao::Filete | ModoEdicao::Chanfro, _) => format!(
                "raio/medida {:.1} mm (digite outra); clique num vértice de retângulo ou polilinha",
                e.valor
            ),
            (ModoEdicao::Aparar, _) => "clique na parte da linha de construção a remover".into(),
            (ModoEdicao::Estender, _) => {
                "clique perto da ponta da linha de construção a estender".into()
            }
        };
        format!("{}: {passo}. Esc cancela.", m.nome())
    }

    /// Valor digitado durante o comando (deslocamento, distância ou raio).
    pub(crate) fn edicao_entrada(&mut self, e: command::Entrada) -> Result<(), String> {
        let Some(m) = self.chrome.edit.modo else {
            return Err("nenhum comando de edição ativo".into());
        };
        match m {
            ModoEdicao::Mover | ModoEdicao::Copiar => {
                let Some((k, base)) = self.chrome.edit.base else {
                    return Err("clique primeiro o ponto base".into());
                };
                let d = match (e.b, e.ang) {
                    (_, Some(a)) => Vec2::from_angle(a.to_radians()) * e.a,
                    (Some(y), None) => Vec2::new(e.a, y),
                    (None, None) => {
                        let dir = (self.chrome.cmd.cursor - base)
                            .try_normalize()
                            .unwrap_or(Vec2::X);
                        dir * e.a
                    }
                };
                self.aplicar_deslocamento(k, d);
                Ok(())
            }
            ModoEdicao::Deslocar | ModoEdicao::Filete | ModoEdicao::Chanfro => {
                if e.a <= 0.0 {
                    return Err("a medida precisa ser maior que zero".into());
                }
                self.chrome.edit.valor = e.a;
                self.status = self.prompt_edicao();
                Ok(())
            }
            _ => Err("este comando é só com cliques".into()),
        }
    }

    fn aplicar_deslocamento(&mut self, kind: ViewKind, d: Vec2) {
        let itens = self.itens_da_selecao();
        if itens.is_empty() {
            return;
        }
        let world = para_mundo(kind, d);
        match self.chrome.edit.modo {
            Some(ModoEdicao::Copiar) => {
                self.push_undo_named("Copiar formas");
                let novos = self.copiar_itens(&itens, world);
                self.status = format!(
                    "{} cópia(s) criada(s). Clique outro destino ou Esc.",
                    novos.len()
                );
            }
            _ => {
                self.push_undo_named("Mover formas");
                self.move_shapes(&itens, world);
                self.chrome.edit.modo = None;
                self.chrome.edit.base = None;
                self.status = format!("{} forma(s) movida(s) {:.1} mm.", itens.len(), d.length());
            }
        }
    }

    /// Clique `p` (ponto do desenho, já com snap) na vista `kind` durante um comando.
    pub(crate) fn edicao_clique(&mut self, kind: ViewKind, p: Vec2, zoom: f32) {
        let Some(m) = self.chrome.edit.modo else {
            return;
        };
        match m {
            ModoEdicao::Mover | ModoEdicao::Copiar => match self.chrome.edit.base {
                None => {
                    self.chrome.edit.base = Some((kind, p));
                    self.status = self.prompt_edicao();
                }
                Some((k, base)) if k == kind => self.aplicar_deslocamento(kind, p - base),
                Some(_) => self.status = "Clique na mesma vista do ponto base.".into(),
            },
            ModoEdicao::Espelhar => match self.chrome.edit.base {
                None => {
                    self.chrome.edit.base = Some((kind, p));
                    self.status = self.prompt_edicao();
                }
                Some((k, a)) if k == kind => self.espelhar_selecao(kind, a, p),
                Some(_) => self.status = "Clique na mesma vista do 1º ponto.".into(),
            },
            ModoEdicao::Deslocar => self.deslocar_selecao(kind, p),
            ModoEdicao::Filete | ModoEdicao::Chanfro => {
                self.cantos_em(kind, p, zoom, m == ModoEdicao::Chanfro)
            }
            ModoEdicao::Aparar => self.aparar_guia(kind, p, zoom),
            ModoEdicao::Estender => self.estender_guia(kind, p, zoom),
        }
    }

    fn espelhar_selecao(&mut self, kind: ViewKind, a: Vec2, b: Vec2) {
        if a.distance(b) < 1e-3 {
            self.status = "Os dois pontos do eixo precisam ser diferentes.".into();
            return;
        }
        let alvos: Vec<(ViewKind, usize)> = self
            .todas_selecionadas()
            .into_iter()
            .filter(|(k, _)| *k == kind)
            .collect();
        let mut novos = vec![];
        let mut copias = vec![];
        for (k, i) in &alvos {
            if let Some(c) = self.sk.view(*k)[*i].reflected(a, b) {
                copias.push((*k, c));
            }
        }
        if copias.is_empty() {
            self.status =
                "Nada a espelhar nesta vista (as formas selecionadas são de outra).".into();
            return;
        }
        self.push_undo_named("Espelhar formas");
        for (k, mut c) in copias {
            c.group = 0;
            c.auto = false;
            self.sk.view_mut(k).push(c);
            novos.push((k, self.sk.view(k).len() - 1));
        }
        let n = novos.len();
        self.definir_selecao(novos);
        self.chrome.edit.modo = None;
        self.chrome.edit.base = None;
        self.dirty = true;
        self.status = format!("{n} cópia(s) espelhada(s).");
    }

    fn deslocar_selecao(&mut self, kind: ViewKind, p: Vec2) {
        let d = self.chrome.edit.valor;
        let alvos: Vec<(ViewKind, usize)> = self
            .todas_selecionadas()
            .into_iter()
            .filter(|(k, _)| *k == kind)
            .collect();
        let mut novas = vec![];
        for (k, i) in &alvos {
            let s = &self.sk.view(*k)[*i];
            let delta = if s.contains(p) { -d } else { d };
            if let Some(mut o) = crate::solid::offset_shape(s, delta) {
                o.group = 0;
                o.auto = false;
                novas.push((*k, o));
            }
        }
        if novas.is_empty() {
            self.status = "Não foi possível deslocar (a forma sumiria ou é de outra vista).".into();
            return;
        }
        self.push_undo_named("Deslocar formas");
        let mut idx = vec![];
        for (k, o) in novas {
            self.sk.view_mut(k).push(o);
            idx.push((k, self.sk.view(k).len() - 1));
        }
        let n = idx.len();
        self.definir_selecao(idx);
        self.dirty = true;
        self.status =
            format!("{n} forma(s) deslocada(s) {d:.1} mm. Clique outro lado para repetir ou Esc.");
    }

    fn cantos_em(&mut self, kind: ViewKind, p: Vec2, zoom: f32, chanfro: bool) {
        let tol = 14.0 / zoom.max(0.001);
        let mut melhor: Option<(f32, usize, usize)> = None;
        for (si, s) in self.sk.view(kind).iter().enumerate() {
            if !self.sk.is_pickable(s) {
                continue;
            }
            for (vi, v) in s.vertices().iter().enumerate() {
                let d = v.distance(p);
                if d <= tol && melhor.is_none_or(|m| d < m.0) {
                    melhor = Some((d, si, vi));
                }
            }
        }
        let Some((_, si, vi)) = melhor else {
            self.status = "Clique mais perto de um vértice de retângulo ou polilinha.".into();
            return;
        };
        self.push_undo_named(if chanfro { "Chanfro" } else { "Filete" });
        let r = self.chrome.edit.valor;
        if self.sk.view_mut(kind)[si].set_corner(vi, r, chanfro) {
            self.dirty = true;
            self.status = format!(
                "{} de {r:.1} mm aplicado.",
                if chanfro { "Chanfro" } else { "Filete" }
            );
        }
    }

    /// Segmentos (outras guias e arestas das formas) que cortam uma guia.
    fn segmentos_da_vista(&self, kind: ViewKind, sem_guia: usize) -> Vec<(Vec2, Vec2)> {
        let mut v: Vec<(Vec2, Vec2)> = self
            .guides
            .view(kind)
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != sem_guia)
            .map(|(_, g)| *g)
            .collect();
        for s in self.sk.view(kind).iter().filter(|s| self.sk.is_visible(s)) {
            let o = s.outline();
            for i in 0..o.len() {
                v.push((o[i], o[(i + 1) % o.len()]));
            }
        }
        v
    }

    fn aparar_guia(&mut self, kind: ViewKind, p: Vec2, zoom: f32) {
        let Some(gi) = self.guide_hit(kind, p, 8.0 / zoom.max(0.001)) else {
            self.status = "Clique sobre uma linha de construção.".into();
            return;
        };
        let (a, b) = self.guides.view(kind)[gi];
        let len2 = (b - a).length_squared().max(1e-9);
        let tc = ((p - a).dot(b - a) / len2).clamp(0.0, 1.0);
        let mut ts: Vec<f32> = self
            .segmentos_da_vista(kind, gi)
            .iter()
            .filter_map(|(c, d)| cruza_na_reta(a, b, *c, *d))
            .filter(|t| *t > 1e-4 && *t < 1.0 - 1e-4)
            .collect();
        ts.sort_by(f32::total_cmp);
        let lo = ts.iter().rev().find(|t| **t <= tc).copied();
        let hi = ts.iter().find(|t| **t >= tc).copied();
        let ponto = |t: f32| a + (b - a) * t;
        let novas: Vec<(Vec2, Vec2)> = match (lo, hi) {
            (Some(l), Some(h)) => vec![(a, ponto(l)), (ponto(h), b)],
            (Some(l), None) => vec![(a, ponto(l))],
            (None, Some(h)) => vec![(ponto(h), b)],
            (None, None) => {
                self.status = "Esta linha não cruza nada: nada a aparar.".into();
                return;
            }
        };
        self.push_undo_named("Aparar");
        let g = self.guides.view_mut(kind);
        g.remove(gi);
        for n in novas {
            g.push(n);
        }
        self.sel_guide = None;
        self.dirty = true;
        self.status = "Linha aparada.".into();
    }

    fn estender_guia(&mut self, kind: ViewKind, p: Vec2, zoom: f32) {
        let Some(gi) = self.guide_hit(kind, p, 12.0 / zoom.max(0.001)) else {
            self.status = "Clique perto da ponta de uma linha de construção.".into();
            return;
        };
        let (a, b) = self.guides.view(kind)[gi];
        let pelo_fim = p.distance(b) < p.distance(a);
        let (de, para) = if pelo_fim { (a, b) } else { (b, a) };
        // semirreta saindo da ponta escolhida, para fora da linha
        let alvo_t = self
            .segmentos_da_vista(kind, gi)
            .iter()
            .filter_map(|(c, d)| cruza_na_reta(de, para, *c, *d))
            .filter(|t| *t > 1.0 + 1e-4)
            .min_by(f32::total_cmp);
        let Some(t) = alvo_t else {
            self.status = "Nada no caminho para estender até lá.".into();
            return;
        };
        let novo = de + (para - de) * t;
        self.push_undo_named("Estender");
        self.guides.view_mut(kind)[gi] = if pelo_fim { (a, novo) } else { (novo, b) };
        self.dirty = true;
        self.status = "Linha estendida.".into();
    }

    /// Desenha a pré-visualização do comando sob o mouse.
    pub(crate) fn edicao_previa(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        vw: View2D,
        kind: ViewKind,
        hover: Vec2,
    ) {
        let Some(m) = self.chrome.edit.modo else {
            return;
        };
        let cor = Color32::from_rgb(255, 235, 60);
        let Some((k, base)) = self.chrome.edit.base.filter(|(k, _)| *k == kind) else {
            return;
        };
        let _ = k;
        let (sb, sh) = (to_screen(rect, vw, base), to_screen(rect, vw, hover));
        match m {
            ModoEdicao::Mover | ModoEdicao::Copiar => {
                painter.extend(egui::Shape::dashed_line(
                    &[sb, sh],
                    Stroke::new(1.0, cor),
                    6.0,
                    4.0,
                ));
                let d = hover - base;
                for (v, _, s) in self
                    .itens_da_selecao()
                    .iter()
                    .filter(|(v, _, _)| *v == kind)
                {
                    let _ = v;
                    let mut c = s.clone();
                    c.translate(d);
                    let pts: Vec<Pos2> = c
                        .outline()
                        .iter()
                        .map(|q| to_screen(rect, vw, *q))
                        .collect();
                    painter.add(egui::Shape::closed_line(
                        pts,
                        Stroke::new(1.0, cor.gamma_multiply(0.7)),
                    ));
                }
                painter.text(
                    sh + egui::vec2(10.0, 10.0),
                    Align2::LEFT_TOP,
                    format!("{:.1} mm", d.length()),
                    FontId::proportional(12.0),
                    cor,
                );
            }
            ModoEdicao::Espelhar => {
                painter.extend(egui::Shape::dashed_line(
                    &[sb, sh],
                    Stroke::new(1.0, cor),
                    8.0,
                    4.0,
                ));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Shape {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(x0, y0),
                max: Vec2::new(x1, y1),
                corner: Corner::default(),
            },
            Op::Add,
        )
    }

    fn app_com(shapes: &[Shape]) -> App {
        let mut a = App::new();
        a.snap = 0.0;
        for s in shapes {
            a.add_shape(ViewKind::Top, s.clone());
        }
        a.set_tool(Tool::Select);
        a
    }

    #[test]
    fn mover_com_ponto_base_e_digitando() {
        let mut a = app_com(&[rect(0.0, 0.0, 10.0, 5.0)]);
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Mover);
        a.edicao_clique(ViewKind::Top, Vec2::new(0.0, 0.0), 1.0);
        a.edicao_clique(ViewKind::Top, Vec2::new(30.0, 20.0), 1.0);
        let c = a.sk.view(ViewKind::Top)[0].center();
        assert!((c - Vec2::new(35.0, 22.5)).length() < 1e-3, "{c:?}");
        assert!(
            a.chrome.edit.modo.is_none(),
            "mover termina depois do destino"
        );
        a.do_undo();
        assert!((a.sk.view(ViewKind::Top)[0].center() - Vec2::new(5.0, 2.5)).length() < 1e-3);
        // digitando dx,dy (o desfazer limpou a seleção)
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Mover);
        a.edicao_clique(ViewKind::Top, Vec2::ZERO, 1.0);
        a.edicao_entrada(command::entrada("10,-4").unwrap())
            .unwrap();
        assert!((a.sk.view(ViewKind::Top)[0].center() - Vec2::new(15.0, -1.5)).length() < 1e-3);
        // sem seleção não começa
        a.selected = None;
        a.limpar_extras();
        a.iniciar_edicao(ModoEdicao::Mover);
        assert!(a.chrome.edit.modo.is_none() && a.status.contains("selecione"));
    }

    #[test]
    fn copiar_repete_ate_esc() {
        let mut a = app_com(&[rect(0.0, 0.0, 10.0, 5.0)]);
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Copiar);
        a.edicao_clique(ViewKind::Top, Vec2::ZERO, 1.0);
        a.edicao_clique(ViewKind::Top, Vec2::new(20.0, 0.0), 1.0);
        a.edicao_clique(ViewKind::Top, Vec2::new(40.0, 0.0), 1.0);
        assert_eq!(a.sk.view(ViewKind::Top).len(), 3, "original + 2 cópias");
        assert!(a.chrome.edit.modo.is_some());
        a.cancelar_edicao();
        assert!(!a.editando());
    }

    #[test]
    fn espelhar_por_eixo_inclinado_e_vertical() {
        let mut a = app_com(&[rect(0.0, 0.0, 10.0, 5.0)]);
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Espelhar);
        a.edicao_clique(ViewKind::Top, Vec2::new(20.0, -5.0), 1.0);
        a.edicao_clique(ViewKind::Top, Vec2::new(20.0, 5.0), 1.0); // eixo x = 20
        let e = &a.sk.view(ViewKind::Top)[1];
        assert!(
            matches!(e.geom, Geometry::Rect { .. }),
            "eixo vertical mantém o retângulo"
        );
        assert!((e.center().x - 35.0).abs() < 1e-3);
        // eixo a 45°: o retângulo vira polígono com a mesma área
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Espelhar);
        a.edicao_clique(ViewKind::Top, Vec2::new(0.0, 0.0), 1.0);
        a.edicao_clique(ViewKind::Top, Vec2::new(10.0, 10.0), 1.0);
        let p = &a.sk.view(ViewKind::Top)[2];
        assert!(matches!(p.geom, Geometry::Poly { .. }));
        let area = crate::sketch::signed_area(&p.outline());
        assert!((area - 50.0).abs() < 1e-2 && area > 0.0, "área {area}");
    }

    #[test]
    fn deslocar_para_fora_e_para_dentro() {
        let mut a = app_com(&[rect(0.0, 0.0, 20.0, 10.0)]);
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.iniciar_edicao(ModoEdicao::Deslocar);
        a.edicao_entrada(command::entrada("2").unwrap()).unwrap();
        a.edicao_clique(ViewKind::Top, Vec2::new(30.0, 5.0), 1.0); // fora: cresce
        assert_eq!(a.sk.view(ViewKind::Top)[1].size(), Some((24.0, 14.0)));
        a.definir_selecao(vec![(ViewKind::Top, 0)]);
        a.edicao_clique(ViewKind::Top, Vec2::new(10.0, 5.0), 1.0); // dentro: encolhe
        assert_eq!(a.sk.view(ViewKind::Top)[2].size(), Some((16.0, 6.0)));
        // polígono: usa o offset real
        let tri = Shape::new(
            Geometry::Poly {
                pts: vec![
                    Vec2::new(0.0, 0.0),
                    Vec2::new(30.0, 0.0),
                    Vec2::new(0.0, 30.0),
                ],
                corners: vec![Corner::default(); 3],
            },
            Op::Add,
        );
        let menor = crate::solid::offset_shape(&tri, -2.0).unwrap();
        assert!(
            crate::sketch::signed_area(&menor.outline())
                < crate::sketch::signed_area(&tri.outline())
        );
        assert!(crate::solid::offset_shape(&rect(0.0, 0.0, 3.0, 3.0), -5.0).is_none());
    }

    #[test]
    fn filete_e_chanfro_em_vertices() {
        let mut a = app_com(&[rect(0.0, 0.0, 20.0, 10.0)]);
        a.iniciar_edicao(ModoEdicao::Filete);
        a.edicao_entrada(command::entrada("3").unwrap()).unwrap();
        a.edicao_clique(ViewKind::Top, Vec2::new(0.3, 0.2), 1.0);
        let Geometry::Rect { corner, .. } = a.sk.view(ViewKind::Top)[0].geom else {
            panic!()
        };
        assert_eq!((corner.size, corner.chamfer), (3.0, false));
        a.iniciar_edicao(ModoEdicao::Chanfro);
        a.edicao_clique(ViewKind::Top, Vec2::new(19.8, 9.9), 1.0);
        let Geometry::Rect { corner, .. } = a.sk.view(ViewKind::Top)[0].geom else {
            panic!()
        };
        assert!(corner.chamfer);
        // longe de qualquer vértice: nada
        a.iniciar_edicao(ModoEdicao::Filete);
        a.edicao_clique(ViewKind::Top, Vec2::new(10.0, 5.0), 10.0);
        assert!(a.status.contains("mais perto"));
    }

    #[test]
    fn aparar_e_estender_linhas_de_construcao() {
        let mut a = App::new();
        a.snap = 0.0;
        // linha horizontal cruzada por duas verticais
        a.guides
            .view_mut(ViewKind::Top)
            .push((Vec2::new(0.0, 0.0), Vec2::new(30.0, 0.0)));
        a.guides
            .view_mut(ViewKind::Top)
            .push((Vec2::new(10.0, -5.0), Vec2::new(10.0, 5.0)));
        a.guides
            .view_mut(ViewKind::Top)
            .push((Vec2::new(20.0, -5.0), Vec2::new(20.0, 5.0)));
        a.iniciar_edicao(ModoEdicao::Aparar);
        a.edicao_clique(ViewKind::Top, Vec2::new(15.0, 0.0), 10.0); // trecho do meio sai
        let g = a.guides.view(ViewKind::Top);
        assert_eq!(g.len(), 4, "duas verticais + dois pedaços: {g:?}");
        assert!(
            g.iter()
                .any(|s| s.0.distance(Vec2::ZERO) < 1e-3 && (s.1.x - 10.0).abs() < 1e-3)
        );
        assert!(
            g.iter()
                .any(|s| (s.0.x - 20.0).abs() < 1e-3 && (s.1.x - 30.0).abs() < 1e-3)
        );
        // estender: uma curta que aponta para a vertical em x = 20
        let mut b = App::new();
        b.guides
            .view_mut(ViewKind::Top)
            .push((Vec2::new(0.0, 0.0), Vec2::new(8.0, 0.0)));
        b.guides
            .view_mut(ViewKind::Top)
            .push((Vec2::new(20.0, -5.0), Vec2::new(20.0, 5.0)));
        b.iniciar_edicao(ModoEdicao::Estender);
        b.edicao_clique(ViewKind::Top, Vec2::new(7.5, 0.0), 10.0);
        let (p, q) = b.guides.view(ViewKind::Top)[0];
        assert!(
            p.distance(Vec2::ZERO) < 1e-3 && (q.x - 20.0).abs() < 1e-3,
            "{p:?} {q:?}"
        );
    }
}
