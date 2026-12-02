//! Leitor de arquivos FreeCAD (`.FCStd`), sem depender do FreeCAD: abre o zip,
//! lê o documento e o BREP de cada objeto visível e o transforma em malha.
//! Sem egui.

// Ainda sem uso fora dos testes: a geometria, a malha e a interface vêm nos
// próximos pacotes (ver PLANO.md).
#[allow(dead_code)]
pub(crate) mod brep;
#[allow(dead_code)]
pub(crate) mod document;

#[cfg(test)]
mod tests {
    use super::document::FcStd;

    /// Passa por todos os BREPs dos arquivos em `FCSTD_ARQUIVOS` (caminhos
    /// separados por ':') e conta os que o analisador lê. Rode com
    /// `cargo test --release -- --ignored --nocapture le_todos_os_brep`.
    #[test]
    #[ignore]
    fn le_todos_os_brep_dos_arquivos_reais() {
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        let (mut ok, mut falhas, mut vazios) = (0, vec![], 0);
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                println!("não abriu: {caminho}");
                continue;
            };
            let arquivos: Vec<String> = f
                .objects
                .iter()
                .filter_map(|o| o.shape_file.clone())
                .collect();
            for a in arquivos {
                let t = f.read_text(&a).unwrap();
                if t.trim().is_empty() {
                    vazios += 1;
                    continue;
                }
                match super::brep::parse(&t) {
                    Ok(_) => ok += 1,
                    Err(e) => falhas.push(format!("{caminho}:{a}: {e}")),
                }
            }
        }
        println!(
            "BREPs lidos: {ok}; vazios: {vazios}; falhas: {}",
            falhas.len()
        );
        for f in falhas.iter().take(12) {
            println!("  {f}");
        }
        assert!(falhas.is_empty());
    }
}
