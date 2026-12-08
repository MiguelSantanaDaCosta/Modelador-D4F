//! Linha de comando do programa: `--help`, `--version` e arquivos para abrir.

/// O que fazer com os argumentos.
#[derive(Debug, PartialEq)]
pub(crate) enum Cli {
    /// Abre a janela, importando estes arquivos.
    Abrir(Vec<std::ffi::OsString>),
    Ajuda,
    Versao,
    /// Lista os cenários de documentação em JSON (usado por `scripts/capturas.sh`).
    Cenarios,
    /// Opção desconhecida.
    Erro(String),
}

pub(crate) fn analisar<I: IntoIterator<Item = std::ffi::OsString>>(args: I) -> Cli {
    let mut arquivos = vec![];
    let mut so_arquivos = false;
    for a in args {
        if so_arquivos {
            arquivos.push(a);
            continue;
        }
        match a.to_str() {
            Some("-h" | "--help" | "-?") => return Cli::Ajuda,
            Some("-V" | "--version") => return Cli::Versao,
            Some("--cenarios") => return Cli::Cenarios,
            Some("--") => so_arquivos = true,
            Some(s) if s.starts_with('-') && s.len() > 1 => {
                return Cli::Erro(format!("opção desconhecida: {s}"));
            }
            _ => arquivos.push(a),
        }
    }
    Cli::Abrir(arquivos)
}

pub(crate) fn cenarios_json() -> String {
    let v: Vec<_> = crate::app::CENARIOS
        .iter()
        .map(|(n, t, d)| serde_json::json!({"nome": n, "titulo": t, "texto": d}))
        .collect();
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

pub(crate) fn versao() -> String {
    format!("modelador3d {}", env!("CARGO_PKG_VERSION"))
}

pub(crate) fn ajuda() -> String {
    let comandos: String = crate::app::COMANDOS
        .iter()
        .map(|(k, d)| format!("  {k:<14} {d}\n"))
        .collect();
    format!(
        "{versao}
{descricao}

USO
  modelador3d [ARQUIVO...]
  modelador3d --help | --version

ARQUIVOS
  Cada ARQUIVO é importado como objeto 3D ao abrir. Formatos: .FCStd
  (FreeCAD, sem precisar do FreeCAD), .stl e .obj. Também dá para arrastar
  arquivos para a janela, inclusive .fzz (projeto Fritzing) e .fzpz (peça).

OPÇÕES
  -h, --help       mostra esta ajuda e sai
  -V, --version    mostra a versão e sai

  --cenarios       lista em JSON os cenários de documentação (desenvolvimento)

VARIÁVEIS DE AMBIENTE
  MODELADOR_CAPTURA=arquivo.png
                   salva uma captura da janela nesse PNG e fecha (diagnóstico;
                   desliga o autosave)
  MODELADOR_CENARIO=nome
                   monta um cenário de documentação antes de abrir (ver
                   scripts/capturas.sh)
  MODELADOR_CAPTURA_QUADROS=N
                   quadros até a captura (padrão 10)

NA JANELA
  F1 ou o botão Ajuda abre a ajuda rápida com atalhos e roteiro de uso.
  Digite comandos no teclado (Enter executa), como no AutoCAD:
{comandos}  Com um desenho em andamento, digite medidas: 40,20 · 15 · 10<45 · D 12.
  Esc cancela. Enter sozinho repete o último comando.

DADOS
  Autosave e preferências em ~/.local/share/modelador3d/ (ou $XDG_DATA_HOME).
  Mais documentação na pasta docs/ do projeto.
",
        versao = versao(),
        descricao = env!("CARGO_PKG_DESCRIPTION"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Cli {
        analisar(v.iter().map(std::ffi::OsString::from))
    }

    #[test]
    fn opcoes_arquivos_e_erros() {
        assert_eq!(a(&["--help"]), Cli::Ajuda);
        assert_eq!(a(&["x.stl", "-h"]), Cli::Ajuda);
        assert_eq!(a(&["-V"]), Cli::Versao);
        assert!(matches!(a(&["--nada"]), Cli::Erro(m) if m.contains("--nada")));
        assert_eq!(
            a(&["a.stl", "b.FCStd"]),
            Cli::Abrir(vec!["a.stl".into(), "b.FCStd".into()])
        );
        // depois de `--`, nome que começa com hífen é arquivo
        assert_eq!(a(&["--", "-x.stl"]), Cli::Abrir(vec!["-x.stl".into()]));
        assert_eq!(a(&[]), Cli::Abrir(vec![]));
    }

    #[test]
    fn ajuda_menciona_o_essencial() {
        let h = ajuda();
        for s in ["USO", "--help", "FCStd", "MODELADOR_CAPTURA", "REC", "ZE"] {
            assert!(h.contains(s), "faltou {s}");
        }
    }
}
