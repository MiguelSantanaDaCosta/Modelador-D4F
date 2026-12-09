#!/usr/bin/env python3
"""Gera PDFs da documentação em formato ABNT (NBR 14724 e correlatas) a partir de Markdown.

Uso:  python3 scripts/gerar_pdf_abnt.py docs/INTERFACE.md [docs/INTERFACE.pdf]
Precisa de: reportlab e pillow  (python3 -m venv /tmp/venv && /tmp/venv/bin/pip install reportlab pillow)

O que segue a ABNT:
- NBR 14724: A4; margens esquerda e superior 3 cm, direita e inferior 2 cm; fonte Times 12;
  espaçamento 1,5 no texto (simples em resumo, legendas, tabelas, referências); parágrafo com
  recuo de 1,25 cm; capa, folha de rosto, resumo, listas de ilustrações e de tabelas, sumário;
  seções primárias começam em nova página; páginas contadas desde a capa e numeradas no canto
  superior direito a partir da primeira página textual; legendas de figuras e tabelas no alto e
  fonte embaixo; tabelas sem linhas verticais.
- NBR 6024: numeração progressiva das seções (1, 1.1, 1.1.1); alíneas (a, b, c) e subalíneas.
- NBR 6027: sumário com os números das páginas.
- NBR 6023: lista de referências em ordem alfabética, alinhada à esquerda, espaçamento simples.
- NBR 10520: citações no texto no sistema autor-data (escritas no próprio Markdown).

Markdown aceito: bloco inicial `---` com os dados da capa; `#` título (usado só na capa);
`##` seção primária; `###` secundária; `####` terciária; parágrafos; listas (`- ` e `1. `, com
sub-itens recuados); tabelas (precedidas de uma linha `Tabela: título`); imagens
`![Legenda](caminho "Fonte: ...")`; **negrito**, *itálico* e `código`. A seção "Referências"
vira a lista de referências (um parágrafo por entrada).
"""
import os
import re
import sys

from reportlab.lib import colors
from reportlab.lib.enums import TA_CENTER, TA_JUSTIFY, TA_LEFT
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import cm
from reportlab.platypus import (BaseDocTemplate, Frame, Image, KeepTogether, NextPageTemplate,
                                PageBreak, PageTemplate, Paragraph, Spacer, Table, TableStyle)
from reportlab.platypus.tableofcontents import TableOfContents

ENTRADA = sys.argv[1]
SAIDA = sys.argv[2] if len(sys.argv) > 2 else os.path.splitext(ENTRADA)[0] + ".pdf"
BASE = os.path.dirname(os.path.abspath(ENTRADA))
FONTE, NEGRITO, ITALICO, MONO = "Times-Roman", "Times-Bold", "Times-Italic", "Courier"
AVISOS = []

SUBST = {"▾": "v", "▸": ">", "▶": ">", "▼": "v", "→": "->", "≥": ">=", "≤": "<=", "✓": "ok", "✔": "ok",
         "‑": "-", " ": " ", "⟂": "perp.", "∠": "angulo", "≠": "!=", "≈": "~", "−": "-", "•": "-",
         " ": " ", "´": "'", "ʼ": "'", "’": "'", "‘": "'"}


def limpa(t):
    """Troca o que a fonte padrão do PDF (Times, WinAnsi) não desenha."""
    for a, b in SUBST.items():
        t = t.replace(a, b)
    saida = []
    for ch in t:
        try:
            ch.encode("cp1252")
            saida.append(ch)
        except UnicodeEncodeError:
            AVISOS.append(ch)
            saida.append("?")
    return "".join(saida)


def inline(t):
    t = limpa(t).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    t = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", t)
    t = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<i>\1</i>", t)
    t = re.sub(r"`([^`]+)`", rf'<font face="{MONO}" size="10.5">\1</font>', t)
    return t


# ------------------------------------------------------------------ estilos
def st(nome, **kw):
    base = dict(fontName=FONTE, fontSize=12, leading=18, alignment=TA_JUSTIFY)
    base.update(kw)
    return ParagraphStyle(nome, **base)


E = {
    "corpo": st("corpo", firstLineIndent=1.25 * cm),
    "sem_recuo": st("sem_recuo"),
    "alinea": st("alinea", leftIndent=2.0 * cm, bulletIndent=1.25 * cm, bulletFontName=FONTE, bulletFontSize=12),
    "h1": st("h1", fontName=NEGRITO, alignment=TA_LEFT, spaceBefore=0, spaceAfter=18, keepWithNext=1),
    "h2": st("h2", fontName=FONTE, alignment=TA_LEFT, spaceBefore=12, spaceAfter=12, keepWithNext=1),
    "h3": st("h3", fontName=NEGRITO, alignment=TA_LEFT, spaceBefore=12, spaceAfter=12, keepWithNext=1),
    "h4": st("h4", fontName=FONTE, alignment=TA_LEFT, spaceBefore=12, spaceAfter=12, keepWithNext=1),
    "pre": st("pre", fontName=NEGRITO, alignment=TA_CENTER, spaceAfter=18),
    "centro": st("centro", alignment=TA_CENTER),
    "centro_b": st("centro_b", alignment=TA_CENTER, fontName=NEGRITO),
    "resumo": st("resumo", leading=14, firstLineIndent=0),
    "legenda": st("legenda", fontSize=10, leading=12, alignment=TA_CENTER, spaceBefore=6, spaceAfter=4, keepWithNext=1),
    "fonte": st("fonte", fontSize=10, leading=12, alignment=TA_CENTER, spaceAfter=12),
    "cel": st("cel", fontSize=10, leading=12, alignment=TA_LEFT),
    "celh": st("celh", fontSize=10, leading=12, alignment=TA_LEFT, fontName=NEGRITO),
    "ref": st("ref", leading=14, alignment=TA_LEFT, spaceAfter=14, firstLineIndent=0),
    "natureza": st("natureza", fontSize=12, leading=14, leftIndent=8 * cm, alignment=TA_JUSTIFY),
}


class Titulo(Paragraph):
    """Título de seção que avisa o sumário."""

    def __init__(self, texto, estilo, nivel, entrada):
        super().__init__(texto, estilo)
        self.nivel, self.entrada = nivel, entrada


class Legenda(Paragraph):
    def __init__(self, texto, tipo, entrada):
        super().__init__(texto, E["legenda"])
        self.tipo, self.entrada = tipo, entrada


class ListaDe(TableOfContents):
    """Lista de ilustrações / de tabelas (mesmo mecanismo do sumário)."""

    def __init__(self, tipo):
        super().__init__()
        self.tipo = tipo
        self.dotsMinLevel = 0
        self.levelStyles = [ParagraphStyle("ld" + tipo, fontName=FONTE, fontSize=12, leading=14,
                                           leftIndent=0, rightIndent=1.0 * cm, firstLineIndent=0, spaceAfter=6)]

    def notify(self, kind, stuff):
        if kind == self.tipo:
            self.addEntry(*stuff)


class Documento(BaseDocTemplate):
    def __init__(self, arq, **kw):
        super().__init__(arq, pagesize=A4, leftMargin=3 * cm, topMargin=3 * cm, rightMargin=2 * cm,
                         bottomMargin=2 * cm, **kw)
        quadro = Frame(3 * cm, 2 * cm, A4[0] - 5 * cm, A4[1] - 5 * cm, id="q",
                       leftPadding=0, rightPadding=0, topPadding=0, bottomPadding=0)
        self.addPageTemplates([
            PageTemplate(id="pre", frames=[quadro]),
            PageTemplate(id="texto", frames=[quadro], onPage=self.numerar),
        ])

    @staticmethod
    def numerar(canvas, doc):
        # NBR 14724: número no canto superior direito, a 2 cm da borda
        canvas.saveState()
        canvas.setFont(FONTE, 10)
        canvas.drawRightString(A4[0] - 2 * cm, A4[1] - 2 * cm, str(doc.page))
        canvas.restoreState()

    def afterFlowable(self, f):
        if isinstance(f, Titulo) and f.entrada:
            self.notify("TOCEntry", (f.nivel, f.entrada, self.page))
        elif isinstance(f, Legenda):
            self.notify(f.tipo, (0, f.entrada, self.page))


# ------------------------------------------------------------------ conteúdo
def front_matter(texto):
    m = re.match(r"^---\n(.*?)\n---\n", texto, re.S)
    dados = {}
    if m:
        for l in m.group(1).split("\n"):
            if ":" in l:
                k, v = l.split(":", 1)
                dados[k.strip()] = v.strip()
        texto = texto[m.end():]
    return dados, texto


def imagem(arq, largura):
    from PIL import Image as PI
    w, h = PI.open(arq).size
    larg = min(largura, w * 0.75)
    alt = larg * h / w
    limite = 15 * cm
    if alt > limite:
        larg, alt = larg * limite / alt, limite
    return Image(arq, width=larg, height=alt)


def tabela(linhas, largura):
    cab = [c.strip() for c in linhas[0].strip().strip("|").split("|")]
    corpo = [[c.strip() for c in l.strip().strip("|").split("|")] for l in linhas[2:]]
    n = len(cab)
    dados = [[Paragraph(inline(c), E["celh"]) for c in cab]]
    for r in corpo:
        r = (r + [""] * n)[:n]
        dados.append([Paragraph(inline(c), E["cel"]) for c in r])
    pesos = [max(6, min(46, max([len(cab[i])] + [len(r[i]) if i < len(r) else 0 for r in corpo]))) for i in range(n)]
    tot = sum(pesos)
    t = Table(dados, colWidths=[largura * p / tot for p in pesos], repeatRows=1)
    t.setStyle(TableStyle([
        # tabelas ABNT/IBGE: sem linhas verticais; traços no alto, sob o cabeçalho e no fim
        ("LINEABOVE", (0, 0), (-1, 0), 1.0, colors.black),
        ("LINEBELOW", (0, 0), (-1, 0), 0.6, colors.black),
        ("LINEBELOW", (0, -1), (-1, -1), 1.0, colors.black),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("LEFTPADDING", (0, 0), (-1, -1), 3), ("RIGHTPADDING", (0, 0), (-1, -1), 3),
        ("TOPPADDING", (0, 0), (-1, -1), 2), ("BOTTOMPADDING", (0, 0), (-1, -1), 2),
    ]))
    return t


def letra(i):
    return chr(ord("a") + i % 26) * (1 + i // 26)


def converter(texto, dados):
    largura = A4[0] - 5 * cm
    linhas = texto.split("\n")
    fluxo, par = [], []
    cont = {"fig": 0, "tab": 0}
    num = [0, 0, 0, 0]
    fonte_padrao = dados.get("fonte", "Fonte: elaborado pela equipe do projeto (2026).")
    fonte_figuras = dados.get("fonte_figuras", "Fonte: captura de tela do programa Modelador 3D (2026).")
    titulo_tab = None
    em_ref = False
    primeira_secao = True

    def fechar():
        nonlocal par
        if par:
            fluxo.append(Paragraph(inline(" ".join(par)), E["ref"] if em_ref else E["corpo"]))
            par = []

    i = 0
    while i < len(linhas):
        s = linhas[i].strip()
        if not s:
            fechar()
            i += 1
            continue
        m = re.match(r"^(#{2,4})\s+(.*)$", s)
        if m:
            fechar()
            nivel = len(m.group(1)) - 1
            nome = re.sub(r"^\d+(\.\d+)*\.?\s+", "", m.group(2))
            em_ref = nome.lower().startswith("referências")
            if nivel == 1:
                if not primeira_secao:
                    fluxo.append(PageBreak())
                primeira_secao = False
                if em_ref:
                    texto_t = limpa(nome).upper()
                    fluxo.append(Titulo(texto_t, E["pre"], 0, texto_t))
                else:
                    num[0] += 1
                    num[1] = num[2] = num[3] = 0
                    texto_t = f"{num[0]} {limpa(nome).upper()}"
                    fluxo.append(Titulo(texto_t, E["h1"], 0, texto_t))
            else:
                num[nivel - 1] += 1
                for k in range(nivel, 4):
                    num[k] = 0
                numero = ".".join(str(x) for x in num[:nivel])
                t = limpa(nome)
                t = t.upper() if nivel == 2 else t
                texto_t = f"{numero} {t}"
                fluxo.append(Titulo(texto_t, E[f"h{nivel + 1}"], nivel - 1, texto_t if nivel == 2 else None))
            i += 1
            continue
        if s.startswith("Tabela: "):
            fechar()
            titulo_tab = s[len("Tabela: "):]
            i += 1
            continue
        m = re.match(r'^!\[(.*?)\]\((.*?)(?:\s+"(.*?)")?\)$', s)
        if m:
            fechar()
            cont["fig"] += 1
            arq = os.path.join(BASE, m.group(2))
            leg = limpa(f"Figura {cont['fig']} – {m.group(1)}")
            if os.path.exists(arq):
                corpo_fig = imagem(arq, largura)
            else:
                corpo_fig = Paragraph(f"[imagem ausente: {m.group(2)}]", E["fonte"])
            fluxo.append(KeepTogether([Legenda(inline(leg), "FigEntry", limpa(leg)), corpo_fig,
                                       Spacer(1, 4), Paragraph(inline(m.group(3) or fonte_figuras), E["fonte"])]))
            i += 1
            continue
        if s.startswith("|"):
            fechar()
            bloco = []
            while i < len(linhas) and linhas[i].strip().startswith("|"):
                bloco.append(linhas[i])
                i += 1
            if len(bloco) >= 2:
                cont["tab"] += 1
                leg = limpa(f"Tabela {cont['tab']} – {titulo_tab or 'Quadro de dados'}")
                titulo_tab = None
                fluxo.append(Legenda(inline(leg), "TabEntry", limpa(leg)))
                fluxo.append(tabela(bloco, largura))
                fluxo.append(Paragraph(inline(fonte_padrao), E["fonte"]))
            continue
        if re.match(r"^(- |\d+\. )", s):
            fechar()
            k = 0
            while i < len(linhas) and re.match(r"^(- |\d+\. )", linhas[i]):
                item = inline(re.sub(r"^(- |\d+\. )", "", linhas[i]))
                i += 1
                while i < len(linhas) and linhas[i].startswith("   ") and linhas[i].strip():
                    t = linhas[i].strip()
                    item += ("<br/>&nbsp;&nbsp;&nbsp;– " + inline(t[2:])) if t.startswith("- ") else " " + inline(t)
                    i += 1
                fluxo.append(Paragraph(item, E["alinea"], bulletText=f"{letra(k)})"))
                k += 1
            fluxo.append(Spacer(1, 6))
            continue
        par.append(s)
        i += 1
    fechar()
    return fluxo


def pre_textuais(d, listas):
    f = []
    inst = limpa(d.get("instituicao", "")).upper()
    autor = limpa(d.get("autor", ""))
    titulo = limpa(d.get("titulo", ""))
    sub = limpa(d.get("subtitulo", ""))
    local, ano = limpa(d.get("local", "Brasil")), d.get("ano", "2026")
    nat = limpa(d.get("natureza", ""))
    # capa
    f += [Paragraph(inst, E["centro_b"]), Spacer(1, 3.2 * cm), Paragraph(autor.upper(), E["centro"]),
          Spacer(1, 5.5 * cm), Paragraph(titulo.upper(), E["centro_b"])]
    if sub:
        f.append(Paragraph(sub, E["centro"]))
    f += [Spacer(1, 7.2 * cm), Paragraph(local, E["centro"]), Paragraph(str(ano), E["centro"]), PageBreak()]
    # folha de rosto
    f += [Paragraph(autor.upper(), E["centro"]), Spacer(1, 5.2 * cm), Paragraph(titulo.upper(), E["centro_b"])]
    if sub:
        f.append(Paragraph(sub, E["centro"]))
    f += [Spacer(1, 3.0 * cm), Paragraph(nat, E["natureza"]), Spacer(1, 6.0 * cm),
          Paragraph(local, E["centro"]), Paragraph(str(ano), E["centro"]), PageBreak()]
    # resumo
    if d.get("resumo"):
        f += [Paragraph("RESUMO", E["pre"]), Paragraph(inline(d["resumo"]), E["resumo"]), Spacer(1, 12)]
        if d.get("palavras_chave"):
            f.append(Paragraph(f"<b>Palavras-chave</b>: {inline(d['palavras_chave'])}.", E["resumo"]))
        f.append(PageBreak())
    if d.get("abstract"):
        f += [Paragraph("ABSTRACT", E["pre"]), Paragraph(inline(d["abstract"]), E["resumo"]), Spacer(1, 12)]
        if d.get("keywords"):
            f.append(Paragraph(f"<b>Keywords</b>: {inline(d['keywords'])}.", E["resumo"]))
        f.append(PageBreak())
    for titulo_l, lista in listas:
        f += [Paragraph(titulo_l, E["pre"]), lista, PageBreak()]
    return f


def main():
    texto = open(ENTRADA, encoding="utf-8").read()
    dados, texto = front_matter(texto)
    if not dados.get("titulo"):
        m = re.search(r"^# (.*)$", texto, re.M)
        dados["titulo"] = m.group(1) if m else "Documento"
    texto = re.sub(r"^# .*\n", "", texto, count=1, flags=re.M)
    corpo = converter(texto, dados)
    nfig = sum(1 for f in corpo if isinstance(f, KeepTogether) and any(isinstance(x, Legenda) for x in f._content))
    ntab = sum(1 for f in corpo if isinstance(f, Legenda))
    listas = []
    if nfig:
        listas.append(("LISTA DE ILUSTRAÇÕES", ListaDe("FigEntry")))
    if ntab:
        listas.append(("LISTA DE TABELAS", ListaDe("TabEntry")))
    sumario = TableOfContents()
    sumario.dotsMinLevel = 0
    sumario.levelStyles = [
        ParagraphStyle("t0", fontName=NEGRITO, fontSize=12, leading=18, leftIndent=0, rightIndent=1.0 * cm, spaceAfter=2),
        ParagraphStyle("t1", fontName=FONTE, fontSize=12, leading=16, leftIndent=0.6 * cm, rightIndent=1.0 * cm, spaceAfter=0),
    ]
    historia = pre_textuais(dados, listas)
    historia += [Paragraph("SUMÁRIO", E["pre"]), sumario, NextPageTemplate("texto"), PageBreak()]
    historia += corpo
    doc = Documento(SAIDA, title=limpa(dados["titulo"]), author=limpa(dados.get("autor", "")))
    doc.multiBuild(historia)
    if AVISOS:
        print("aviso: caracteres sem glifo na fonte Times (viraram '?'):", sorted(set(AVISOS)))
    print(f"gerado {SAIDA} ({os.path.getsize(SAIDA) // 1024} KB)")


if __name__ == "__main__":
    main()
