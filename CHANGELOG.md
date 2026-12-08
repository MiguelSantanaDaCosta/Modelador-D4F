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

### Mudado
- Workspace Cargo: `m3d-core`, `m3d-scene`, `m3d-features` e o app. A lógica de
  negócio não depende mais de egui nem do `App`; `circuit` e `printcheck`
  saíram do `core`.
- Projeto salvo com `schema_version`, migrações e gravação atômica; autosave com
  recuperação.
- Verificar impressão, exportar e abrir projeto rodam em segundo plano
  (cancelável).
- Bibliotecas do Manifold pré-compiladas (`docs/BUILD.md`).

### Corrigido
- Segurança: BREP forjado (contagens, nós, potência de localização, Delaunay
  sem fim), zip bombs, `/dev/zero` e FIFO como arquivo, NaN/Inf em OBJ/STL,
  SVG lendo imagens do disco, `serde_json` 1.0.154 (RUSTSEC-2026-0650).
- Quatro vistas fora da tela em janelas estreitas.
- Malhas abertas por triângulos de área zero em extrusões com arcos.
