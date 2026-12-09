//! Linha de comando do programa: `--help`, `--version` e arquivos para abrir.

/// Parte a gerar na linha de comando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parte {
    Caixa,
    Tampa,
    Ambas,
}

/// Subcomandos sem janela (automação).
#[derive(Debug, PartialEq)]
pub(crate) enum Comando {
    /// `gerar PROJETO.fzz --saida ARQ.(stl|3mf) [--parte caixa|tampa|ambas]`
    Gerar {
        entrada: String,
        saida: String,
        parte: Parte,
    },
    /// `verificar PROJETO.fzz`: relatório de imprimibilidade em texto.
    Verificar { entrada: String },
    /// `info PROJETO.fzz`: componentes e medidas da caixa.
    Info { entrada: String },
}

/// O que fazer com os argumentos.
#[derive(Debug, PartialEq)]
pub(crate) enum Cli {
    /// Executa um subcomando sem abrir a janela.
    Comando(Comando),
    /// Abre a janela, importando estes arquivos.
    Abrir(Vec<std::ffi::OsString>),
    Ajuda,
    Versao,
    /// Lista os cenários de documentação em JSON (usado por `scripts/capturas.sh`).
    Cenarios,
    /// Opção desconhecida.
    Erro(String),
}

fn analisar_comando(nome: &str, resto: &[String]) -> Cli {
    let mut entrada = None;
    let mut saida = None;
    let mut parte = Parte::Caixa;
    let mut i = 0;
    while i < resto.len() {
        let a = resto[i].as_str();
        let valor = |i: usize| resto.get(i + 1).cloned();
        match a {
            "-h" | "--help" => return Cli::Ajuda,
            "-o" | "--saida" => match valor(i) {
                Some(v) => {
                    saida = Some(v);
                    i += 1;
                }
                None => return Cli::Erro(format!("{a} precisa de um valor")),
            },
            "--parte" => match valor(i).as_deref() {
                Some("caixa") => {
                    parte = Parte::Caixa;
                    i += 1;
                }
                Some("tampa") => {
                    parte = Parte::Tampa;
                    i += 1;
                }
                Some("ambas") => {
                    parte = Parte::Ambas;
                    i += 1;
                }
                _ => return Cli::Erro("--parte aceita: caixa, tampa ou ambas".into()),
            },
            s if s.starts_with('-') => return Cli::Erro(format!("opção desconhecida: {s}")),
            s => {
                if entrada.replace(s.to_string()).is_some() {
                    return Cli::Erro("informe um único arquivo de projeto".into());
                }
            }
        }
        i += 1;
    }
    let Some(entrada) = entrada else {
        return Cli::Erro(format!("{nome}: falta o arquivo do projeto (.fzz)"));
    };
    Cli::Comando(match nome {
        "gerar" => match saida {
            Some(saida) => Comando::Gerar {
                entrada,
                saida,
                parte,
            },
            None => return Cli::Erro("gerar: falta --saida ARQUIVO.stl ou ARQUIVO.3mf".into()),
        },
        "verificar" => Comando::Verificar { entrada },
        _ => Comando::Info { entrada },
    })
}

pub(crate) fn analisar<I: IntoIterator<Item = std::ffi::OsString>>(args: I) -> Cli {
    let args: Vec<std::ffi::OsString> = args.into_iter().collect();
    if let Some(nome) = args.first().and_then(|a| a.to_str())
        && matches!(nome, "gerar" | "verificar" | "info")
    {
        let resto: Vec<String> = args[1..]
            .iter()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        return analisar_comando(nome, &resto);
    }
    let args = args.into_iter();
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
  modelador3d gerar PROJETO.(fzz|kicad_pcb) --saida CAIXA.3mf [--parte caixa|tampa|ambas]
  modelador3d verificar PROJETO.(fzz|kicad_pcb)
  modelador3d info PROJETO.(fzz|kicad_pcb)

SUBCOMANDOS (sem abrir a janela; para automação)
  gerar      importa o projeto Fritzing (.fzz) ou a placa do KiCad (.kicad_pcb), gera a caixa e/ou a tampa ao redor dos
             componentes e grava STL ou 3MF (pela extensão de --saida). Com
             --parte ambas, o 3MF leva as duas peças e o STL as põe lado a lado.
  verificar  imprime o relatório de imprimibilidade (balanços, detalhes
             pequenos, folgas, espessura de parede); sai com código 1 se houver
             avisos.
  info       lista os componentes e as medidas da caixa.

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
{comandos}  Com um desenho em andamento, digite medidas: 40,20 · 40x20 · 15 · 10<45 · D 12 (decimal é ponto).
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
    fn subcomandos() {
        assert_eq!(
            a(&["gerar", "p.fzz", "-o", "c.3mf", "--parte", "ambas"]),
            Cli::Comando(Comando::Gerar {
                entrada: "p.fzz".into(),
                saida: "c.3mf".into(),
                parte: Parte::Ambas
            })
        );
        assert_eq!(
            a(&["verificar", "p.fzz"]),
            Cli::Comando(Comando::Verificar {
                entrada: "p.fzz".into()
            })
        );
        assert!(matches!(a(&["gerar", "p.fzz"]), Cli::Erro(m) if m.contains("--saida")));
        assert!(matches!(a(&["gerar", "-o", "x.stl"]), Cli::Erro(m) if m.contains("projeto")));
        assert!(matches!(
            a(&["gerar", "p", "-o", "x", "--parte", "meio"]),
            Cli::Erro(_)
        ));
        assert!(matches!(a(&["info", "a.fzz", "b.fzz"]), Cli::Erro(_)));
        // um arquivo com esse nome no meio da lista continua sendo arquivo
        assert_eq!(
            a(&["x.stl", "gerar"]),
            Cli::Abrir(vec!["x.stl".into(), "gerar".into()])
        );
    }

    #[test]
    fn ajuda_menciona_o_essencial() {
        let h = ajuda();
        for s in [
            "USO",
            "--help",
            "FCStd",
            "MODELADOR_CAPTURA",
            "REC",
            "ZE",
            "gerar",
            "verificar",
        ] {
            assert!(h.contains(s), "faltou {s}");
        }
    }
}
