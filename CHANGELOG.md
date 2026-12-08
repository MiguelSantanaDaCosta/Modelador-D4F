# Mudanças

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado]

### Adicionado
- Importação de `.FCStd` sem FreeCAD (ZIP, XML, BREP e tesselação próprios),
  incluindo montagens `App::Link`, arrays e subelementos de face.
- Importação de STL, OBJ e FCStd como objetos 3D editáveis, com furos e
  combinações não destrutivos.
- Barra de comandos retrátil.
- Importação em segundo plano com botão Cancelar (`core/jobs`).
- `LICENSE-MIT`, `LICENSE-APACHE`, `SECURITY.md`, CI (fmt, clippy, testes,
  `cargo audit`, `cargo deny`) em Linux, Windows e macOS.

### Corrigido
- Segurança: BREP forjado (contagens, nós, potência de localização, Delaunay
  sem fim), zip bombs, `/dev/zero` e FIFO como arquivo, NaN/Inf em OBJ/STL,
  SVG lendo imagens do disco, `serde_json` 1.0.154 (RUSTSEC-2026-0650).
- Quatro vistas fora da tela em janelas estreitas.
- Malhas abertas por triângulos de área zero em extrusões com arcos.
