//! Ícones vetoriais simples desenhados com o painter do egui (sem arquivos de
//! imagem nem dependências). Cada ícone usa coordenadas de 0 a 1.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Select,
    Rect,
    Circle,
    Slot,
    Polygon,
    Triangle,
    Polyline,
    Guide,
    Base,
    Join,
    Cut,
    Rotate,
    Delete,
    Undo,
    Redo,
    Save,
    Open,
    HoleOnFace,
    Text,
    Vent,
    Dots,
    Screw,
    Box,
    Lid,
    Mark,
    Assembly,
    Chip,
    Library,
    Thickness,
    Wireframe,
    Projection,
    Fit,
    ExportStl,
    Duplicate,
    Floor,
    Object,
    // um ícone por ação (P7): variantes que antes dividiam o desenho de outra
    Hinge,
    Ear,
    Corner,
    Checklist,
    AllChips,
    FocusChip,
    NewBox,
    NewLid,
    RemoveBox,
    RemoveScrews,
    FreeScrew,
    Export3mf,
    FitSel,
}

#[cfg(test)]
impl Icon {
    /// Todos os ícones, na ordem da declaração (catálogo da documentação).
    pub(crate) const TODOS: [Icon; 49] = [
        Icon::Select,
        Icon::Rect,
        Icon::Circle,
        Icon::Slot,
        Icon::Polygon,
        Icon::Triangle,
        Icon::Polyline,
        Icon::Guide,
        Icon::Base,
        Icon::Join,
        Icon::Cut,
        Icon::Rotate,
        Icon::Delete,
        Icon::Undo,
        Icon::Redo,
        Icon::Save,
        Icon::Open,
        Icon::HoleOnFace,
        Icon::Text,
        Icon::Vent,
        Icon::Dots,
        Icon::Screw,
        Icon::Box,
        Icon::Lid,
        Icon::Mark,
        Icon::Assembly,
        Icon::Chip,
        Icon::Library,
        Icon::Thickness,
        Icon::Wireframe,
        Icon::Projection,
        Icon::Fit,
        Icon::ExportStl,
        Icon::Duplicate,
        Icon::Floor,
        Icon::Object,
        Icon::Hinge,
        Icon::Ear,
        Icon::Corner,
        Icon::Checklist,
        Icon::AllChips,
        Icon::FocusChip,
        Icon::NewBox,
        Icon::NewLid,
        Icon::RemoveBox,
        Icon::RemoveScrews,
        Icon::FreeScrew,
        Icon::Export3mf,
        Icon::FitSel,
    ];
}

/// Cada ação da interface e o ícone que a representa. É a única fonte dos
/// ícones dos botões (barra, acesso rápido e painel de objetos): o teste
/// `cada_acao_tem_um_icone_so_dela` falha se duas ações diferentes dividirem
/// o mesmo desenho. A mesma ação em dois lugares (Salvar na barra e na aba
/// Imprimir, Excluir em formas e objetos) usa a mesma variante.
macro_rules! acoes {
    ($($nome:ident => $icone:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(crate) enum Acao { $($nome),* }

        impl Acao {
            #[cfg(test)]
            pub(crate) const TODAS: &'static [Acao] = &[$(Acao::$nome),*];

            pub(crate) fn icone(self) -> Icon {
                match self { $(Acao::$nome => Icon::$icone),* }
            }
        }
    };
}

acoes! {
    Salvar => Save,
    Abrir => Open,
    Refazer => Redo,
    Desfazer => Undo,
    Selecionar => Select,
    Retangulo => Rect,
    Circulo => Circle,
    Ranhura => Slot,
    Poligono => Polygon,
    Polilinha => Polyline,
    Construcao => Guide,
    Base => Base,
    Saliencia => Join,
    Corte => Cut,
    Girar => Rotate,
    Excluir => Delete,
    FuroNaFace => HoleOnFace,
    Fixacao => Screw,
    Texto => Text,
    Ventilacao => Vent,
    Textura => Dots,
    NovaCaixa => NewBox,
    NovaTampa => NewLid,
    MarcarTudo => Mark,
    RemoverCaixaGerada => RemoveBox,
    ParafusoLivre => FreeScrew,
    RemoverParafusos => RemoveScrews,
    Dobradica => Hinge,
    Cantos => Corner,
    Orelhas => Ear,
    SoEste => FocusChip,
    Todos => AllChips,
    PecaCaixa => Box,
    PecaTampa => Lid,
    Montagem => Assembly,
    Biblioteca => Library,
    Moldes => Chip,
    Objetos3d => Object,
    Espessura => Thickness,
    Verificar => Checklist,
    Arame => Wireframe,
    Projecoes => Projection,
    Enquadrar => Fit,
    EnquadrarSelecao => FitSel,
    ExportarStl => ExportStl,
    Exportar3mf => Export3mf,
    Assentar => Floor,
    Duplicar => Duplicate,
}

/// Cor de destaque (selecionado) e de traço padrão.
pub(crate) const ACCENT: Color32 = Color32::from_rgb(86, 156, 235);

impl Icon {
    /// Desenha o ícone dentro de `r`.
    pub(crate) fn paint(self, p: &Painter, r: Rect, color: Color32) {
        let st = Stroke::new((r.width() / 14.0).max(1.4), color);
        let at = |u: f32, v: f32| Pos2::new(r.min.x + u * r.width(), r.min.y + v * r.height());
        let line = |pts: &[(f32, f32)]| {
            let v: Vec<Pos2> = pts.iter().map(|(u, w)| at(*u, *w)).collect();
            p.add(egui::Shape::line(v, st));
        };
        let closed = |pts: &[(f32, f32)]| {
            let v: Vec<Pos2> = pts.iter().map(|(u, w)| at(*u, *w)).collect();
            p.add(egui::Shape::closed_line(v, st));
        };
        let rect = |u0: f32, v0: f32, u1: f32, v1: f32| {
            p.rect_stroke(
                Rect::from_two_pos(at(u0, v0), at(u1, v1)),
                1.0,
                st,
                egui::StrokeKind::Middle,
            );
        };
        let circle = |u: f32, v: f32, rad: f32| {
            p.circle_stroke(at(u, v), rad * r.width(), st);
        };
        let fill = |pts: &[(f32, f32)]| {
            let v: Vec<Pos2> = pts.iter().map(|(u, w)| at(*u, *w)).collect();
            p.add(egui::Shape::convex_polygon(v, color, Stroke::NONE));
        };
        let dashed = |a: (f32, f32), b: (f32, f32)| {
            p.extend(egui::Shape::dashed_line(
                &[at(a.0, a.1), at(b.0, b.1)],
                st,
                r.width() * 0.16,
                r.width() * 0.1,
            ));
        };
        match self {
            Icon::Select => {
                closed(&[
                    (0.2, 0.1),
                    (0.2, 0.8),
                    (0.4, 0.62),
                    (0.55, 0.92),
                    (0.66, 0.86),
                    (0.52, 0.58),
                    (0.78, 0.58),
                ]);
            }
            Icon::Rect => rect(0.12, 0.24, 0.88, 0.76),
            Icon::Circle => circle(0.5, 0.5, 0.36),
            Icon::Slot => {
                line(&[(0.3, 0.3), (0.7, 0.3)]);
                line(&[(0.3, 0.7), (0.7, 0.7)]);
                p.add(egui::Shape::line(
                    arc(at(0.3, 0.5), r.width() * 0.2, 90.0, 270.0),
                    st,
                ));
                p.add(egui::Shape::line(
                    arc(at(0.7, 0.5), r.width() * 0.2, -90.0, 90.0),
                    st,
                ));
            }
            Icon::Polygon => closed(&[
                (0.5, 0.1),
                (0.86, 0.3),
                (0.86, 0.7),
                (0.5, 0.9),
                (0.14, 0.7),
                (0.14, 0.3),
            ]),
            Icon::Triangle => closed(&[(0.5, 0.14), (0.88, 0.84), (0.12, 0.84)]),
            Icon::Polyline => {
                line(&[(0.12, 0.8), (0.34, 0.25), (0.6, 0.65), (0.88, 0.18)]);
                for (u, v) in [(0.12, 0.8), (0.34, 0.25), (0.6, 0.65), (0.88, 0.18)] {
                    p.circle_filled(at(u, v), r.width() * 0.05, color);
                }
            }
            Icon::Guide => {
                dashed((0.1, 0.85), (0.9, 0.15));
                p.circle_filled(at(0.1, 0.85), r.width() * 0.05, color);
                p.circle_filled(at(0.9, 0.15), r.width() * 0.05, color);
            }
            Icon::Base => {
                rect(0.16, 0.16, 0.84, 0.84);
                line(&[(0.5, 0.32), (0.5, 0.68)]);
                line(&[(0.32, 0.5), (0.68, 0.5)]);
            }
            Icon::Join => {
                rect(0.1, 0.34, 0.62, 0.9);
                rect(0.38, 0.1, 0.9, 0.62);
            }
            Icon::Cut => {
                rect(0.14, 0.14, 0.86, 0.86);
                line(&[(0.32, 0.5), (0.68, 0.5)]);
            }
            Icon::Rotate => {
                p.add(egui::Shape::line(
                    arc(at(0.5, 0.5), r.width() * 0.34, -30.0, 250.0),
                    st,
                ));
                fill(&[(0.82, 0.22), (0.9, 0.5), (0.62, 0.42)]);
            }
            Icon::Delete => {
                line(&[(0.22, 0.22), (0.78, 0.78)]);
                line(&[(0.78, 0.22), (0.22, 0.78)]);
            }
            Icon::Undo => {
                line(&[(0.78, 0.76), (0.78, 0.5), (0.4, 0.5)]);
                fill(&[(0.24, 0.5), (0.46, 0.3), (0.46, 0.7)]);
            }
            Icon::Redo => {
                line(&[(0.22, 0.76), (0.22, 0.5), (0.6, 0.5)]);
                fill(&[(0.76, 0.5), (0.54, 0.3), (0.54, 0.7)]);
            }
            Icon::Save => {
                closed(&[
                    (0.14, 0.14),
                    (0.74, 0.14),
                    (0.86, 0.26),
                    (0.86, 0.86),
                    (0.14, 0.86),
                ]);
                rect(0.3, 0.14, 0.64, 0.38);
                rect(0.28, 0.56, 0.72, 0.86);
            }
            Icon::Open => {
                closed(&[
                    (0.1, 0.24),
                    (0.38, 0.24),
                    (0.46, 0.34),
                    (0.9, 0.34),
                    (0.9, 0.82),
                    (0.1, 0.82),
                ]);
            }
            Icon::HoleOnFace => {
                closed(&[
                    (0.12, 0.34),
                    (0.62, 0.34),
                    (0.88, 0.2),
                    (0.88, 0.6),
                    (0.62, 0.86),
                    (0.12, 0.86),
                ]);
                circle(0.4, 0.6, 0.14);
            }
            Icon::Text => {
                line(&[(0.2, 0.2), (0.8, 0.2)]);
                line(&[(0.5, 0.2), (0.5, 0.84)]);
                line(&[(0.38, 0.84), (0.62, 0.84)]);
            }
            Icon::Vent => {
                for v in [0.22, 0.4, 0.58, 0.76] {
                    line(&[(0.2, v), (0.8, v)]);
                }
            }
            Icon::Dots => {
                for u in [0.25, 0.5, 0.75] {
                    for v in [0.25, 0.5, 0.75] {
                        p.circle_filled(at(u, v), r.width() * 0.06, color);
                    }
                }
            }
            Icon::Screw => {
                // parafuso de lado: cabeça, haste com rosca e ponta
                closed(&[(0.2, 0.1), (0.8, 0.1), (0.8, 0.24), (0.2, 0.24)]);
                closed(&[
                    (0.4, 0.24),
                    (0.6, 0.24),
                    (0.6, 0.78),
                    (0.5, 0.92),
                    (0.4, 0.78),
                ]);
                line(&[(0.4, 0.4), (0.6, 0.34)]);
                line(&[(0.4, 0.54), (0.6, 0.48)]);
                line(&[(0.4, 0.68), (0.6, 0.62)]);
            }
            Icon::Box => {
                // caixa aberta: boca em cima, paredes e fundo
                closed(&[(0.12, 0.34), (0.5, 0.2), (0.88, 0.34), (0.5, 0.48)]);
                line(&[
                    (0.12, 0.34),
                    (0.12, 0.72),
                    (0.5, 0.88),
                    (0.88, 0.72),
                    (0.88, 0.34),
                ]);
                line(&[(0.5, 0.48), (0.5, 0.88)]);
            }
            Icon::Lid => {
                closed(&[(0.5, 0.28), (0.88, 0.46), (0.5, 0.64), (0.12, 0.46)]);
                line(&[
                    (0.12, 0.46),
                    (0.12, 0.58),
                    (0.5, 0.76),
                    (0.88, 0.58),
                    (0.88, 0.46),
                ]);
                line(&[(0.5, 0.64), (0.5, 0.76)]);
            }
            Icon::Mark => {
                // caixa de seleção marcada
                rect(0.14, 0.14, 0.86, 0.86);
                line(&[(0.3, 0.52), (0.44, 0.68), (0.72, 0.32)]);
            }
            Icon::Assembly => {
                closed(&[(0.14, 0.52), (0.5, 0.36), (0.86, 0.52), (0.5, 0.68)]);
                line(&[
                    (0.14, 0.52),
                    (0.14, 0.78),
                    (0.5, 0.94),
                    (0.86, 0.78),
                    (0.86, 0.52),
                ]);
                closed(&[(0.14, 0.22), (0.5, 0.06), (0.86, 0.22), (0.5, 0.38)]);
            }
            Icon::Chip => {
                rect(0.26, 0.26, 0.74, 0.74);
                for t in [0.38, 0.5, 0.62] {
                    line(&[(0.1, t), (0.26, t)]);
                    line(&[(0.74, t), (0.9, t)]);
                    line(&[(t, 0.1), (t, 0.26)]);
                    line(&[(t, 0.74), (t, 0.9)]);
                }
            }
            Icon::Library => {
                rect(0.14, 0.14, 0.44, 0.44);
                circle(0.7, 0.3, 0.15);
                closed(&[(0.14, 0.86), (0.3, 0.58), (0.46, 0.86)]);
                rect(0.58, 0.58, 0.86, 0.86);
            }
            Icon::Thickness => {
                line(&[(0.14, 0.2), (0.14, 0.8)]);
                line(&[(0.86, 0.2), (0.86, 0.8)]);
                line(&[(0.14, 0.5), (0.86, 0.5)]);
                fill(&[(0.14, 0.5), (0.3, 0.4), (0.3, 0.6)]);
                fill(&[(0.86, 0.5), (0.7, 0.4), (0.7, 0.6)]);
            }
            Icon::Wireframe => {
                rect(0.12, 0.3, 0.7, 0.88);
                rect(0.3, 0.12, 0.88, 0.7);
                line(&[(0.12, 0.3), (0.3, 0.12)]);
                line(&[(0.7, 0.3), (0.88, 0.12)]);
                line(&[(0.12, 0.88), (0.3, 0.7)]);
                line(&[(0.7, 0.88), (0.88, 0.7)]);
            }
            Icon::Projection => {
                rect(0.12, 0.12, 0.5, 0.5);
                rect(0.5, 0.5, 0.88, 0.88);
                dashed((0.31, 0.5), (0.31, 0.88));
                dashed((0.5, 0.31), (0.88, 0.31));
            }
            Icon::Fit => {
                for (cx, cy, dx, dy) in [
                    (0.14, 0.14, 1.0, 1.0),
                    (0.86, 0.14, -1.0, 1.0),
                    (0.14, 0.86, 1.0, -1.0),
                    (0.86, 0.86, -1.0, -1.0),
                ] {
                    line(&[(cx + dx * 0.24, cy), (cx, cy), (cx, cy + dy * 0.24)]);
                }
                rect(0.34, 0.34, 0.66, 0.66);
            }
            Icon::ExportStl => {
                line(&[(0.5, 0.12), (0.5, 0.62)]);
                fill(&[(0.5, 0.76), (0.28, 0.52), (0.72, 0.52)]);
                line(&[(0.14, 0.72), (0.14, 0.9), (0.86, 0.9), (0.86, 0.72)]);
            }
            Icon::Duplicate => {
                rect(0.12, 0.12, 0.58, 0.58);
                rect(0.42, 0.42, 0.88, 0.88);
            }
            Icon::Floor => {
                // caixa pousando sobre o plano, com seta para baixo
                rect(0.3, 0.1, 0.7, 0.42);
                line(&[(0.5, 0.46), (0.5, 0.64)]);
                fill(&[(0.5, 0.76), (0.4, 0.62), (0.6, 0.62)]);
                line(&[(0.1, 0.9), (0.9, 0.9)]);
            }
            Icon::Object => {
                // malha facetada: hexágono triangulado
                let v = [
                    (0.5, 0.1),
                    (0.86, 0.3),
                    (0.86, 0.7),
                    (0.5, 0.9),
                    (0.14, 0.7),
                    (0.14, 0.3),
                ];
                closed(&v);
                for (u, w) in v {
                    line(&[(0.5, 0.5), (u, w)]);
                }
                line(&[(0.5, 0.1), (0.86, 0.7)]);
                line(&[(0.14, 0.3), (0.5, 0.9)]);
            }
            Icon::Hinge => {
                // duas abas com furos e o pino no meio
                rect(0.08, 0.22, 0.42, 0.78);
                rect(0.58, 0.22, 0.92, 0.78);
                rect(0.42, 0.16, 0.58, 0.84);
                for (u, w) in [(0.25, 0.4), (0.25, 0.6), (0.75, 0.4), (0.75, 0.6)] {
                    p.circle_filled(at(u, w), r.width() * 0.04, color);
                }
            }
            Icon::Ear => {
                // corpo da caixa com uma orelha furada
                rect(0.08, 0.2, 0.5, 0.8);
                line(&[(0.5, 0.34), (0.74, 0.34)]);
                line(&[(0.5, 0.66), (0.74, 0.66)]);
                p.add(egui::Shape::line(
                    arc(at(0.74, 0.5), r.width() * 0.16, -90.0, 90.0),
                    st,
                ));
                circle(0.74, 0.5, 0.06);
            }
            Icon::Corner => {
                // quadro com um reforço em diagonal em cada canto
                rect(0.12, 0.12, 0.88, 0.88);
                line(&[(0.12, 0.36), (0.36, 0.12)]);
                line(&[(0.64, 0.12), (0.88, 0.36)]);
                line(&[(0.12, 0.64), (0.36, 0.88)]);
                line(&[(0.64, 0.88), (0.88, 0.64)]);
            }
            Icon::Checklist => {
                // lista com vistos
                for w in [0.24, 0.5, 0.76] {
                    line(&[(0.1, w), (0.17, w + 0.07), (0.28, w - 0.08)]);
                    line(&[(0.42, w), (0.9, w)]);
                }
            }
            Icon::AllChips => {
                // grupo de componentes
                for (u, w) in [(0.08, 0.08), (0.56, 0.08), (0.32, 0.54)] {
                    rect(u, w, u + 0.36, w + 0.36);
                    p.circle_filled(at(u + 0.18, w + 0.18), r.width() * 0.05, color);
                }
            }
            Icon::FocusChip => {
                // um componente com a moldura de foco
                for (cx, cy, dx, dy) in [
                    (0.08, 0.08, 1.0, 1.0),
                    (0.92, 0.08, -1.0, 1.0),
                    (0.08, 0.92, 1.0, -1.0),
                    (0.92, 0.92, -1.0, -1.0),
                ] {
                    line(&[(cx + dx * 0.18, cy), (cx, cy), (cx, cy + dy * 0.18)]);
                }
                rect(0.32, 0.32, 0.68, 0.68);
                for t in [0.42, 0.58] {
                    line(&[(0.22, t), (0.32, t)]);
                    line(&[(0.68, t), (0.78, t)]);
                    line(&[(t, 0.22), (t, 0.32)]);
                    line(&[(t, 0.68), (t, 0.78)]);
                }
            }
            Icon::NewBox => {
                Icon::Box.paint(p, Rect::from_min_max(at(0.0, 0.0), at(0.8, 0.8)), color);
                line(&[(0.8, 0.62), (0.8, 0.96)]);
                line(&[(0.63, 0.79), (0.97, 0.79)]);
            }
            Icon::NewLid => {
                Icon::Lid.paint(p, Rect::from_min_max(at(0.0, 0.0), at(0.8, 0.8)), color);
                line(&[(0.8, 0.62), (0.8, 0.96)]);
                line(&[(0.63, 0.79), (0.97, 0.79)]);
            }
            Icon::RemoveBox => {
                Icon::Box.paint(p, Rect::from_min_max(at(0.0, 0.0), at(0.8, 0.8)), color);
                line(&[(0.64, 0.64), (0.96, 0.96)]);
                line(&[(0.96, 0.64), (0.64, 0.96)]);
            }
            Icon::RemoveScrews => {
                Icon::Screw.paint(p, Rect::from_min_max(at(0.0, 0.0), at(0.8, 0.8)), color);
                line(&[(0.64, 0.64), (0.96, 0.96)]);
                line(&[(0.96, 0.64), (0.64, 0.96)]);
            }
            Icon::FreeScrew => {
                // ponto de posição do parafuso solto: alvo com marcas nos quatro lados
                circle(0.5, 0.5, 0.2);
                p.circle_filled(at(0.5, 0.5), r.width() * 0.06, color);
                for (a, b, c, d) in [
                    (0.5, 0.08, 0.5, 0.2),
                    (0.5, 0.8, 0.5, 0.92),
                    (0.08, 0.5, 0.2, 0.5),
                    (0.8, 0.5, 0.92, 0.5),
                ] {
                    line(&[(a, b), (c, d)]);
                }
            }
            Icon::Export3mf => {
                // seta sobre camadas empilhadas
                line(&[(0.5, 0.08), (0.5, 0.46)]);
                fill(&[(0.5, 0.58), (0.3, 0.38), (0.7, 0.38)]);
                closed(&[(0.12, 0.7), (0.5, 0.62), (0.88, 0.7), (0.5, 0.78)]);
                line(&[(0.12, 0.84), (0.5, 0.92), (0.88, 0.84)]);
            }
            Icon::FitSel => {
                // enquadrar só o que está selecionado: miolo cheio
                for (cx, cy, dx, dy) in [
                    (0.14, 0.14, 1.0, 1.0),
                    (0.86, 0.14, -1.0, 1.0),
                    (0.14, 0.86, 1.0, -1.0),
                    (0.86, 0.86, -1.0, -1.0),
                ] {
                    line(&[(cx + dx * 0.24, cy), (cx, cy), (cx, cy + dy * 0.24)]);
                }
                fill(&[(0.34, 0.34), (0.66, 0.34), (0.66, 0.66), (0.34, 0.66)]);
            }
        }
    }
}

/// Pontos de um arco (graus, anti-horário em coordenadas de tela com y para baixo).
fn arc(center: Pos2, radius: f32, from_deg: f32, to_deg: f32) -> Vec<Pos2> {
    let n = 18;
    (0..=n)
        .map(|i| {
            let a = (from_deg + (to_deg - from_deg) * i as f32 / n as f32).to_radians();
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// Botão grande de comando: ícone sobre rótulo curto, como numa barra de
/// ferramentas de CAD.
pub(crate) fn command_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    // largura mínima de 66 px; cresce se o rótulo (12 px) não couber
    let fonte = egui::FontId::proportional(super::tema::TEXTO_MIN_PX);
    let largura_rotulo = label
        .split('\n')
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.to_string(), fonte.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0f32, f32::max);
    let size = vec2((largura_rotulo + 10.0).max(66.0), 62.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let vis = ui.visuals();
        let bg = if selected {
            Color32::from_rgba_unmultiplied(86, 156, 235, 60)
        } else if resp.hovered() && enabled {
            vis.widgets.hovered.weak_bg_fill
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect(
            rect.shrink(1.0),
            4.0,
            bg,
            if selected {
                Stroke::new(1.0, ACCENT)
            } else {
                Stroke::NONE
            },
            egui::StrokeKind::Inside,
        );
        let color = if !enabled {
            super::tema::TEXTO_DESABILITADO
        } else if selected {
            ACCENT
        } else {
            vis.text_color()
        };
        // rótulo de uma ou duas linhas (`\n`); com duas, o ícone sobe um pouco
        let linhas: Vec<&str> = label.split('\n').take(2).collect();
        let icone_y = if linhas.len() > 1 { 17.0 } else { 21.0 };
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.min.y + icone_y),
            Vec2::splat(26.0),
        );
        icon.paint(painter, icon_rect, color);
        let primeira_y = if linhas.len() > 1 { 41.0 } else { 52.0 };
        for (i, linha) in linhas.iter().enumerate() {
            painter.text(
                Pos2::new(rect.center().x, rect.min.y + primeira_y + 12.0 * i as f32),
                egui::Align2::CENTER_CENTER,
                *linha,
                fonte.clone(),
                color,
            );
        }
    }
    resp
}

/// Ladrilho da biblioteca de formas: ícone e nome, clicável e arrastável.
pub(crate) fn shape_tile(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 66.0), Sense::click_and_drag());
    if ui.is_rect_visible(rect) {
        let vis = ui.visuals();
        let bg = if selected {
            Color32::from_rgba_unmultiplied(86, 156, 235, 60)
        } else if resp.hovered() {
            vis.widgets.hovered.weak_bg_fill
        } else {
            vis.widgets.inactive.weak_bg_fill
        };
        let painter = ui.painter();
        painter.rect(
            rect.shrink(1.0),
            5.0,
            bg,
            if selected {
                Stroke::new(1.0, ACCENT)
            } else {
                Stroke::new(1.0, vis.widgets.noninteractive.bg_stroke.color)
            },
            egui::StrokeKind::Inside,
        );
        let color = if selected { ACCENT } else { vis.text_color() };
        icon.paint(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.center().x, rect.min.y + 24.0),
                Vec2::splat(30.0),
            ),
            color,
        );
        painter.text(
            Pos2::new(rect.center().x, rect.max.y - 11.0),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(12.0),
            color,
        );
    }
    resp
}

/// Botão pequeno só com ícone (acesso rápido).
pub(crate) fn icon_button(ui: &mut Ui, icon: Icon, hint: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::splat(26.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let vis = ui.visuals();
        if resp.hovered() && enabled {
            ui.painter()
                .rect_filled(rect, 3.0, vis.widgets.hovered.weak_bg_fill);
        }
        let color = if enabled {
            vis.text_color()
        } else {
            super::tema::TEXTO_DESABILITADO
        };
        icon.paint(ui.painter(), rect.shrink(5.0), color);
    }
    resp.on_hover_text(hint)
}

/// Botão pequeno com ícone e rótulo curto lado a lado (ações em painéis).
pub(crate) fn icon_label_button(ui: &mut Ui, icon: Icon, label: &str, hint: &str) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, ui.visuals().text_color());
    let pad = vec2(7.0, 4.0);
    let icon_w = 16.0;
    let size = vec2(
        pad.x * 2.0 + icon_w + 5.0 + galley.size().x,
        galley.size().y.max(icon_w) + pad.y * 2.0,
    );
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let vis = ui.visuals();
        let w = if resp.is_pointer_button_down_on() {
            &vis.widgets.active
        } else if resp.hovered() {
            &vis.widgets.hovered
        } else {
            &vis.widgets.inactive
        };
        ui.painter().rect_filled(rect, 4.0, w.weak_bg_fill);
        let ic = Rect::from_min_size(
            Pos2::new(rect.min.x + pad.x, rect.center().y - icon_w / 2.0),
            Vec2::splat(icon_w),
        );
        icon.paint(ui.painter(), ic, w.fg_stroke.color);
        ui.painter().galley(
            Pos2::new(ic.max.x + 5.0, rect.center().y - galley.size().y / 2.0),
            galley,
            w.fg_stroke.color,
        );
    }
    resp.on_hover_text(hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_icone_desenha_algo_dentro_da_sua_area() {
        let ctx = egui::Context::default();
        for icon in Icon::TODOS {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let r = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(40.0));
                icon.paint(ui.painter(), r, Color32::WHITE);
            });
            out.textures_delta.clear();
            assert!(!out.shapes.is_empty(), "{icon:?} não desenhou nada");
            for s in &out.shapes {
                let b = s.shape.visual_bounding_rect();
                assert!(
                    Rect::from_min_size(Pos2::new(4.0, 4.0), Vec2::splat(52.0)).contains_rect(b),
                    "{icon:?} desenhou fora da área: {b:?}"
                );
            }
        }
    }

    /// P7: duas ações diferentes nunca dividem o mesmo ícone.
    #[test]
    fn cada_acao_tem_um_icone_so_dela() {
        let mut vistos: Vec<(Icon, Acao)> = vec![];
        for &a in Acao::TODAS {
            if let Some((_, outra)) = vistos.iter().find(|(i, _)| *i == a.icone()) {
                panic!(
                    "{a:?} e {outra:?} usam o mesmo ícone ({:?}); dê um desenho próprio a uma delas",
                    a.icone()
                );
            }
            vistos.push((a.icone(), a));
        }
    }

    /// Todo ícone do catálogo pertence a uma ação, salvo o triângulo, que só
    /// aparece como ladrilho do painel Formas (e não é botão de comando).
    #[test]
    fn nenhum_icone_fica_sem_dono() {
        for i in Icon::TODOS {
            let usado = Acao::TODAS.iter().any(|a| a.icone() == i);
            assert!(
                usado || i == Icon::Triangle,
                "{i:?} não pertence a nenhuma ação"
            );
        }
    }

    /// Os botões da barra, do acesso rápido e do painel de objetos pegam o
    /// ícone da tabela de ações; escrever `Icon::X` direto burlaria o teste.
    #[test]
    fn botoes_pegam_o_icone_da_tabela_de_acoes() {
        for (arquivo, texto) in [
            ("ribbon.rs", include_str!("ribbon.rs")),
            ("object_ui/panel.rs", include_str!("object_ui/panel.rs")),
        ] {
            let producao = texto.split("#[cfg(test)]").next().unwrap();
            assert!(
                !producao.contains("Icon::"),
                "{arquivo} usa Icon:: direto; use Acao::...icone()"
            );
        }
    }
}
