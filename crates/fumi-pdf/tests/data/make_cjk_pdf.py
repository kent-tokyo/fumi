"""Builds cjk.pdf: Chinese, Korean and Japanese text in CID fonts the PDF
does not embed, without /ToUnicode, one page each (harumi #181-#184)."""
import pathlib


def pdf(objects):
    """A PDF from its objects (bodies, numbered from 1; 1 is the catalog)."""
    body = b"%PDF-1.7\n"
    offsets = []
    for i, o in enumerate(objects, 1):
        offsets.append(len(body))
        body += f"{i} 0 obj\n".encode() + o + b"\nendobj\n"
    xref = len(body)
    body += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    body += b"".join(f"{o:010} 00000 n \n".encode() for o in offsets)
    body += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return body


# (ordering, CMap, font name, codes; the last two pages are vertical.)
cjk = [
    ("GB1", "Identity-H", "STSong-Light", "11CF0ED3"),          # 中文, song-sc
    ("CNS1", "Identity-H", "MHei-Medium", "029502D6"),          # 中文, hei-tc
    ("Korea1", "UniKS-UCS2-H", "HYGoThic-Medium", "D55CAE00"),  # 한글, gothic-kr
    ("Korea1", "Identity-V", "HYSMyeongJo-Medium", "0CE004D6"),  # 한글, batang-kr
    ("Japan1", "V", "Ryumin-Light", "467C4B5C"),                 # 日本, mincho
]
objs = [b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [%s] /Count %d >>" % (b" ".join(b"%d 0 R" % (3 + 4 * i) for i in range(len(cjk))), len(cjk))]
for i, (ordering, cmap, name, codes) in enumerate(cjk):
    n = 3 + 4 * i
    pos = b"150 260" if cmap.endswith("V") else b"60 150"
    body = b"BT /F1 60 Tf " + pos + b" Td <" + codes.encode() + b"> Tj ET"
    objs += [
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R >>" % (n + 2, n + 1),
        b"<< /Length %d >>\nstream\n" % len(body) + body + b"\nendstream",
        b"<< /Type /Font /Subtype /Type0 /BaseFont /%s /Encoding /%s /DescendantFonts [%d 0 R] >>" % (name.encode(), cmap.encode(), n + 3),
        b"<< /Type /Font /Subtype /CIDFontType0 /BaseFont /%s /CIDSystemInfo << /Registry (Adobe) /Ordering (%s) /Supplement 0 >> /DW 1000 >>" % (name.encode(), ordering.encode()),
    ]
(pathlib.Path(__file__).parent / "cjk.pdf").write_bytes(pdf(objs))
