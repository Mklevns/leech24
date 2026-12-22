"""Render the two-page research note with ReportLab 4.4.9."""
from pathlib import Path
from xml.sax.saxutils import escape
from reportlab.pdfgen import canvas
from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import Paragraph
from reportlab.lib.colors import HexColor

root = Path(__file__).parent
pdf = canvas.Canvas(str(root / "paper.pdf"), pagesize=(612, 792), invariant=1)
pdf.setTitle("Leech24: smaller ciphertexts and the cost of decoding")
pdf.setAuthor("Leech24 project")
navy, teal = "#152C44", "#006B65"


def label(x, y, text, size=9, color=teal):
    pdf.setFillColor(HexColor(color))
    pdf.setFont("Helvetica-Bold", size)
    pdf.drawString(x, y, text)


parts = (root / "paper.md").read_text().split("\n---\n")
for page, part in enumerate(parts, 1):
    label(46, 756, "LEECH24    /    RESEARCH NOTE                                     v0.3.0")
    label(46, 27, f"Mklevns/leech24     /     December 2026                                                 {page}    /    {len(parts)}")
    pdf.setStrokeColor(HexColor("#98C7C5"))
    pdf.line(46, 746, 566, 746)
    y = 736
    row = 0
    for line in part.splitlines():
        if not line or line.startswith("| ---"):
            continue
        if line.startswith("|"):
            cells = line.strip("|").split("|")
            pdf.setFillColor(HexColor(navy if not row else "#EAF4F4" if row % 2 else "#F4F7FA"))
            pdf.rect(46, y - 18, 520, 18, fill=1, stroke=0)
            for i, cell in enumerate(cells):
                label(54 + i * 520 / len(cells), y - 12, cell.strip(), 9, navy if row else "#FFFFFF")
            row += 1
            y -= 18
            continue
        if row:
            y -= 8
            row = 0
        level = len(line) - len(line.lstrip("#"))
        size = [11, 21, 12, 13][level] if not line.startswith("[") else 8.6
        style = ParagraphStyle("line", fontName="Helvetica-Bold" if level else "Helvetica",
                               fontSize=size, leading=size * 1.31,
                               textColor=HexColor(teal if level > 1 else navy))
        paragraph = Paragraph(escape(line.lstrip("# ")), style)
        y -= paragraph.wrap(520, 800)[1]
        paragraph.drawOn(pdf, 46, y)
        y -= 6
    print(page, y)
    if y < 35:
        raise ValueError("page overflow")
    pdf.showPage()
pdf.save()
