"""Escreve docs/FUNCIONALIDADES.md a partir dos cenários e das capturas existentes."""
import json
import os
import subprocess
import sys
import datetime

cen_json, out_dir, puladas_txt = sys.argv[1:4]
cenarios = json.load(open(cen_json))
puladas = {}
for linha in open(puladas_txt):
    if "\t" in linha:
        n, m = linha.rstrip("\n").split("\t", 1)
        puladas[n] = m


def git(*a):
    return subprocess.run(["git", *a], capture_output=True, text=True).stdout.strip()


commit = git("rev-parse", "--short", "HEAD")
assunto = git("log", "-1", "--format=%s")
sujo = bool(git("status", "--porcelain", "--", "src", "crates"))
hoje = datetime.date.today().isoformat()

L = []
L.append("# Funcionalidades (com capturas)\n")
L.append(
    "> Gerado por `scripts/capturas.sh` — **não edite à mão**. Os textos vêm de `src/app/cenarios.rs`; "
    "as imagens, do próprio programa.\n"
)
L.append(f"- **Commit representado:** `{commit}` — {assunto}" + (" (+ alterações ainda não commitadas)" if sujo else ""))
L.append(f"- **Gerado em:** {hoje}")
L.append("- **Regra:** ao mudar, corrigir ou acrescentar uma funcionalidade, ajuste o cenário e rode `scripts/capturas.sh`: as capturas antigas são apagadas e este documento é reescrito. O histórico de capturas de sessões passadas fica em `docs/sessoes/` (não é a referência atual).\n")
L.append("## Índice\n")
for c in cenarios:
    ok = os.path.exists(os.path.join(out_dir, c["nome"] + ".png"))
    L.append(f"- [{c['titulo']}](#{c['nome']})" + ("" if ok else " *(sem captura)*"))
L.append("")
for c in cenarios:
    n = c["nome"]
    L.append(f"<a id=\"{n}\"></a>\n## {c['titulo']}\n")
    L.append(c["texto"] + "\n")
    if os.path.exists(os.path.join(out_dir, n + ".png")):
        L.append(f"![{c['titulo']}](capturas/{n}.png)\n")
        L.append(f"*Captura de `{n}.png` no commit `{commit}`.*\n")
    else:
        L.append(f"*Sem captura nesta geração: {puladas.get(n, 'não gerada')}.*\n")
open("docs/FUNCIONALIDADES.md", "w").write("\n".join(L))
