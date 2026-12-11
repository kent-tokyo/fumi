"""Rebuilds ja-judgment.pdf from the objects of the court's PDF (see SOURCES.md)."""
import hashlib
import pathlib
import sys
import zlib
lines = [
 "2 J","0.57 w","BT /F1 12.00 Tf ET",
 "BT 87.87 733.41 Td (　　　　　　　　　主　　　　文) Tj ET",
 "BT 87.87 705.06 Td (　　　　　本件上告を棄却する。) Tj ET",
 "BT 87.87 676.72 Td (　　　　　上告費用は上告人の負担とする。) Tj ET",
 "BT 87.87 648.37 Td (　　　　　　　　　理　　　　由) Tj ET",
 "BT 87.87 620.02 Td (　論旨は、原審の事実認定乃至証拠の取捨選択を非難し、これを前提として法令遠) Tj ET",
 "BT 87.87 591.68 Td (背ありと主張するものであって、採用のかぎりでない。) Tj ET",
 "BT 87.87 563.33 Td (　よって、民訴四〇一条、九五条、八九条に従い、裁判官全員の一致で、主文のと) Tj ET",
 "BT 87.87 534.98 Td (おり判決する。) Tj ET",
 "BT 87.87 506.64 Td (　　　　　最高裁判所第一小法廷) Tj ET",
 "BT 87.87 478.29 Td (　　　　　　　　　裁判長裁判官　　　　斎　　　藤　　　悠　　　輔) Tj ET",
 "BT 87.87 449.94 Td (　　　　　　　　　　　　裁判官　　　　入　　　江　　　俊　　　郎) Tj ET",
 "BT 87.87 421.60 Td (　　　　　　　　　　　　裁判官　　　　下　飯　坂　　　潤　　　夫) Tj ET",
 "BT 87.87 393.25 Td (　　　　　　　　　　　　裁判官　　　　高　　　木　　　常　　　七) Tj ET",
 "BT /F1 10.00 Tf ET",
 "BT 285.14 53.69 Td (- 1 -) Tj ET",
]
content = ("\n".join(lines) + "\n").encode("cp932")
# The decoded content stream of the original file, byte for byte.
assert len(content) == 1074
assert hashlib.sha256(content).hexdigest().startswith("4647b515b5941e87")
W = "[1 [" + " ".join(["500"]*95) + " ]\n 231 325 500 631 [500] 326 389 500\n]"
def font(n, style):
    name = "MS-Mincho" + style
    return {
      n: f"<</Type /Font\n/Subtype /Type0\n/BaseFont /{name}-90msp-RKSJ-H\n/Encoding /90msp-RKSJ-H\n/DescendantFonts [{n+1} 0 R]\n>>",
      n+1: f"<</Type /Font\n/Subtype /CIDFontType0\n/BaseFont /{name}\n/CIDSystemInfo <</Registry (Adobe) /Ordering (Japan1) /Supplement 2>>\n/FontDescriptor {n+2} 0 R\n/DW 1000\n/W {W}\n>>",
      n+2: f"<</Type /FontDescriptor\n/FontName /{name}\n/Flags 6\n/FontBBox [0 0 1000 1000]\n/ItalicAngle 0\n/Ascent 1000\n/Descent 0\n/CapHeight 1000\n/StemV 10\n>>",
    }
objs = {}
objs[3] = "<</Type /Page\n/Parent 1 0 R\n/Resources 2 0 R\n/Contents 4 0 R>>"
z = zlib.compress(content, 9)
objs[4] = (f"<</Filter /FlateDecode /Length {len(z)}>>", z)
objs[1] = "<</Type /Pages\n/Kids [3 0 R ]\n/Count 1\n/MediaBox [0 0 595.28 841.89]\n>>"
for n, st in ((5,""),(8,",Bold"),(11,",Italic"),(14,",BoldItalic")): objs.update(font(n, st))
objs[2] = "<<\n/ProcSet [/PDF /Text /ImageB /ImageC /ImageI]\n/Font <<\n/F1 5 0 R\n/F2 8 0 R\n/F3 11 0 R\n/F4 14 0 R\n>>\n/XObject <<\n>>\n>>"
objs[17] = "<<\n/Producer (FPDF 1.6)\n/CreationDate (D:20100319132401)\n>>"
objs[18] = "<<\n/Type /Catalog\n/Pages 1 0 R\n/OpenAction [3 0 R /FitH null]\n/PageLayout /OneColumn\n>>"
order = [3,4,1,5,6,7,8,9,10,11,12,13,14,15,16,2,17,18]
out = bytearray(b"%PDF-1.3\n"); off = {}
for n in order:
    off[n] = len(out); o = objs[n]
    if isinstance(o, tuple):
        out += f"{n} 0 obj\n{o[0]}\nstream\n".encode() + o[1] + b"\nendstream\nendobj\n"
    else:
        out += f"{n} 0 obj\n{o}\nendobj\n".encode()
x = len(out)
out += b"xref\n0 19\n0000000000 65535 f \n" + b"".join(f"{off[i]:010d} 00000 n \n".encode() for i in range(1,19))
out += f"trailer\n<<\n/Size 19\n/Root 18 0 R\n/Info 17 0 R\n>>\nstartxref\n{x}\n%%EOF\n".encode()
open(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).with_name("ja-judgment.pdf"), "wb").write(out)
