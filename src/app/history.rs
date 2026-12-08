//! Histórico de desfazer/refazer por instantâneos nomeados.
//!
//! Instantâneo (padrão Memento) é a escolha certa aqui: as malhas são `Arc`
//! compartilhados, então guardar o projeto custa ~0,04 ms (medido com uma
//! montagem de 37 objetos) e desfazer qualquer operação, inclusive geração da
//! caixa e importações, fica trivial e à prova de erro. O que o histórico
//! acrescenta é o **nome** de cada ação (dica "Desfazer: Mover forma"), a
//! **fusão** de micro-edições repetidas (setas, teclas de uma mesma digitação) e
//! o limite de profundidade.

use super::Project;

/// Quantas ações ficam guardadas.
pub(crate) const LIMITE: usize = 200;
/// Edições da mesma chave dentro desta janela (s) viram uma só ação.
pub(crate) const JANELA_FUSAO: f64 = 0.8;

pub(crate) struct Entrada {
    pub(crate) rotulo: String,
    pub(crate) projeto: Project,
}

pub(crate) struct History {
    pub(crate) undo: Vec<Entrada>,
    pub(crate) redo: Vec<Entrada>,
    /// Aumenta a cada ação nova; quem precisa saber "algo foi gravado" compara.
    pub(crate) epoch: u64,
    ultima_fusao: Option<(&'static str, f64)>,
}

impl History {
    pub(crate) fn new() -> Self {
        History {
            undo: vec![],
            redo: vec![],
            epoch: 0,
            ultima_fusao: None,
        }
    }

    /// Guarda `projeto` (o estado ANTES da ação) com o nome da ação.
    pub(crate) fn empilhar(&mut self, rotulo: &str, projeto: Project) {
        self.undo.push(Entrada {
            rotulo: rotulo.to_string(),
            projeto,
        });
        self.epoch += 1;
        if self.undo.len() > LIMITE {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.ultima_fusao = None;
    }

    /// Como [`History::empilhar`], mas ações seguidas com a mesma `chave`
    /// dentro de [`JANELA_FUSAO`] contam como uma só: só a primeira guarda o
    /// estado anterior. Devolve `true` se guardou.
    pub(crate) fn empilhar_fundindo(
        &mut self,
        chave: &'static str,
        agora: f64,
        rotulo: &str,
        projeto: impl FnOnce() -> Project,
    ) -> bool {
        if let Some((k, t)) = self.ultima_fusao
            && k == chave
            && agora - t < JANELA_FUSAO
            && !self.undo.is_empty()
        {
            self.ultima_fusao = Some((chave, agora));
            return false;
        }
        self.empilhar(rotulo, projeto());
        self.ultima_fusao = Some((chave, agora));
        true
    }

    pub(crate) fn rotulo_desfazer(&self) -> Option<&str> {
        self.undo.last().map(|e| e.rotulo.as_str())
    }

    pub(crate) fn rotulo_refazer(&self) -> Option<&str> {
        self.redo.last().map(|e| e.rotulo.as_str())
    }

    pub(crate) fn limpar(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.ultima_fusao = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Project {
        Project::default()
    }

    #[test]
    fn guarda_o_nome_e_limita_a_profundidade() {
        let mut h = History::new();
        h.empilhar("Mover forma", p());
        assert_eq!(h.rotulo_desfazer(), Some("Mover forma"));
        for i in 0..(LIMITE + 20) {
            h.empilhar(&format!("a{i}"), p());
        }
        assert_eq!(h.undo.len(), LIMITE);
        assert_eq!(
            h.rotulo_desfazer(),
            Some(format!("a{}", LIMITE + 19).as_str())
        );
    }

    #[test]
    fn acao_nova_limpa_o_refazer() {
        let mut h = History::new();
        h.redo.push(Entrada {
            rotulo: "x".into(),
            projeto: p(),
        });
        h.empilhar("nova", p());
        assert!(h.redo.is_empty());
    }

    #[test]
    fn edicoes_seguidas_da_mesma_chave_viram_uma_acao() {
        let mut h = History::new();
        assert!(h.empilhar_fundindo("seta", 0.0, "Mover (setas)", p));
        for t in [0.2, 0.5, 0.9, 1.5, 2.2] {
            assert!(!h.empilhar_fundindo("seta", t, "Mover (setas)", p), "t={t}");
        }
        assert_eq!(h.undo.len(), 1, "deveria ser uma única ação");
        // passou da janela desde a última edição: nova ação
        assert!(h.empilhar_fundindo("seta", 4.0, "Mover (setas)", p));
        assert_eq!(h.undo.len(), 2);
    }

    #[test]
    fn chave_diferente_ou_acao_intermediaria_quebra_a_fusao() {
        let mut h = History::new();
        h.empilhar_fundindo("seta", 0.0, "Mover", p);
        assert!(h.empilhar_fundindo("giro", 0.1, "Girar", p));
        h.empilhar("Outra", p());
        assert!(
            h.empilhar_fundindo("giro", 0.2, "Girar", p),
            "ação no meio quebra"
        );
        assert_eq!(h.undo.len(), 4);
    }
}
