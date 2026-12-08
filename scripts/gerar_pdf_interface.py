#!/usr/bin/env python3
"""Gera docs/INTERFACE.pdf a partir de docs/INTERFACE.md (e das imagens de docs/capturas).

Precisa de reportlab:  python3 -m venv /tmp/venv && /tmp/venv/bin/pip install reportlab
Uso:  python3 scripts/gerar_pdf_interface.py [entrada.md] [saida.pdf]

Entende o subconjunto de Markdown usado no documento: títulos (#, ##, ###),
parágrafos, listas (- e 1.), tabelas, imagens e **negrito** / `código`.
"""
import os
import re
import sys

from reportlab.lib import colors
from reportlab.lib.enums import TA_LEFT
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import cm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (Image, KeepTogether, ListFlowable, ListItem,
                                PageBreak, Paragraph, SimpleDocTemplate,
                                Spacer, Table, TableStyle)

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ENTRADA = sys.argv[1] if len(sys.argv) > 1 else os.path.join(RAIZ, "docs", "INTERFACE.md")
SAIDA = sys.argv[2] if len(sys.argv) > 2 else os.path.join(RAIZ, "docs", "INTERFACE.pdf")
BASE = os.path.dirname(ENTRADA)


def achar_fonte(nomes):
    pastas = ["/usr/share/fonts/TTF", "/usr/share/fonts/dejavu", "/usr/share/fonts/truetype/dejavu",
              "/Library/Fonts", "C:/Windows/Fonts"]
    for p in pastas:
        for n in nomes:
            f = os.path.join(p, n)
            if os.path.exists(f):
                return f
    return None


def registrar_fontes():
    normal = achar_fonte(["DejaVuSans.ttf"])
    if not normal:
        return "Helvetica", "Helvetica-Bold", "Courier"
    negrito = achar_fonte(["DejaVuSans-Bold.ttf"]) or normal
    mono = achar_fonte(["DejaVuSansMono.ttf"]) or normal
    pdfmetrics.registerFont(TTFont("Corpo", normal))
    pdfmetrics.registerFont(TTFont("CorpoB", negrito))
    pdfmetrics.registerFont(TTFont("Mono", mono))
    pdfmetrics.registerFontFamily("Corpo", normal="Corpo", bold="CorpoB", italic="Corpo", boldItalic="CorpoB")
    return "Corpo", "CorpoB", "Mono"


CORPO, NEGRITO, MONO = registrar_fontes()
AZUL = colors.HexColor("#2a6fb8")

E = {
    "corpo": ParagraphStyle("corpo", fontName=CORPO, fontSize=9.5, leading=13.2, alignment=TA_LEFT, spaceAfter=5),
    "h1": ParagraphStyle("h1", fontName=NEGRITO, fontSize=21, leading=25, spaceAfter=10, textColor=AZUL),
    "h2": ParagraphStyle("h2", fontName=NEGRITO, fontSize=14.5, leading=18, spaceBefore=12, spaceAfter=6, textColor=AZUL, keepWithNext=1),
    "h3": ParagraphStyle("h3", fontName=NEGRITO, fontSize=11.5, leading=15, spaceBefore=8, spaceAfter=4, keepWithNext=1),
    "cel": ParagraphStyle("cel", fontName=CORPO, fontSize=8, leading=10.2),
    "celh": ParagraphStyle("celh", fontName=NEGRITO, fontSize=8, leading=10.2, textColor=colors.white),
    "leg": ParagraphStyle("leg", fontName=CORPO, fontSize=7.5, leading=9.5, textColor=colors.grey, spaceAfter=6),
}


def inline(t):
    t = t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    t = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", t)
    t = re.sub(r"`([^`]+)`", rf'<font face="{MONO}" color="#a03030">\1</font>', t)
    return t


def imagem(alt, caminho, largura_max):
    arq = os.path.join(BASE, caminho)
    if not os.path.exists(arq):
        return Paragraph(f"[imagem ausente: {caminho}]", E["corpo"])
    from PIL import Image as PI
    w, h = PI.open(arq).size
    larg = min(largura_max, w * 0.75)
    alt_img = larg * h / w
    limite = 17 * cm
    if alt_img > limite:
        larg, alt_img = larg * limite / alt_img, limite
    return KeepTogether([Image(arq, width=larg, height=alt_img), Paragraph(alt, E["leg"])])


def tabela(linhas, largura):
    cab = [c.strip() for c in linhas[0].strip().strip("|").split("|")]
    corpo = [[c.strip() for c in l.strip().strip("|").split("|")] for l in linhas[2:]]
    n = len(cab)
    dados = [[Paragraph(inline(c), E["celh"]) for c in cab]]
    for r in corpo:
        r = (r + [""] * n)[:n]
        dados.append([Paragraph(inline(c), E["cel"]) for c in r])
    # larguras proporcionais ao conteúdo (limitadas)
    pesos = [max(6, min(48, max(len(c) for c in [cab[i]] + [r[i] if i < len(r) else "" for r in corpo]))) for i in range(n)]
    tot = sum(pesos)
    cols = [largura * p / tot for p in pesos]
    t = Table(dados, colWidths=cols, repeatRows=1)
    t.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, 0), AZUL),
        ("ROWBACKGROUNDS", (0, 1), (-1, -1), [colors.white, colors.HexColor("#f1f5fa")]),
        ("GRID", (0, 0), (-1, -1), 0.3, colors.HexColor("#c4cfdc")),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("LEFTPADDING", (0, 0), (-1, -1), 3), ("RIGHTPADDING", (0, 0), (-1, -1), 3),
        ("TOPPADDING", (0, 0), (-1, -1), 2), ("BOTTOMPADDING", (0, 0), (-1, -1), 2),
    ]))
    return [t, Spacer(1, 6)]


def converter(texto, largura):
    fluxo = []
    linhas = texto.split("\n")
    i = 0
    par = []

    def fechar_par():
        nonlocal par
        if par:
            fluxo.append(Paragraph(inline(" ".join(par)), E["corpo"]))
            par = []

    while i < len(linhas):
        l = linhas[i]
        s = l.strip()
        if not s:
            fechar_par()
            i += 1
        elif s.startswith("# "):
            fechar_par()
            fluxo.append(Paragraph(inline(s[2:]), E["h1"]))
            i += 1
        elif s.startswith("## "):
            fechar_par()
            fluxo.append(Paragraph(inline(s[3:]), E["h2"]))
            i += 1
        elif s.startswith("### "):
            fechar_par()
            fluxo.append(Paragraph(inline(s[4:]), E["h3"]))
            i += 1
        elif s.startswith("!["):
            fechar_par()
            m = re.match(r"!\[(.*?)\]\((.*?)\)", s)
            if m:
                fluxo.append(imagem(m.group(1), m.group(2), largura))
            i += 1
        elif s.startswith("|"):
            fechar_par()
            bloco = []
            while i < len(linhas) and linhas[i].strip().startswith("|"):
                bloco.append(linhas[i])
                i += 1
            if len(bloco) >= 2:
                fluxo.extend(tabela(bloco, largura))
        elif re.match(r"^(- |\d+\. )", s):
            fechar_par()
            ordenada = bool(re.match(r"^\d+\. ", s))
            itens = []
            while i < len(linhas) and re.match(r"^(- |\d+\. )", linhas[i]):
                item = inline(re.sub(r"^(- |\d+\. )", "", linhas[i]))
                i += 1
                # linhas recuadas: continuação do texto ou sub-itens (marcador)
                while i < len(linhas) and linhas[i].startswith("   ") and linhas[i].strip():
                    t = linhas[i].strip()
                    if t.startswith("- "):
                        item += "<br/>&nbsp;&nbsp;&bull; " + inline(t[2:])
                    else:
                        item += " " + inline(t)
                    i += 1
                itens.append(ListItem(Paragraph(item, E["corpo"]), leftIndent=12))
            fluxo.append(ListFlowable(itens, bulletType="1" if ordenada else "bullet", start=None if not ordenada else 1,
                                      bulletFontName=CORPO, bulletFontSize=8, leftIndent=14))
            continue
        else:
            par.append(s)
            i += 1
    fechar_par()
    return fluxo


def rodape(canvas, doc):
    canvas.saveState()
    canvas.setFont(CORPO, 7.5)
    canvas.setFillColor(colors.grey)
    canvas.drawString(2 * cm, 1.2 * cm, "Modelador 3D: interface")
    canvas.drawRightString(A4[0] - 2 * cm, 1.2 * cm, f"página {doc.page}")
    canvas.restoreState()


def main():
    texto = open(ENTRADA, encoding="utf-8").read()
    doc = SimpleDocTemplate(SAIDA, pagesize=A4, leftMargin=2 * cm, rightMargin=2 * cm, topMargin=1.8 * cm,
                            bottomMargin=1.8 * cm, title="Modelador 3D: interface", author="Modelador 3D")
    largura = A4[0] - 4 * cm
    doc.build(converter(texto, largura), onFirstPage=rodape, onLaterPages=rodape)
    print(f"gerado {SAIDA} ({os.path.getsize(SAIDA) // 1024} KB)")


if __name__ == "__main__":
    main()
