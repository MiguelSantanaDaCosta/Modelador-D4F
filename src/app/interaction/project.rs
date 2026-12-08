//! Projeto: foto do estado para salvar e desfazer, e sua restauração.

use super::*;

impl App {
    pub(crate) fn project(&self) -> Project {
        Project {
            schema_version: crate::app::persistence::SCHEMA_ATUAL,
            sk: self.sk.clone(),
            molds: self.molds.clone(),
            objects: self.obj.list.clone(),
            box_offset: self.obj.box_offset,
            export_scope: self.print.scope,
            profile: self.profile.clone(),
            enc: self.enc.clone(),
            other_sk: self.other_sk.clone(),
            guides: self.guides.clone(),
            enc_part: self.enc_part,
            flip_print: self.print.flip,
            print_face: self.print.face,
            nets: self.nets.clone(),
            material: self.material,
        }
    }

    pub(crate) fn restore_project(&mut self, p: Project) {
        self.next_group =
            p.sk.views
                .iter()
                .chain(p.other_sk.views.iter())
                .flatten()
                .map(|s| s.group)
                .max()
                .unwrap_or(0);
        let (mut sk, mut other_sk) = (p.sk, p.other_sk);
        let mut descartadas = 0;
        for v in sk.views.iter_mut().chain(other_sk.views.iter_mut()) {
            let antes = v.len();
            v.retain(|s| s.is_sane());
            descartadas += antes - v.len();
        }
        if descartadas > 0 {
            self.status =
                format!("{descartadas} forma(s) com medidas absurdas foram descartadas ao abrir.");
        }
        self.sk = sk;
        self.other_sk = other_sk;
        self.guides = p.guides;
        self.molds = p.molds;
        self.obj.box_offset = p.box_offset;
        self.print.scope = p.export_scope;
        let old = std::mem::replace(&mut self.obj.list, p.objects);
        self.attach_meshes(&old);
        self.obj.drag = None;
        self.nets = p.nets;
        self.material = p.material;
        self.profile = p.profile;
        self.enc = p.enc;
        self.enc_part = p.enc_part;
        self.print.flip = p.flip_print;
        self.print.face = p.print_face;
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.drag = None;
        self.drag_mold = None;
        self.drag_guide = None;
        self.drag3d = None;
        self.poly = None;
        self.draft = None;
        self.enc_key = if self.sk.views.iter().flatten().any(|s| s.auto) {
            self.enc_state_key()
        } else {
            0
        };
        self.history.epoch += 1;
        self.chrome.panel_edit_active = false;
        self.chrome.sidebar_edit = false;
        self.dirty = true;
        self.view3d.assembly_key = 0;
    }
}
