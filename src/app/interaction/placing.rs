//! Colocar peças, formas, acabamentos e cortes pela vista ou pela face do 3D.

use super::*;

impl App {
    /// Recorte de uma saída da paleta, com as medidas nominais do perfil.
    pub(crate) fn place_port_cut(
        &mut self,
        kind: PortKind,
        view: ViewKind,
        at: Vec2,
        depth: Option<f32>,
        sign: f32,
    ) {
        let (w, h) = kind.nominal_size();
        let mut s = Shape::new(ports::profile(kind, self.snap_pt(at), w, h), Op::Cut);
        s.span = Some(self.blind_span(view, depth, sign));
        s.name = format!("Saída {}", kind.label());
        let span = s.span.unwrap();
        self.add_shape(view, s);
        self.status = format!(
            "Recorte de {} na peça ativa: {:.1} × {:.1} mm, cego de {:.0} a {:.0} mm",
            kind.label(),
            w,
            h,
            span.0,
            span.1
        );
    }

    pub(crate) fn drop_payload(
        &mut self,
        payload: DragPayload,
        view: ViewKind,
        at: Vec2,
        depth: f32,
    ) {
        // Peças do Fritzing entram pelo mesmo caminho do botão "Adicionar ao
        // projeto", mas com a posição do cursor em vez de "ao lado do conteúdo".
        if let DragPayload::Fritzing(i) = payload {
            let Some(c) = self.fz.index.parts.get(i).and_then(fritzing::to_component) else {
                return;
            };
            let mut pos = world_point(view, at, depth);
            match view {
                ViewKind::Top => {
                    pos.x -= c.size.x / 2.0;
                    pos.z -= c.size.z / 2.0;
                }
                ViewKind::Front => {
                    pos.x -= c.size.x / 2.0;
                    pos.y -= c.size.y / 2.0;
                }
                ViewKind::Right => {
                    pos.z -= c.size.z / 2.0;
                    pos.y -= c.size.y / 2.0;
                }
            }
            // Se a peça arrastada é a que está selecionada no painel, respeita
            // a altura editada ali; senão usa a estimativa da própria peça.
            let height = (self.fz.sel == Some(i)).then_some(self.fz.height);
            self.add_fz_part(i, height, Some(pos));
            self.selected = None;
            self.sel_guide = None;
            return;
        }

        if let DragPayload::Shape(k) = payload {
            self.prim.kind = k;
            self.place_primitive(view, at, None);
            return;
        }

        let comp = match payload {
            DragPayload::Library(i) => self.library.get(i).cloned(),
            DragPayload::Feature(f) => {
                self.feature = f;
                self.place_surface_feature(view, at, depth, 1.0);
                return;
            }
            DragPayload::Port(kind) => {
                self.place_port_cut(kind, view, at, None, 1.0);
                return;
            }
            DragPayload::Fritzing(_) | DragPayload::Shape(_) => unreachable!(),
        };
        if let Some(c) = comp {
            self.push_undo_named("Soltar item");
            let mut m = PlacedMold::new(c);
            m.pos = world_point(view, at, depth);
            match view {
                ViewKind::Top => {
                    m.pos.x -= m.comp.size.x / 2.0;
                    m.pos.z -= m.comp.size.z / 2.0;
                }
                ViewKind::Front => {
                    m.pos.x -= m.comp.size.x / 2.0;
                    m.pos.y -= m.comp.size.y / 2.0;
                }
                ViewKind::Right => {
                    m.pos.z -= m.comp.size.z / 2.0;
                    m.pos.y -= m.comp.size.y / 2.0;
                }
            }
            self.molds.push(m);
            self.sel_mold = Some(self.molds.len() - 1);
            self.selected = None;
            self.sel_guide = None;
            self.tool = Tool::Select;
        }
    }

    /// Coloca a forma pronta escolhida. Numa vista 2D (`face` = None) usa a
    /// operação atual; numa face do 3D, corta (furo) ou une (relevo) a partir
    /// da face, com a profundidade do painel de formas.
    pub(crate) fn place_primitive(&mut self, view: ViewKind, at: Vec2, face: Option<(f32, f32)>) {
        let at = self.snap_pt(at);
        let mut op = self.new_op;
        let mut shape = Shape::new(self.prim.geometry(at), op);
        match face {
            None => match op {
                Op::Cut => shape.span = Some(self.blind_span(view, None, 1.0)),
                Op::Join => {
                    let (_, m) = self.near_face_span(view);
                    shape.span = Some((m - self.prim.depth.abs().max(0.1), m));
                }
                Op::Add => {}
            },
            Some((depth, sign)) => {
                if op == Op::Add {
                    // Base extrudada só existe nas vistas 2D; na face vira saliência.
                    op = Op::Join;
                    shape.op = op;
                }
                shape.span = Some(self.prim.span(op == Op::Cut, depth, sign));
            }
        }
        if !shape.is_valid() {
            return;
        }
        shape.name = self.prim.kind.label().to_string();
        self.add_shape(view, shape);
        self.status = format!(
            "{} ({}) colocado na vista {}. Ctrl+Z desfaz.",
            self.prim.kind.label(),
            op.short(),
            view.name()
        );
    }

    /// Aplica o acabamento (texto, ventilação, textura) na face clicada.
    pub(crate) fn place_finish_3d(&mut self, view: ViewKind, at: Vec2, depth: f32, sign: f32) {
        let at = self.snap_pt(at);
        // Faces voltadas para trás/baixo/esquerda são vistas de dentro da
        // projeção; espelha o texto para ler certo de fora.
        let geoms = self.finish.shapes(at, sign < 0.0);
        let span = self.finish.span(depth, sign);
        let op = self.finish.op();
        let shapes: Vec<Shape> = geoms
            .into_iter()
            .map(|g| {
                let mut s = Shape::new(g, op);
                s.span = Some(span);
                s
            })
            .filter(Shape::is_valid)
            .collect();
        if shapes.is_empty() {
            self.status = "Nada para aplicar: confira o texto e as medidas.".into();
            return;
        }
        self.push_undo_named("Acabamento na face");
        self.next_group += 1;
        let n = shapes.len();
        let name = match self.finish.kind {
            finish::FinishKind::Text => {
                let t: String = self.finish.text.chars().take(18).collect();
                format!("Texto \"{t}\"")
            }
            other => other.label().to_string(),
        };
        for mut s in shapes {
            s.group = self.next_group;
            s.name = name.clone();
            self.sk.view_mut(view).push(s);
        }
        self.selected = Some((view, self.sk.view(view).len() - 1));
        self.sel_guide = None;
        self.dirty = true;
        self.status = format!(
            "{} aplicado na face {} ({n} formas, {}). Ctrl+Z desfaz.",
            self.finish.kind.label(),
            view.name(),
            if self.finish.emboss {
                "relevo"
            } else {
                "gravado"
            }
        );
    }

    /// Recorte cego na peça ativa, na face clicada do sólido no 3D.
    pub(crate) fn place_cut_3d(&mut self, view: ViewKind, at: Vec2, depth: f32, sign: f32) {
        let at = self.snap_pt(at);
        let mut s = Shape::new(self.cut_spec.geometry(at), Op::Cut);
        let span = self.blind_span(view, Some(depth), sign);
        s.span = Some(span);
        s.name = self.cut_spec.kind.label().to_string();
        if !s.is_valid() {
            return;
        }
        self.add_shape(view, s);
        self.status = format!(
            "{} na face {}: cego de {:.0} a {:.0} mm. Ctrl+Z desfaz.",
            self.cut_spec.kind.label(),
            view.name(),
            span.0,
            span.1
        );
    }

    pub(super) fn place_surface_feature(
        &mut self,
        view: ViewKind,
        at: Vec2,
        depth: f32,
        sign: f32,
    ) {
        let fp = enclosure::FeatureParams {
            screw_d: self.enc.screw_d,
            mode: self.enc.screw_mode,
            post_wall: self.enc.post_wall,
            post_h: self.feat_post_h,
            pilot_depth: self.enc.pilot_depth,
            base_y: depth,
            near: depth,
        };
        self.next_group += 1;
        match enclosure::place_feature(view, self.snap_pt(at), self.feature, &fp, self.next_group) {
            Ok(mut shapes) => {
                self.push_undo_named("Colocar recurso");
                if sign < 0.0 {
                    for s in &mut shapes {
                        s.span = s.span.map(|(a, b)| (2.0 * depth - b, 2.0 * depth - a));
                    }
                }
                for s in &mut shapes {
                    s.name = self.feature.label().to_string();
                }
                self.sk.view_mut(view).extend(shapes);
                self.selected = Some((view, self.sk.view(view).len() - 1));
                self.sel_guide = None;
                self.dirty = true;
                self.status = format!("{} ligado à face {}", self.feature.label(), view.name());
            }
            Err(e) => self.status = e,
        }
    }
}
