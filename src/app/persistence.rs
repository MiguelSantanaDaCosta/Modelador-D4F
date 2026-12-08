//! Persistência do projeto: formato versionado com migrações, gravação atômica
//! e autosave com recuperação depois de uma falha.
//!
//! O arquivo de projeto é JSON com `schema_version`. Para mudar o formato:
//! aumente `SCHEMA_ATUAL`, acrescente uma função ao fim de `MIGRACOES` que
//! transforme o JSON da versão anterior e adicione um teste com um arquivo da
//! versão antiga em `src/app/fixtures/`. Projetos criados por uma versão mais
//! nova do programa são recusados com uma mensagem clara, em vez de abertos
//! pela metade.

use super::*;
use serde_json::Value;
use std::path::PathBuf;

/// Versão atual do formato de projeto.
pub(crate) const SCHEMA_ATUAL: u32 = 1;

/// `MIGRACOES[i]` leva o JSON da versão `i` para a `i + 1`.
type Migracao = fn(&mut Value) -> Result<(), String>;
const MIGRACOES: &[Migracao] = &[v0_para_v1];

/// Projetos sem `schema_version` (anteriores ao versionamento) já têm a mesma
/// estrutura da versão 1: só falta o campo, que `migrar` acrescenta.
fn v0_para_v1(_: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Atualiza o JSON até a versão atual e devolve a versão em que ele estava.
pub(crate) fn migrar(v: &mut Value) -> Result<u32, String> {
    let obj = v.as_object_mut().ok_or("o projeto não é um objeto JSON")?;
    let original = match obj.get("schema_version") {
        None | Some(Value::Null) => 0,
        Some(n) => n
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("schema_version inválido")?,
    };
    if original > SCHEMA_ATUAL {
        return Err(format!(
            "projeto criado por uma versão mais nova do programa (formato {original}; \
             esta versão entende até o {SCHEMA_ATUAL}). Atualize o programa para abri-lo"
        ));
    }
    for versao in original..SCHEMA_ATUAL {
        MIGRACOES[versao as usize](v)?;
    }
    v["schema_version"] = Value::from(SCHEMA_ATUAL);
    Ok(original)
}

/// Lê um projeto de qualquer versão suportada.
pub(crate) fn ler_projeto(texto: &str) -> Result<(Project, u32), String> {
    let mut v: Value = serde_json::from_str(texto).map_err(|e| e.to_string())?;
    let original = migrar(&mut v)?;
    let p = serde_json::from_value::<Project>(v).map_err(|e| e.to_string())?;
    Ok((p, original))
}

pub(crate) fn serializar(p: &Project) -> Result<String, String> {
    serde_json::to_string_pretty(p).map_err(|e| e.to_string())
}

fn hash_de(texto: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    texto.hash(&mut h);
    h.finish()
}

/// Segundos entre autosaves (com o projeto alterado e o mouse parado).
pub(crate) const INTERVALO_AUTOSAVE: f64 = 30.0;

/// Pasta de dados do usuário (`XDG_DATA_HOME` ou `~/.local/share`).
pub(crate) fn pasta_de_dados() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("modelador3d")
}

#[derive(Default)]
pub(crate) struct Autosave {
    /// Arquivo do autosave; `None` desliga (testes).
    pub(crate) arquivo: Option<PathBuf>,
    /// Instante (tempo da interface) do último autosave ou verificação.
    pub(crate) ultimo: f64,
    /// Hash do projeto na última gravação (autosave ou salvar/abrir).
    pub(crate) hash_gravado: u64,
    /// Hash do projeto no último salvar/abrir explícito.
    pub(crate) hash_salvo: u64,
    /// Autosave de uma sessão anterior que o usuário ainda não decidiu recuperar.
    pub(crate) oferta: Option<PathBuf>,
}

impl Autosave {
    pub(crate) fn novo(arquivo: Option<PathBuf>) -> Self {
        let oferta = arquivo.clone().filter(|a| a.is_file());
        Autosave {
            arquivo,
            oferta,
            ..Default::default()
        }
    }
}

impl App {
    fn hash_do_projeto(&self) -> Option<u64> {
        serializar(&self.project()).ok().map(|s| hash_de(&s))
    }

    /// Define o estado inicial (projeto vazio) como linha de base, sem mexer na
    /// oferta de recuperação: só mudanças depois disso geram autosave.
    pub(crate) fn iniciar_autosave(&mut self) {
        if let Some(h) = self.hash_do_projeto() {
            self.auto.hash_salvo = h;
            self.auto.hash_gravado = h;
        }
    }

    /// Marca o estado atual como o salvo (depois de salvar, abrir ou novo).
    pub(crate) fn marcar_salvo(&mut self) {
        if let Some(h) = self.hash_do_projeto() {
            self.auto.hash_salvo = h;
            self.auto.hash_gravado = h;
        }
        self.apagar_autosave();
    }

    /// Grava o autosave se o projeto mudou e a interface está parada.
    pub(crate) fn tick_autosave(&mut self, agora: f64, mouse_ocupado: bool) {
        let Some(arquivo) = self.auto.arquivo.clone() else {
            return;
        };
        // não compete com a oferta de recuperação: sobrescrevê-la perderia o que ela guarda
        if self.auto.oferta.is_some() || mouse_ocupado {
            return;
        }
        if agora - self.auto.ultimo < INTERVALO_AUTOSAVE {
            return;
        }
        self.auto.ultimo = agora;
        let Ok(texto) = serializar(&self.project()) else {
            return;
        };
        let h = hash_de(&texto);
        if h == self.auto.hash_gravado {
            return;
        }
        if let Some(dir) = arquivo.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if crate::safeio::gravar_atomico(&arquivo, texto.as_bytes()).is_ok() {
            self.auto.hash_gravado = h;
        }
    }

    pub(crate) fn apagar_autosave(&mut self) {
        if let Some(a) = &self.auto.arquivo {
            let _ = std::fs::remove_file(a);
            let _ = std::fs::remove_file(a.with_extension("json.bak"));
        }
        self.auto.oferta = None;
    }

    /// Ao fechar normalmente: some com o autosave só se não há nada a perder.
    pub(crate) fn ao_fechar(&mut self) {
        let limpo = self.hash_do_projeto() == Some(self.auto.hash_salvo);
        if limpo {
            self.apagar_autosave();
        } else {
            // há trabalho não salvo: garante um autosave atual para a próxima sessão
            self.auto.ultimo = f64::NEG_INFINITY;
            self.auto.oferta = None;
            self.tick_autosave(0.0, false);
        }
    }

    pub(crate) fn recuperar_autosave(&mut self) {
        let Some(arquivo) = self.auto.oferta.take() else {
            return;
        };
        match crate::safeio::ler_texto(&arquivo, crate::safeio::MAX_PROJETO)
            .and_then(|t| ler_projeto(&t))
        {
            Ok((p, _)) => {
                self.aplicar_projeto(p, "Trabalho recuperado do autosave".into());
                // o que foi recuperado ainda não foi salvo pelo usuário
                self.auto.hash_salvo = 0;
                self.auto.hash_gravado = self.hash_do_projeto().unwrap_or(0);
            }
            Err(e) => self.status = format!("Não foi possível recuperar o autosave: {e}"),
        }
    }

    /// Janela que oferece recuperar o trabalho de uma sessão que terminou sem salvar.
    pub(crate) fn janela_de_recuperacao(&mut self, ctx: &egui::Context) {
        let Some(arquivo) = self.auto.oferta.clone() else {
            return;
        };
        let quando = std::fs::metadata(&arquivo)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|d| {
                let min = d.as_secs() / 60;
                if min < 60 {
                    format!("há {min} min")
                } else if min < 60 * 48 {
                    format!("há {} h", min / 60)
                } else {
                    format!("há {} dias", min / 1440)
                }
            })
            .unwrap_or_default();
        let (mut recuperar, mut descartar) = (false, false);
        egui::Window::new("Recuperar trabalho")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "A sessão anterior terminou sem salvar ({quando}). Deseja recuperar o trabalho?"
                ));
                ui.horizontal(|ui| {
                    recuperar = ui.button("Recuperar").clicked();
                    descartar = ui.button("Descartar").clicked();
                });
            });
        if recuperar {
            self.recuperar_autosave();
        } else if descartar {
            self.apagar_autosave();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V0: &str = include_str!("fixtures/projeto_v0.json");

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("persist-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn projeto_antigo_sem_versao_abre_e_vira_a_versao_atual() {
        let (p, original) = ler_projeto(V0).expect("projeto v0 deve abrir");
        assert_eq!(original, 0);
        assert_eq!(p.schema_version, SCHEMA_ATUAL);
        assert!(
            p.sk.views.iter().any(|v| !v.is_empty()),
            "perdeu os esboços"
        );
    }

    #[test]
    fn projeto_novo_ida_e_volta_mantem_a_versao() {
        let a = App::new();
        let texto = serializar(&a.project()).unwrap();
        let (p, original) = ler_projeto(&texto).unwrap();
        assert_eq!(original, SCHEMA_ATUAL);
        assert_eq!(p.schema_version, SCHEMA_ATUAL);
    }

    #[test]
    fn projeto_de_versao_futura_e_recusado_com_mensagem_clara() {
        let futuro = format!(r#"{{"schema_version": {}}}"#, SCHEMA_ATUAL + 1);
        let e = ler_projeto(&futuro).err().expect("deveria recusar");
        assert!(e.contains("mais nova"), "{e}");
        assert!(ler_projeto("[1,2]").is_err());
        assert!(ler_projeto(r#"{"schema_version": "x"}"#).is_err());
    }

    #[test]
    fn migracoes_cobrem_todas_as_versoes() {
        assert_eq!(MIGRACOES.len() as u32, SCHEMA_ATUAL);
    }

    #[test]
    fn salvar_e_abrir_usa_gravacao_atomica_e_versao() {
        let d = pasta("salvar");
        let mut a = App::new();
        a.fz_rx = None;
        a.project_path = d.join("p.json").to_string_lossy().into();
        a.save_project();
        a.save_project();
        assert!(
            d.join("p.json.bak").exists(),
            "falta a cópia da versão anterior"
        );
        let t = std::fs::read_to_string(d.join("p.json")).unwrap();
        assert!(t.contains("\"schema_version\": 1"));
        let mut b = App::new();
        b.fz_rx = None;
        b.project_path = a.project_path.clone();
        b.load_project();
        assert!(b.status.starts_with("Projeto aberto"), "{}", b.status);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn autosave_grava_so_com_mudanca_e_recupera_depois_de_uma_falha() {
        let d = pasta("auto");
        let arq = d.join("autosave.json");
        let mut a = App::new();
        a.fz_rx = None;
        a.auto = Autosave::novo(Some(arq.clone()));
        a.marcar_salvo();
        // sem mudança: nada é gravado
        a.tick_autosave(100.0, false);
        assert!(!arq.exists());
        // com mudança, mas dentro do intervalo ou com o mouse ocupado: espera
        a.molds.push(PlacedMold::new(a.library[0].clone()));
        a.auto.ultimo = 100.0;
        a.tick_autosave(110.0, false);
        assert!(!arq.exists(), "gravou antes do intervalo");
        a.tick_autosave(100.0 + INTERVALO_AUTOSAVE + 1.0, true);
        assert!(!arq.exists(), "gravou com o mouse arrastando");
        a.tick_autosave(100.0 + INTERVALO_AUTOSAVE + 1.0, false);
        assert!(arq.exists(), "não gravou o autosave");

        // "falha": nova sessão encontra o autosave e oferece recuperar
        let mut b = App::new();
        b.fz_rx = None;
        b.auto = Autosave::novo(Some(arq.clone()));
        assert!(b.auto.oferta.is_some());
        assert!(b.molds.is_empty());
        b.recuperar_autosave();
        assert_eq!(b.molds.len(), 1, "{}", b.status);
        assert!(b.auto.oferta.is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn fechar_limpo_apaga_e_fechar_com_trabalho_nao_salvo_preserva() {
        let d = pasta("fechar");
        let arq = d.join("autosave.json");
        let mut a = App::new();
        a.fz_rx = None;
        a.auto = Autosave::novo(Some(arq.clone()));
        a.marcar_salvo();
        a.ao_fechar();
        assert!(!arq.exists(), "nada a perder: não deveria sobrar autosave");
        a.molds.push(PlacedMold::new(a.library[0].clone()));
        a.ao_fechar();
        assert!(
            arq.exists(),
            "trabalho não salvo precisa sobreviver ao fechar"
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn descartar_a_oferta_apaga_o_autosave() {
        let d = pasta("descarta");
        let arq = d.join("autosave.json");
        std::fs::write(&arq, "{}").unwrap();
        let mut a = App::new();
        a.fz_rx = None;
        a.auto = Autosave::novo(Some(arq.clone()));
        assert!(a.auto.oferta.is_some());
        a.apagar_autosave();
        assert!(!arq.exists() && a.auto.oferta.is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
