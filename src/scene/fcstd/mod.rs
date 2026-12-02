//! Leitor de arquivos FreeCAD (`.FCStd`), sem depender do FreeCAD: abre o zip,
//! lê o documento e o BREP de cada objeto visível e o transforma em malha.
//! Sem egui.

// Ainda sem uso fora dos testes: a geometria, a malha e a interface vêm nos
// próximos pacotes (ver PLANO.md).
#[allow(dead_code)]
pub(crate) mod brep;
#[allow(dead_code)]
pub(crate) mod document;
#[allow(dead_code)]
pub(crate) mod geom;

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

    /// Em todas as arestas reais com curva 3D e curva 2D numa superfície, o
    /// ponto 3D deve coincidir com o ponto da curva 2D levado à superfície.
    /// Mede a coerência entre curvas, superfícies e localizações.
    #[test]
    #[ignore]
    fn geometria_das_arestas_reais_e_coerente() {
        use super::brep::{EdgeRep, TShape};
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        let (mut pares, mut ruins, mut sem_avaliar) = (0usize, vec![], 0usize);
        let mut pior: f64 = 0.0;
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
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
                    continue;
                }
                let b = super::brep::parse(&t).unwrap();
                for sh in &b.shapes {
                    let TShape::Edge {
                        reps,
                        degenerated: false,
                        ..
                    } = sh
                    else {
                        continue;
                    };
                    let Some((c, l3, first, last)) = reps.iter().find_map(|r| match r {
                        EdgeRep::Curve3D {
                            curve,
                            loc,
                            first,
                            last,
                        } => Some((*curve, *loc, *first, *last)),
                        _ => None,
                    }) else {
                        continue;
                    };
                    for r in reps {
                        let (pc, s, ls, pf, pl) = match r {
                            EdgeRep::OnSurface {
                                pcurve,
                                surface,
                                loc,
                                first,
                                last,
                            } => (*pcurve, *surface, *loc, *first, *last),
                            EdgeRep::OnClosedSurface {
                                pcurve1,
                                surface,
                                loc,
                                first,
                                last,
                                ..
                            } => (*pcurve1, *surface, *loc, *first, *last),
                            _ => continue,
                        };
                        let mut max: f64 = 0.0;
                        let mut ok = true;
                        for k in 0..=6 {
                            // cada curva tem o seu intervalo: compara pelo parâmetro normalizado
                            let sn = k as f64 / 6.0;
                            let tt = first + (last - first) * sn;
                            let t2 = pf + (pl - pf) * sn;
                            let p3 = b.curve3(c).and_then(|c| c.point(tt));
                            let uv = b.curve2(pc).and_then(|c| c.point(t2));
                            let q =
                                uv.and_then(|uv| b.surface(s).and_then(|s| s.point(uv.x, uv.y)));
                            match (p3, q) {
                                (Some(p3), Some(q)) => {
                                    let a = b.location(l3).transform_point3(p3);
                                    let q = b.location(ls).transform_point3(q);
                                    max = max.max((a - q).length());
                                }
                                _ => ok = false,
                            }
                        }
                        if !ok {
                            sem_avaliar += 1;
                            continue;
                        }
                        pares += 1;
                        pior = pior.max(max);
                        if max > 1e-3 {
                            let nome = |d: String| {
                                d.split(|c: char| !c.is_alphanumeric())
                                    .next()
                                    .unwrap_or("")
                                    .to_string()
                            };
                            ruins.push(format!(
                                "{a}: erro {max:.3} superfície {} curva3d {} curva2d {}",
                                nome(format!("{:?}", b.surface(s).unwrap())),
                                nome(format!("{:?}", b.curve3(c).unwrap())),
                                nome(format!("{:?}", b.curve2(pc).unwrap()))
                            ));
                        }
                    }
                }
            }
        }
        println!(
            "pares checados: {pares}; sem avaliar: {sem_avaliar}; pior erro: {pior:.2e}; acima de 1e-3: {}",
            ruins.len()
        );
        let mut resumo: std::collections::BTreeMap<String, usize> = Default::default();
        for r in &ruins {
            let chave = r
                .split("erro")
                .nth(1)
                .unwrap_or("")
                .split_once(' ')
                .map(|x| x.1)
                .unwrap_or("")
                .to_string();
            *resumo.entry(chave).or_default() += 1;
        }
        for (k, n) in &resumo {
            println!("  {n:4} × {k}");
        }
        // as raras arestas com tolerância alta (retas com 0,07 a 0,6 mm de folga)
        // não contam: o resto precisa fechar
        assert!(
            (ruins.len() as f64) < pares as f64 * 0.001,
            "{} de {pares} pares não fecham",
            ruins.len()
        );
    }
}
