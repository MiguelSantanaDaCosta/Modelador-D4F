# Política de segurança

## Reportar uma vulnerabilidade
Não abra uma issue pública. Envie os detalhes em particular ao mantenedor do
repositório (use o recurso "Report a vulnerability" do GitHub ou o e-mail
indicado no perfil) com:
- versão (`git rev-parse --short HEAD`) e sistema operacional;
- o arquivo ou os passos que reproduzem o problema;
- o efeito observado (travamento, memória, leitura de arquivo etc.).

Respondemos em até 7 dias e publicamos a correção e o crédito (se desejado)
depois que uma versão corrigida estiver disponível.

## O que consideramos vulnerabilidade
O aplicativo abre arquivos de terceiros (`.FCStd`, `.fzz`, `.fzpz`, STL, OBJ,
projetos `.json`). São vulnerabilidades: execução de código, leitura ou escrita
de arquivos fora do esperado, esgotamento de memória/CPU, travamento ou perda de
dados provocados por um arquivo forjado.

## Defesas já existentes
- Leitura com teto de tamanho e só de arquivos comuns (`core/safeio`).
- Contagens, graus, nós e coordenadas do BREP validados.
- Importação em segundo plano, cancelável e com captura de pânico (`core/jobs`).
- SVG só aceita imagens embutidas; nenhum caminho do disco é aberto.
- `cargo audit` e `cargo deny` no CI; fuzzer e provas de conceito em
  `src/seguranca_tests.rs` (`scripts/seguranca.sh`).

Detalhes e histórico em [`docs/03-seguranca.md`](docs/03-seguranca.md).
