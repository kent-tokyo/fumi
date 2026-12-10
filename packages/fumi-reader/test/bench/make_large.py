"""Generates large books (16 MiB or more) for the range-request benchmark
into test/fixtures/large/ (not committed). Images are random noise, so they
do not compress and the files stay large inside ZIP and PDF.

CJK first: a vertical Japanese EPUB with ruby (right-to-left binding), a
vertical Traditional Chinese EPUB, and a right-to-left manga CBZ; then a
PDF and a horizontal English EPUB for comparison.
"""
import os, pathlib, random, struct, zipfile, zlib

out = pathlib.Path(__file__).parents[1] / "fixtures" / "large"
out.mkdir(parents=True, exist_ok=True)
rng = random.Random(1)

def noise_png(w, h):
    """A grey-scale PNG of random pixels (stored, so it stays w * h bytes)."""
    raw = b"".join(b"\x00" + rng.randbytes(w) for _ in range(h))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 0)) + chunk(b"IEND", b"")

JA = "<ruby>吾輩<rt>わがはい</rt></ruby>は猫である。名前はまだ無い。どこで生れたかとんと<ruby>見当<rt>けんとう</rt></ruby>がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。"
ZH = "<ruby>話說<rt>ㄏㄨㄚˋ ㄕㄨㄛ</rt></ruby>天下大勢，分久必合，合久必分。周末七國分爭，并入於秦。及秦滅之後，楚、漢分爭，又并入於漢。"
EN = "It was the best of times, it was the worst of times, it was the age of wisdom, it was the age of foolishness. "

def epub(name, *, title, lang, para, vertical, chapters, images, image_size):
    rtl = ' page-progression-direction="rtl"' if vertical else ""
    css = ("html { writing-mode: vertical-rl; -epub-writing-mode: vertical-rl; }" if vertical else "") + " body { line-height: 1.8; } img { max-width: 100%; max-height: 100%; }"
    items = "".join(f'<item id="c{i}" href="text/c{i:03}.xhtml" media-type="application/xhtml+xml"/>' for i in range(chapters))
    items += "".join(f'<item id="i{i}" href="image/i{i:03}.png" media-type="image/png"/>' for i in range(images))
    spine = "".join(f'<itemref idref="c{i}"/>' for i in range(chapters))
    opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="{lang}">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="uid">urn:fumi:bench:{name}</dc:identifier><dc:title>{title}</dc:title><dc:creator>fumi</dc:creator><dc:language>{lang}</dc:language></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="css" href="style/book.css" media-type="text/css"/>{items}</manifest>
<spine{rtl}>{spine}</spine></package>"""
    toc = "".join(f'<li><a href="text/c{i:03}.xhtml">{i + 1}</a></li>' for i in range(chapters))
    nav = f'<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>nav</title></head><body><nav epub:type="toc"><ol>{toc}</ol></nav></body></html>'
    per = max(1, chapters // max(1, images))
    with zipfile.ZipFile(out / name, "w") as z:
        z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>', compress_type=zipfile.ZIP_DEFLATED)
        z.writestr("OEBPS/book.opf", opf, compress_type=zipfile.ZIP_DEFLATED)
        z.writestr("OEBPS/nav.xhtml", nav, compress_type=zipfile.ZIP_DEFLATED)
        z.writestr("OEBPS/style/book.css", css, compress_type=zipfile.ZIP_DEFLATED)
        for i in range(chapters):
            img = f'<p><img src="../image/i{i // per:03}.png" alt=""/></p>' if i % per == 0 and i // per < images else ""
            body = f"<h1>{i + 1}</h1>" + ("<p>" + para * 12 + "</p>\n") * 40 + img
            z.writestr(f"OEBPS/text/c{i:03}.xhtml", f'<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xml:lang="{lang}"><head><title>{i + 1}</title><link rel="stylesheet" type="text/css" href="../style/book.css"/></head><body>{body}</body></html>', compress_type=zipfile.ZIP_DEFLATED)
        for i in range(images):
            z.writestr(f"OEBPS/image/i{i:03}.png", noise_png(*image_size), compress_type=zipfile.ZIP_STORED)

def cbz(name, pages, size):
    with zipfile.ZipFile(out / name, "w", zipfile.ZIP_STORED) as z:
        z.writestr("ComicInfo.xml", '<?xml version="1.0"?><ComicInfo><Title>Bench manga</Title><LanguageISO>ja</LanguageISO><Manga>YesAndRightToLeft</Manga></ComicInfo>')
        for i in range(pages):
            z.writestr(f"manga/{i + 1:03}.png", noise_png(*size))

def pdf(name, pages, pad):
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [%s] /Count %d >>" % (b" ".join(b"%d 0 R" % (3 + 2 * i) for i in range(pages)), pages)]
    font = 3 + 2 * pages
    for i in range(pages):
        objects.append(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 595] /Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R >>" % (font, 4 + 2 * i))
        body = b"BT /F1 18 Tf 40 520 Td (Bench page %d) Tj ET\n%%" % (i + 1) + rng.randbytes(pad).replace(b"\n", b" ").replace(b"\r", b" ")
        objects.append(b"<< /Length %d >>\nstream\n" % len(body) + body + b"\nendstream")
    objects.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    data = b"%PDF-1.7\n"
    offsets = []
    for i, o in enumerate(objects, 1):
        offsets.append(len(data))
        data += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    xref = len(data)
    data += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1) + b"".join(b"%010d 00000 n \n" % o for o in offsets)
    data += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, xref)
    (out / name).write_bytes(data)

epub("vertical-ja.epub", title="大容量縦書きテスト", lang="ja", para=JA, vertical=True, chapters=120, images=40, image_size=(800, 600))
epub("vertical-zh-hant.epub", title="大型直排測試", lang="zh-Hant", para=ZH, vertical=True, chapters=120, images=40, image_size=(800, 600))
cbz("manga-rtl.cbz", pages=40, size=(720, 1024))
pdf("pages.pdf", pages=200, pad=100_000)
epub("horizontal-en.epub", title="Large horizontal test", lang="en", para=EN, vertical=False, chapters=120, images=40, image_size=(800, 600))
for f in sorted(out.iterdir()):
    print(f"{f.name}: {f.stat().st_size / 2**20:.1f} MiB")
