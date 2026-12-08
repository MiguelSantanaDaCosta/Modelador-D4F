# Renderização 3D: abstração e quando migrar para GPU

`src/render/backend.rs` define `Renderer` (trait) e `Frame` (descrição do quadro).
O app só conversa com o trait; `CpuRaster` (z-buffer por software) é o único backend.
Um backend wgpu entra implementando `Renderer`, sem alterar o resto.

## Medido (1400×900, esfera, release, `medir_renderizador_cpu_por_triangulos`)
| Triângulos | Em movimento (ss1) | Final (ss2) |
|---:|---:|---:|
| 4,9 mil | 43 ms | 63 ms |
| 19,6 mil | 36 ms | 72 ms |
| 78 mil | 55 ms | 99 ms |
| 160 mil | 75 ms | 129 ms |
| 400 mil | 126 ms | 194 ms |
| 810 mil | 205 ms | 292 ms |

Custo fixo ≈ 35 ms (preenchimento de pixels e pós-processamento) + ≈ 0,2 µs por triângulo.

## Decisão
- Uso atual (montagens reais: 16–80 mil triângulos): 55–100 ms, aceitável porque a
  imagem é refeita só quando algo muda, e o arrasto usa prévia simplificada.
- **Gatilho para a GPU:** montagens acima de ~200 mil triângulos ou necessidade de
  rotação fluida (>30 fps) com cena grande. Até lá, o custo/risco do wgpu não compensa.
- O custo fixo de 35 ms sugere um ganho barato antes da GPU: paralelizar o
  preenchimento por faixas de linhas (rayon), sem nova dependência de gráficos.
