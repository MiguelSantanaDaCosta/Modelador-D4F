//! Grupos de estado do `App` por assunto. Cada grupo tem os próprios campos e
//! valores iniciais, em vez de espalhar tudo no `App`.

use super::*;

/// Componentes Fritzing: biblioteca indexada, busca, prévias e importação.
pub(crate) struct FritzingUi {
    pub(crate) index: fritzing::Index,
    /// Resultado da varredura da biblioteca em segundo plano.
    pub(crate) rx: Option<mpsc::Receiver<fritzing::Index>>,
    pub(crate) dir: String,
    pub(crate) query: String,
    pub(crate) results: Vec<usize>,
    pub(crate) sel: Option<usize>,
    pub(crate) height: f32,
    pub(crate) path: String,
    pub(crate) proj: String,
    pub(crate) replace: bool,
    pub(crate) make_box: bool,
    pub(crate) preview_cache: HashMap<(String, fritzing::PreviewKind), egui::TextureHandle>,
    pub(crate) preview_large: Option<(usize, fritzing::PreviewKind)>,
    pub(crate) import_report: String,
}

impl FritzingUi {
    pub(crate) fn new(dir: String, rx: Option<mpsc::Receiver<fritzing::Index>>) -> Self {
        FritzingUi {
            index: fritzing::Index::default(),
            rx,
            dir,
            query: String::new(),
            results: vec![],
            sel: None,
            height: 10.0,
            path: String::new(),
            proj: String::new(),
            replace: true,
            make_box: true,
            preview_cache: HashMap::new(),
            preview_large: None,
            import_report: String::new(),
        }
    }
}

/// Parâmetros de copiar e espelhar formas.
pub(crate) struct CopyMirror {
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    pub(crate) n: u32,
    pub(crate) mirror_vertical: bool,
    pub(crate) mirror_at: f32,
}

impl Default for CopyMirror {
    fn default() -> Self {
        CopyMirror {
            dx: 10.0,
            dy: 0.0,
            n: 1,
            mirror_vertical: true,
            mirror_at: 0.0,
        }
    }
}

/// Seleção múltipla de formas: a forma principal fica em `App::selected` e as
/// demais aqui (podem ser de qualquer vista).
#[derive(Default)]
pub(crate) struct MultiSel {
    pub(crate) extras: Vec<(ViewKind, usize)>,
    /// Quantas formas cada vista tinha quando `extras` foi montado: se mudar,
    /// os índices envelheceram e a seleção extra é descartada (não dá para
    /// arriscar mexer na forma errada).
    pub(crate) tamanhos: [usize; 3],
    /// Início (vista, ponto do desenho) de uma seleção por janela em andamento.
    pub(crate) janela: Option<(ViewKind, Vec2)>,
}

/// Casca da interface: ajuda, avisos temporários, estilo e modos de edição lateral.
pub(crate) struct Chrome {
    pub(crate) show_shapes: bool,
    pub(crate) style_ready: bool,
    pub(crate) show_help: bool,
    pub(crate) status_seen: String,
    pub(crate) status_since: f64,
    pub(crate) toast_text: String,
    pub(crate) toast_since: f64,
    pub(crate) dim_edit: bool,
    pub(crate) sidebar_edit: bool,
    pub(crate) panel_edit_active: bool,
    pub(crate) cmd: super::command::CommandLine,
    /// Largura que o conteúdo do painel lateral pediu no último quadro.
    pub(crate) side_content_w: f32,
    /// Largura disponível para esse conteúdo (painel menos as margens).
    pub(crate) side_avail_w: f32,
    /// Barra de comandos aberta (o padrão é aberta; o usuário pode recolher).
    pub(crate) ribbon_open: bool,
    /// O objeto 3D sob o clique já estava selecionado quando o botão foi apertado?
    pub(crate) obj_was_selected: bool,
    /// Mouse de mentira (vista, ponto do desenho) usado só nas capturas de documentação.
    pub(crate) hover_sim: Option<(ViewKind, Vec2)>,
    /// Substituir um arquivo que já existe: pergunta pendente (texto, ação).
    pub(crate) confirmar: Option<(String, super::actions::AcaoConfirmada)>,
    /// Arquivos que esta sessão já gravou ou abriu (substituir de novo não pergunta).
    pub(crate) gravados: Vec<String>,
    pub(crate) multi: MultiSel,
    pub(crate) edit: super::edicao::Edicao,
}

impl Default for Chrome {
    fn default() -> Self {
        Chrome {
            show_shapes: true,
            style_ready: false,
            show_help: false,
            status_seen: String::new(),
            status_since: -1.0,
            toast_text: String::new(),
            toast_since: -100.0,
            dim_edit: false,
            sidebar_edit: false,
            panel_edit_active: false,
            cmd: Default::default(),
            side_content_w: 0.0,
            side_avail_w: 0.0,
            ribbon_open: true,
            obj_was_selected: false,
            hover_sim: None,
            confirmar: None,
            gravados: vec![],
            multi: MultiSel::default(),
            edit: Default::default(),
        }
    }
}
