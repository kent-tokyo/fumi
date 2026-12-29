"""Generates small test books into test/fixtures/ (not committed)."""
import pathlib, shutil, zipfile, struct, zlib

out = pathlib.Path(__file__).parent / "fixtures"
out.mkdir(exist_ok=True)

def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")

para = "　｜吾輩《わがはい》は猫である。名前はまだ無い。どこで生れたかとんと見当《けんとう》［＃「見当」に傍点］がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。\n"
aozora = "吾輩は猫である\n夏目漱石\n\n［＃３字下げ］一［＃「一」は大見出し］\n\n" + para * 40 + "［＃改ページ］\n［＃３字下げ］二［＃「二」は大見出し］\n" + para * 10 + "［＃挿絵（fig01.png）入る］\n\n底本：テスト\n"
(out / "neko-sjis.txt").write_bytes(aozora.replace("\n", "\r\n").encode("shift_jis"))
# The same in UTF-16 without a byte order mark.
(out / "neko-utf16le.txt").write_bytes(aozora.replace("\n", "\r\n").encode("utf-16-le"))
# 外字 by position, and an accented letter.
(out / "gaiji.txt").write_text("外字の本\n作者\n\n※［＃「てへん＋劣」、第3水準1-84-77］と〔Cafe'〕。\n", encoding="utf-8")
with zipfile.ZipFile(out / "neko_ruby.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("neko/neko.txt", aozora.encode("shift_jis"))
    z.writestr("neko/fig01.png", png(40, 30, (200, 60, 60)))

opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="ja">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>縦書きテスト</dc:title><dc:creator>fumi</dc:creator><dc:language>ja</dc:language><dc:identifier id="uid">urn:uuid:fumi-test</dc:identifier></metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="css" href="style/book.css" media-type="text/css"/>
<item id="img" href="image/red.png" media-type="image/png"/>
<item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine page-progression-direction="rtl"><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"""
nav = """<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>nav</title></head><body>
<nav epub:type="toc"><ol><li><a href="text/ch1.xhtml">第一章</a></li><li><a href="text/ch2.xhtml#s2">第二章</a></li></ol></nav></body></html>"""
body = "<p>" + "<ruby>吾輩<rt>わがはい</rt></ruby>は猫である。名前はまだ無い。" * 6 + "</p>\n"
def ch(title, extra=""):
    return f"""<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xml:lang="ja"><head><title>{title}</title><link rel="stylesheet" type="text/css" href="../style/book.css"/></head><body><h1 id="s2">{title}</h1>{body * 30}{extra}<p id="end">終わり<a href="ch2.xhtml#s2">次へ</a></p></body></html>"""
css = "html { writing-mode: vertical-rl; } body { font-family: serif; line-height: 1.75; } .fig { background: url(../image/red.png); width: 2em; height: 2em; }"
with zipfile.ZipFile(out / "vertical.epub", "w") as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>', compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/book.opf", opf, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/nav.xhtml", nav, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/style/book.css", css, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/image/red.png", png(20, 20, (220, 0, 0)))
    z.writestr("OEBPS/text/ch1.xhtml", ch("第一章", '<p><img src="../image/red.png" alt="red"/><span class="fig"></span></p>'), compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/text/ch2.xhtml", ch("第二章"), compress_type=zipfile.ZIP_DEFLATED)

h_opf = opf.replace('page-progression-direction="rtl"', "").replace("縦書きテスト", "Horizontal test").replace(">ja<", ">en<")
with zipfile.ZipFile(out / "horizontal.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", h_opf)
    z.writestr("OEBPS/nav.xhtml", nav)
    z.writestr("OEBPS/style/book.css", "body { font-family: serif; }")
    z.writestr("OEBPS/image/red.png", png(20, 20, (220, 0, 0)))
    eng = "<p>" + "The quick brown fox jumps over the lazy dog. " * 20 + "</p>\n"
    for n in ("ch1", "ch2"):
        z.writestr(f"OEBPS/text/{n}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{n}</title></head><body><h1 id="s2">{n}</h1>{eng * 20}</body></html>')
print("fixtures written to", out)

# Comic: right-to-left manga CBZ with a cover, a landscape two-page scan and
# naturally numbered pages (p2 before p10).
info = """<?xml version="1.0"?>
<ComicInfo><Series>Neko</Series><Number>1</Number><Writer>fumi</Writer>
<LanguageISO>ja</LanguageISO><Manga>YesAndRightToLeft</Manga></ComicInfo>"""
with zipfile.ZipFile(out / "manga.cbz", "w", zipfile.ZIP_STORED) as z:
    z.writestr("ComicInfo.xml", info)
    for i in range(1, 11):
        wide = i == 6
        z.writestr(f"neko/p{i}.png", png(600 if wide else 300, 450, (20 * i, 100, 255 - 20 * i)))
    z.writestr("neko/.DS_Store", b"junk")

# Fixed-layout EPUB: right-to-left, explicit page-spread properties.
pages = [("left", 1), ("right", 2), ("left", 3), ("right", 4), ("left", 5)]
fxl_items = "".join(
    f'<item id="p{n}" href="p{n}.xhtml" media-type="application/xhtml+xml"/><item id="i{n}" href="i{n}.png" media-type="image/png"/>'
    for _, n in pages
)
fxl_spine = "".join(f'<itemref idref="p{n}" properties="page-spread-{side}"/>' for side, n in pages)
fxl_opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id" prefix="rendition: http://www.idpf.org/vocab/rendition/#">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">fxl</dc:identifier><dc:title>固定レイアウト</dc:title><dc:language>ja</dc:language>
<meta property="rendition:layout">pre-paginated</meta><meta property="rendition:spread">landscape</meta></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{fxl_items}</manifest>
<spine page-progression-direction="rtl">{fxl_spine}</spine></package>"""
fxl_nav = '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="p3.xhtml">Three</a></li></ol></nav></body></html>'
with zipfile.ZipFile(out / "fxl.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="item/book.opf"/></rootfiles></container>')
    z.writestr("item/book.opf", fxl_opf)
    z.writestr("item/nav.xhtml", fxl_nav)
    for _, n in pages:
        z.writestr(f"item/i{n}.png", png(60, 80, (40 * n, 200, 40)))
        z.writestr(f"item/p{n}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><head><meta name="viewport" content="width=600, height=800"/><style>body{{margin:0}} img{{width:600px;height:800px}}</style></head><body><img src="i{n}.png" alt="page {n}"/></body></html>')

# Footnotes: EPUB 3 noterefs (to an aside in the same file and to an endnotes
# file), and an EPUB 2-style superscript link without epub:type.
notes_opf = opf.replace('page-progression-direction="rtl"', "").replace("縦書きテスト", "Notes").replace(
    '<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>',
    '<item id="c2" href="text/notes.xhtml" media-type="application/xhtml+xml"/>')
filler = "<p>" + "Filler text for the page. " * 30 + "</p>"
note_ch = f'''<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>c1</title></head><body>
<p>A claim<a epub:type="noteref" href="#n1" id="r1">1</a> and another<a epub:type="noteref" href="notes.xhtml#n2">2</a> and an old one<sup><a href="notes.xhtml#n3" id="r3">*3</a></sup> and <a href="notes.xhtml#top">a plain link</a>.</p>
{filler * 4}
<aside epub:type="footnote" id="n1"><p>The first note, with <em>emphasis</em> and <b onclick="window.__pwned=1">no handlers</b>.</p></aside>
</body></html>'''
notes_file = '''<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>notes</title></head><body>
<h1 id="top">Notes</h1><ol><li id="n2"><p>The second note, in another file.</p></li><li><p><a href="c1.xhtml#r3" id="n3">*3</a> The third note.</p></li></ol></body></html>'''
with zipfile.ZipFile(out / "notes.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", notes_opf.replace("text/ch1.xhtml", "text/c1.xhtml"))
    z.writestr("OEBPS/nav.xhtml", nav.replace("text/ch1.xhtml", "text/c1.xhtml").replace("text/ch2.xhtml#s2", "text/notes.xhtml"))
    z.writestr("OEBPS/style/book.css", "")
    z.writestr("OEBPS/image/red.png", png(20, 20, (220, 0, 0)))
    z.writestr("OEBPS/text/c1.xhtml", note_ch)
    z.writestr("OEBPS/text/notes.xhtml", notes_file)

# A book that tries to run script: from an SVG image (which a reader can open
# in a tab of its own), a javascript: link, XSLT and a <noscript>. Each would
# set window.__pwned.
pwn = "window.__pwned='%s'"
evil_svg = f"""<?xml version="1.0"?><?xml-stylesheet type="text/xsl" href="x.xsl"?><svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" onload="{pwn % 'onload'}"><script>{pwn % 'script'}</script>
<a href=" java&#9;script:{pwn % 'link'}"><rect width="40" height="40"/></a><set attributeName="href" to="javascript:0"/><foreignObject><iframe xmlns="http://www.w3.org/1999/xhtml" src="javascript:0"/></foreignObject></svg>"""
with zipfile.ZipFile(out / "hostile.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="b.opf"/></rootfiles></container>')
    z.writestr("b.opf", '<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Hostile</dc:title><dc:language>en</dc:language></metadata><manifest><item id="c" href="c.xhtml" media-type="application/xhtml+xml"/><item id="s" href="e.svg" media-type="image/svg+xml"/><item id="h" href="e.html" media-type="text/html"/></manifest><spine><itemref idref="c"/></spine></package>')
    z.writestr("c.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>c</title></head><body><p><a id="js" href="javascript:{pwn % "anchor"}">link</a></p><img id="svg" src="e.svg" alt=""/><img id="page" src="e.html" alt=""/></body></html>')
    z.writestr("e.svg", evil_svg)
    z.writestr("e.html", f"<script>{pwn % 'html'}</script>")

# Markup written to get past the sanitizer: HTML that changes when written out
# and read again, a form control that hides the form's attributes, links the
# reader's click handling could miss, and a remote image.
mxss = ('<!DOCTYPE html><html><head><title>m</title></head><body><p>a<br>'
        f'<form><math><mtext></form><form><mglyph><style></math><img src=x onerror="{pwn % "mxss"}"></body></html>')
links = (f'<html xmlns="http://www.w3.org/1999/xhtml" xmlns:xlink="http://www.w3.org/1999/xlink"><head><title>l</title></head><body>'
         f'<form id="f" onclick="{pwn % "clobber"}"><input name="attributes"/></form>'
         '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60"><a id="svglink" xlink:href="http://book.invalid/away"><rect width="200" height="60"/></a></svg>'
         '<p><img id="remote" src="http://book.invalid/pixel.png" alt="remote"/></p></body></html>')
with zipfile.ZipFile(out / "crafted.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="b.opf"/></rootfiles></container>')
    z.writestr("b.opf", '<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Crafted</dc:title><dc:language>en</dc:language></metadata><manifest><item id="m" href="m.html" media-type="application/xhtml+xml"/><item id="l" href="l.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="m"/><itemref idref="l"/></spine></package>')
    z.writestr("m.html", mxss)
    z.writestr("l.xhtml", links)

# A small PDF (3 pages, the last landscape, with an outline).
shutil.copy(pathlib.Path(__file__).parents[3] / "crates/fumi-pdf/tests/data/sample.pdf", out / "sample.pdf")
shutil.copy(pathlib.Path(__file__).parents[3] / "crates/fumi-pdf/tests/data/box.ttf", out / "box.ttf")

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

# Two 400 x 600 pt pages: text with a web link and a link to page 2.
content = b"BT /F1 20 Tf 50 500 Td (Read the cat book) Tj ET BT /F1 20 Tf 50 400 Td (Next page) Tj ET"
(out / "links.pdf").write_bytes(pdf([
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 600] /Resources << /Font << /F1 6 0 R >> >> /Contents 5 0 R /Annots [7 0 R 8 0 R 9 0 R] >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 600] /Resources << /Font << /F1 6 0 R >> >> /Contents 5 0 R >>",
    b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream",
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    b"<< /Type /Annot /Subtype /Link /Rect [230 495 290 520] /Border [0 0 0] /A << /S /URI /URI (https://example.com/cats) >> >>",
    b"<< /Type /Annot /Subtype /Link /Rect [50 395 160 420] /Border [0 0 0] /Dest [4 0 R /Fit] >>",
    b"<< /Type /Annot /Subtype /Link /Rect [200 100 300 120] /Border [0 0 0] /A << /S /JavaScript /JS (app.alert(1)) >> >>",
]))

# Chinese, Korean and Japanese text in CID fonts the PDF does not embed.
shutil.copy(pathlib.Path(__file__).parents[3] / "crates/fumi-pdf/tests/data/cjk.pdf", out / "cjk.pdf")

# A larger PDF for reading in parts: 20 pages, each with 150 KB of content.
n = 20
font = 3 + 2 * n
objs = [b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [%s] /Count %d >>" % (b" ".join(b"%d 0 R" % (3 + 2 * i) for i in range(n)), n)]
for i in range(n):
    objs.append(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 600] /Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R >>" % (font, 4 + 2 * i))
    body = b"BT /F1 20 Tf 50 500 Td (Big page %d cat) Tj ET\n" % (i + 1) + b"%" + b"x" * 150000
    objs.append(b"<< /Length %d >>\nstream\n" % len(body) + body + b"\nendstream")
objs.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
(out / "big.pdf").write_bytes(pdf(objs))

# Larger books for reading in parts (range requests): pages padded after IEND.
with zipfile.ZipFile(out / "big.cbz", "w", zipfile.ZIP_STORED) as z:
    for i in range(1, 21):
        z.writestr(f"big/{i:02}.png", png(300, 450, (10 * i, 120, 200)) + b"\0" * 150000)
big_spine = "".join(f'<itemref idref="c{i}"/>' for i in range(1, 11))
big_items = "".join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(1, 11))
big_opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">big</dc:identifier><dc:title>Big book</dc:title><dc:language>en</dc:language></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="pic" href="pic.png" media-type="image/png"/>{big_items}</manifest><spine>{big_spine}</spine></package>"""
with zipfile.ZipFile(out / "big.epub", "w", zipfile.ZIP_STORED) as z:
    z.writestr("mimetype", "application/epub+zip")
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", big_opf)
    z.writestr("OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="c5.xhtml">Five</a></li></ol></nav></body></html>')
    z.writestr("OEBPS/pic.png", png(40, 40, (0, 160, 0)) + b"\0" * 60000)
    for i in range(1, 11):
        body = f"<h1>Chapter {i}</h1>" + ("<p>" + f"Words of chapter {i}. " * 400 + "</p>") * 8
        if i == 1:
            body += '<p><img src="pic.png" alt="pic"/></p>'
        z.writestr(f"OEBPS/c{i}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>c{i}</title></head><body>{body}</body></html>')

# CJK books for reading in parts (test/partial.mjs): a right-to-left manga
# whose pages differ in colour, and a vertical Japanese EPUB (right-to-left
# page progression) with an image in every chapter.
with zipfile.ZipFile(out / "big-rtl.cbz", "w", zipfile.ZIP_STORED) as z:
    z.writestr("ComicInfo.xml", '<?xml version="1.0"?><ComicInfo><Title>右綴じ</Title><LanguageISO>ja</LanguageISO><Manga>YesAndRightToLeft</Manga></ComicInfo>')
    for i in range(1, 25):
        z.writestr(f"manga/{i:03}.png", png(300, 450, (10 * i, 255 - 10 * i, 100)) + b"\0" * 150000)
ja_items = "".join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/><item id="p{i}" href="p{i}.png" media-type="image/png"/>' for i in range(1, 13))
ja_spine = "".join(f'<itemref idref="c{i}"/>' for i in range(1, 13))
ja_opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id" xml:lang="ja"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">big-ja</dc:identifier><dc:title>大きな縦書きの本</dc:title><dc:language>ja</dc:language></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="css" href="book.css" media-type="text/css"/>{ja_items}</manifest><spine page-progression-direction="rtl">{ja_spine}</spine></package>"""
ja_para = "<ruby>吾輩<rt>わがはい</rt></ruby>は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。"
with zipfile.ZipFile(out / "big-ja.epub", "w", zipfile.ZIP_STORED) as z:
    z.writestr("mimetype", "application/epub+zip")
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", ja_opf)
    z.writestr("OEBPS/book.css", "html { writing-mode: vertical-rl; -epub-writing-mode: vertical-rl; }")
    z.writestr("OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>' + "".join(f'<li><a href="c{i}.xhtml">第{i}章</a></li>' for i in range(1, 13)) + "</ol></nav></body></html>")
    for i in range(1, 13):
        z.writestr(f"OEBPS/p{i}.png", png(40, 40, (20 * i, 100, 0)) + b"\0" * 60000)
        body = f"<h1>第{i}章</h1>" + ("<p>" + ja_para * 60 + "</p>") * 8 + f'<p><img src="p{i}.png" alt="挿絵{i}"/></p>'
        z.writestr(f"OEBPS/c{i}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="ja"><head><title>{i}</title><link rel="stylesheet" type="text/css" href="book.css"/></head><body>{body}</body></html>')

# Narrated EPUB (Media Overlays): three sentences, each half a second of a
# 2-second WAV of silence.
import io, wave
buf = io.BytesIO()
with wave.open(buf, "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(8000)
    w.writeframes(b"\0\0" * 16000)
mo_opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">mo</dc:identifier><dc:title>Narrated</dc:title><dc:language>en</dc:language><meta property="media:duration">0:00:01.500</meta></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml" media-overlay="m1"/><item id="m1" href="c1.smil" media-type="application/smil+xml"/><item id="a1" href="audio/c1.wav" media-type="audio/wav"/></manifest>
<spine><itemref idref="c1"/></spine></package>"""
mo_smil = """<smil xmlns="http://www.w3.org/ns/SMIL" xmlns:epub="http://www.idpf.org/2007/ops" version="3.0"><body><seq epub:textref="c1.xhtml">
<par id="q1"><text src="c1.xhtml#s1"/><audio src="audio/c1.wav" clipBegin="0s" clipEnd="0.5s"/></par>
<par id="q2"><text src="c1.xhtml#s2"/><audio src="audio/c1.wav" clipBegin="0.5s" clipEnd="1s"/></par>
<par id="q3"><text src="c1.xhtml#s3"/><audio src="audio/c1.wav" clipBegin="0:00:01" clipEnd="0:00:01.500"/></par>
</seq></body></smil>"""
with zipfile.ZipFile(out / "narrated.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", mo_opf)
    z.writestr("OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="c1.xhtml">One</a></li></ol></nav></body></html>')
    z.writestr("OEBPS/c1.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>c1</title></head><body><p><span id="s1">First sentence.</span> <span id="s2">Second sentence.</span></p><p id="s3">Third sentence.</p></body></html>')
    z.writestr("OEBPS/c1.smil", mo_smil)
    z.writestr("OEBPS/audio/c1.wav", buf.getvalue())

# FictionBook 2 in windows-1251, with a cover, a note and nested sections;
# the same book zipped as .fb2.zip.
import base64
fb2_para = "<p>Мой дядя самых честных правил, когда не в шутку занемог.</p>" * 30
fb2 = f"""<?xml version="1.0" encoding="windows-1251"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
<description><title-info><author><first-name>Александр</first-name><last-name>Пушкин</last-name></author><book-title>Евгений Онегин</book-title><lang>ru</lang><coverpage><image l:href="#cover.png"/></coverpage></title-info></description>
<body><title><p>Евгений Онегин</p></title>
<section id="ch1"><title><p>Глава первая</p></title>{fb2_para}<p>Конец<a l:href="#n1" type="note">1</a>.</p>
<section id="ch1a"><title><p>Строфа II</p></title>{fb2_para}</section></section>
<section id="ch2"><title><p>Глава вторая</p></title>{fb2_para}</section>
</body>
<body name="notes"><title><p>Примечания</p></title><section id="n1"><title><p>1</p></title><p>Первое примечание к роману.</p></section></body>
<binary id="cover.png" content-type="image/png">{base64.b64encode(png(60, 90, (40, 90, 160))).decode()}</binary>
</FictionBook>"""
(out / "onegin.fb2").write_bytes(fb2.encode("cp1251"))
with zipfile.ZipFile(out / "onegin.fb2.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("onegin.fb2", fb2.encode("cp1251"))

# MOBI 6 and KF8 (AZW3) books, built record by record.
NULL = 0xFFFFFFFF
def palmdb(kind, recs):
    head = bytearray(78)
    head[:4] = b"test"
    head[60:68] = kind
    head[76:78] = struct.pack(">H", len(recs))
    at = 78 + 8 * len(recs) + 2
    table = b""
    for i, r in enumerate(recs):
        table += struct.pack(">LL", at, i * 2)
        at += len(r)
    return bytes(head) + table + b"\0\0" + b"".join(recs)

def mobi_header(text_len, version, first_res, exth, fdst=NULL, fdst_count=0, ncx=NULL, frag=NULL, skel=NULL):
    r = bytearray(16 + 0x108)
    struct.pack_into(">HxxLHH", r, 0, 1, text_len, 1, 4096)
    r[16:20] = b"MOBI"
    struct.pack_into(">LLL", r, 20, 0x108, 2, 65001)
    struct.pack_into(">L", r, 0x68, version)
    struct.pack_into(">L", r, 0x6C, first_res)
    struct.pack_into(">L", r, 0x80, 0x40)
    struct.pack_into(">LL", r, 0xC0, fdst, fdst_count)
    struct.pack_into(">LLL", r, 0xF4, ncx, frag, skel)
    e = b"".join(struct.pack(">LL", k, len(v) + 8) + v for k, v in exth)
    r += b"EXTH" + struct.pack(">LL", len(e) + 12, len(exth)) + e
    name = "Full Name".encode()
    struct.pack_into(">LL", r, 0x54, len(r), len(name))
    r += name
    return bytes(r)

def vint(v):
    b = [(v & 0x7F) | 0x80]
    v >>= 7
    while v:
        b.insert(0, v & 0x7F)
        v >>= 7
    return bytes(b)

def indx(tagx, entries, cncx=None):
    head = bytearray(0xC0)
    head[:4] = b"INDX"
    struct.pack_into(">L", head, 4, 0xC0)
    struct.pack_into(">L", head, 24, 1)
    struct.pack_into(">L", head, 52, 1 if cncx else 0)
    head += b"TAGX" + struct.pack(">LL", 12 + 4 * len(tagx), 1) + b"".join(bytes(t) for t in tagx)
    rec = bytearray(0xC0)
    rec[:4] = b"INDX"
    offs = []
    for name, body in entries:
        offs.append(len(rec))
        rec += bytes([len(name)]) + name + body
    struct.pack_into(">LL", rec, 20, len(rec), len(entries))
    rec += b"IDXT" + b"".join(struct.pack(">H", o) for o in offs)
    out = [bytes(head), bytes(rec)]
    if cncx:
        out.append(cncx)
    return out

def cncx_of(labels):
    data, offs = b"", []
    for l in labels:
        offs.append(len(data))
        b = l.encode()
        data += vint(len(b)) + b
    return data, offs

mobi_para = "<p>It was the best of times, it was the worst of times.</p>" * 40
tpl = ("<html><head><guide></guide></head><body><p>Contents: <a filepos=0000000000>Book the Second</a></p>"
       + mobi_para + "<mbp:pagebreak/><h2>Book the Second</h2><p>The picture: <img recindex=\"00001\"/></p>" + mobi_para + "</body></html>")
second = tpl.index("<mbp:pagebreak")
mobi_text = tpl.replace("0000000000", "%010d" % second).encode()
data, offs = cncx_of(["Book the First", "Book the Second"])
ncx = indx([[1, 1, 1, 0], [3, 1, 4, 0], [0, 0, 0, 1]], [(b"0", bytes([5]) + vint(0) + vint(offs[0])), (b"1", bytes([5]) + vint(second) + vint(offs[1]))], data)
recs = [mobi_header(len(mobi_text), 6, 2, [(100, b"Charles Dickens"), (503, b"A Tale of Two Cities"), (524, b"en"), (201, struct.pack(">L", 0))], ncx=3),
        mobi_text, png(80, 120, (160, 40, 40))] + ncx
(out / "tale.mobi").write_bytes(palmdb(b"BOOKMOBI", recs))

def part(n):
    skel = f'<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Part {n}</title><link href="kindle:flow:0001?mime=text/css" rel="stylesheet" type="text/css"/></head><body aid="{n}0"></body></html>'.encode()
    return skel, skel.index(b"</body>")
frags = [
    b'<div aid="01"><h1 aid="02">Chapter One</h1>' + b'<p class="x">Call me Ishmael. Some years ago, never mind how long precisely.</p>' * 40 + b'<p>Next: <a href="kindle:pos:fid:0001:off:0000000000">Chapter Two</a></p></div>',
    b'<div aid="11"><h1 aid="12">Chapter Two</h1><p><img src="kindle:embed:0001?mime=image/png" alt="whale"/></p>' + b'<p class="x">There now is your insular city of the Manhattoes.</p>' * 40 + b'</div>',
]
flow0 = b""
skel_entries, frag_entries = [], []
for n, fr in enumerate(frags):
    skel, ins = part(n)
    pos = len(flow0)
    flow0 += skel + fr
    skel_entries.append((b"SKEL%010d" % n, bytes([5]) + vint(1) + vint(pos) + vint(len(skel))))
    frag_entries.append((str(pos + ins).encode(), bytes([1]) + vint(pos + len(skel)) + vint(len(fr))))
css = b".x { text-indent: 1.5em; } h1 { color: rgb(30, 60, 120); }"
text = flow0 + css
fdst = b"FDST" + struct.pack(">LL", 12, 2) + struct.pack(">LLLL", 0, len(flow0), len(flow0), len(text))
data, offs = cncx_of(["Chapter One", "Chapter Two"])
ncx = indx([[3, 1, 1, 0], [6, 2, 2, 0], [0, 0, 0, 1]], [(b"0", bytes([3]) + vint(offs[0]) + vint(0) + vint(0)), (b"1", bytes([3]) + vint(offs[1]) + vint(1) + vint(0))], data)
skel_idx = indx([[1, 1, 1, 0], [6, 2, 4, 0], [0, 0, 0, 1]], skel_entries)
frag_idx = indx([[6, 2, 1, 0], [0, 0, 0, 1]], frag_entries)
# 0 header, 1 text, 2 image, 3 FDST, 4-5 SKEL, 6-7 FRAG, 8-10 NCX
recs = [mobi_header(len(text), 8, 2, [(100, b"Herman Melville"), (503, b"Moby-Dick"), (524, b"en")], fdst=3, fdst_count=2, ncx=8, frag=6, skel=4),
        text, png(60, 40, (40, 120, 160)), fdst] + skel_idx + frag_idx + ncx
(out / "moby.azw3").write_bytes(palmdb(b"BOOKMOBI", recs))

# OPDS catalogs: Atom (navigation, acquisition with paging, OpenSearch) and OPDS 2 JSON.
opds = out / "opds"
opds.mkdir(exist_ok=True)
(opds / "cover.png").write_bytes(png(48, 72, (90, 60, 140)))
A = 'xmlns="http://www.w3.org/2005/Atom" xmlns:opds="http://opds-spec.org/2010/catalog" xmlns:thr="http://purl.org/syndication/thread/1.0" xmlns:dc="http://purl.org/dc/terms/"'
NAV = "application/atom+xml;profile=opds-catalog;kind=navigation"
ACQF = "application/atom+xml;profile=opds-catalog;kind=acquisition"
(opds / "root.xml").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<feed {A}><id>urn:fumi:root</id><title>Test Library</title><updated>2026-01-01T00:00:00Z</updated>
<link rel="self" href="root.xml" type="{NAV}"/><link rel="start" href="root.xml" type="{NAV}"/>
<link rel="search" href="osd.xml" type="application/opensearchdescription+xml"/>
<entry><title>New books</title><id>urn:fumi:new</id><updated>2026-01-01T00:00:00Z</updated><content type="text">Recently added</content>
<link rel="subsection" href="new.xml" type="{ACQF}" thr:count="3"/></entry>
<entry><title>OPDS 2 shelf</title><id>urn:fumi:json</id><updated>2026-01-01T00:00:00Z</updated>
<link rel="subsection" href="feed.json" type="application/opds+json"/></entry>
</feed>""", encoding="utf-8")
def acq_entry(title, author, href, typ, summary):
    return f"""<entry><title>{title}</title><id>urn:fumi:{title}</id><updated>2026-01-01T00:00:00Z</updated><author><name>{author}</name></author>
<dc:language>en</dc:language><summary>{summary}</summary>
<link rel="http://opds-spec.org/image/thumbnail" href="cover.png" type="image/png"/>
<link rel="http://opds-spec.org/acquisition/open-access" href="{href}" type="{typ}"/></entry>"""
(opds / "new.xml").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<feed {A}><id>urn:fumi:new</id><title>New books</title><updated>2026-01-01T00:00:00Z</updated>
<link rel="next" href="page2.xml" type="{ACQF}"/>
{acq_entry("Eugene Onegin", "Alexander Pushkin", "../onegin.fb2", "application/x-fictionbook+xml", "A novel in verse.")}
<entry><title>A Tale of Two Cities</title><id>urn:fumi:tale</id><updated>2026-01-01T00:00:00Z</updated><author><name>Charles Dickens</name></author>
<link rel="http://opds-spec.org/acquisition/buy" href="https://example.invalid/buy" type="text/html"/>
<link rel="http://opds-spec.org/acquisition" href="../tale.mobi" type="application/x-mobipocket-ebook"/>
<link rel="http://opds-spec.org/acquisition" href="../horizontal.epub" type="application/epub+zip"/></entry>
</feed>""", encoding="utf-8")
(opds / "page2.xml").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<feed {A}><id>urn:fumi:new2</id><title>New books (2)</title><updated>2026-01-01T00:00:00Z</updated>
<link rel="previous" href="new.xml" type="{ACQF}"/>
{acq_entry("Neko", "Natsume Soseki", "../neko_ruby.zip", "application/zip", "")}
</feed>""", encoding="utf-8")
(opds / "osd.xml").write_text("""<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>Test</ShortName>
<Url type="text/html" template="https://example.invalid/?q={searchTerms}"/>
<Url type="application/atom+xml;profile=opds-catalog" template="search.xml?q={searchTerms}&amp;page={startPage?}"/>
</OpenSearchDescription>""", encoding="utf-8")
(opds / "search.xml").write_text(f"""<?xml version="1.0" encoding="UTF-8"?>
<feed {A}><id>urn:fumi:search</id><title>Search results</title><updated>2026-01-01T00:00:00Z</updated>
{acq_entry("Moby-Dick", "Herman Melville", "../moby.azw3", "application/x-mobi8-ebook", "Call me Ishmael.")}
</feed>""", encoding="utf-8")
import json
(opds / "feed.json").write_text(json.dumps({
    "metadata": {"title": "OPDS 2 shelf"},
    "links": [{"rel": "self", "href": "feed.json", "type": "application/opds+json"},
              {"rel": "search", "href": "search.xml{?query}", "type": "application/atom+xml", "templated": True}],
    "navigation": [{"href": "new.xml", "title": "New books", "type": ACQF}],
    "groups": [{"metadata": {"title": "Featured"}, "publications": [{
        "metadata": {"title": "縦書きテスト", "author": [{"name": "fumi"}], "language": "ja", "description": "<p>Vertical <b>EPUB</b></p>"},
        "links": [{"rel": "http://opds-spec.org/acquisition/open-access", "href": "../vertical.epub", "type": "application/epub+zip"}],
        "images": [{"href": "cover.png", "type": "image/png", "width": 48}]}]}],
}), encoding="utf-8")

# A comic with panel gutters, for panel view: page 1 has a wide panel over
# two side by side; page 2 has two stacked panels.
def paneled(w, h, boxes):
    rows = [bytearray(b"\xff" * (w * 3)) for _ in range(h)]
    for (bx, by, bw, bh, rgb) in boxes:
        for y in range(by, by + bh):
            for x in range(bx, bx + bw):
                edge = x in (bx, bx + bw - 1) or y in (by, by + bh - 1)
                rows[y][3 * x:3 * x + 3] = b"\x00\x00\x00" if edge else bytes(rgb)
    raw = b"".join(b"\x00" + bytes(r) for r in rows)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
with zipfile.ZipFile(out / "panels.cbz", "w") as z:
    z.writestr("p1.png", paneled(300, 450, [(15, 15, 270, 180, (200, 80, 80)), (15, 210, 130, 225, (80, 200, 80)), (155, 210, 130, 225, (80, 80, 200))]))
    z.writestr("p2.png", paneled(300, 450, [(15, 15, 270, 205, (220, 200, 60)), (15, 235, 270, 200, (60, 200, 220))]))
    z.writestr("ComicInfo.xml", "<ComicInfo><Title>Panels</Title><Manga>YesAndRightToLeft</Manga></ComicInfo>")

# The same with author-defined panels (fumi-panels.json): page 1 has two
# small panels over an illustration that crosses the gutter and overlaps
# them, read top right, top left, then the illustration; page 2 has no
# entry (detected); an invalid entry and an invalid panel are ignored.
with zipfile.ZipFile(out / "panels-author.cbz", "w") as z:
    z.writestr("p1.png", paneled(300, 450, [(165, 15, 120, 150, (200, 80, 80)), (15, 15, 120, 150, (80, 200, 80)), (60, 120, 225, 315, (80, 80, 200))]))
    z.writestr("p2.png", paneled(300, 450, [(15, 15, 270, 205, (220, 200, 60)), (15, 235, 270, 200, (60, 200, 220))]))
    z.writestr("ComicInfo.xml", "<ComicInfo><Title>Author panels</Title><Manga>YesAndRightToLeft</Manga></ComicInfo>")
    z.writestr("fumi-panels.json", json.dumps({"fumiPanels": 1, "pages": [
        {"path": "p1.png", "panels": [
            {"x": 0.55, "y": 0.0333, "w": 0.4, "h": 0.3333},
            {"x": 0.05, "y": 0.0333, "w": 0.4, "h": 0.3333},
            {"x": 0, "y": 0, "w": 0, "h": 1},
            {"x": 0.2, "y": 0.2667, "w": 0.75, "h": 0.7}]},
        {"page": 7, "panels": [{"x": 0, "y": 0, "w": 1, "h": 1}]},
    ]}))

# Free e-books as their sources distribute them: a Project Gutenberg plain
# text (ISO-8859-1, hard-wrapped, with the licence header and footer), the
# same zipped, a Chinese novel in GBK and one in Big5 (one paragraph per line),
# a Project Gutenberg HTML book zipped with its image, and Markdown.
para = ("It was a bright cold day in April, and the clocks were striking thirteen. "
        "Winston Smith, his chin nuzzled into his breast in an effort to escape the vile "
        "wind, slipped quickly through the glass doors of Victory Mansions, though not "
        "quickly enough to prevent a swirl of gritty dust from entering along with him. ")
def wrap(text, width=70):
    lines, line = [], ""
    for w in text.split():
        if line and len(line) + 1 + len(w) > width:
            lines.append(line)
            line = w
        else:
            line = f"{line} {w}" if line else w
    lines.append(line)
    return "\n".join(lines)
chapters = "".join(
    f"\n\n\n\nCHAPTER {n}.\n\n\n" + "\n\n".join(wrap(para * 3) for _ in range(4)) + "\n"
    for n in ("I", "II", "III"))
gutenberg = ("The Project Gutenberg eBook of Café Stories\n\nTitle: Café Stories\n\nAuthor: Émile Durand\n\n"
             "Language: English\n\n*** START OF THE PROJECT GUTENBERG EBOOK CAFÉ STORIES ***\n\n\n"
             "CAFÉ STORIES\n\nby Émile Durand\n" + chapters +
             "\n*** END OF THE PROJECT GUTENBERG EBOOK CAFÉ STORIES ***\n\nSection 1. General Terms of Use\n")
(out / "gutenberg.txt").write_bytes(gutenberg.replace("\n", "\r\n").encode("latin-1"))
# ASCII only, in UTF-16 without a byte order mark.
(out / "gutenberg-utf16le.txt").write_bytes(gutenberg.replace("É", "E").replace("é", "e").encode("utf-16-le"))
with zipfile.ZipFile(out / "gutenberg-0.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("gutenberg-0.txt", gutenberg.encode("utf-8"))
hans = "　　话说天下大势，分久必合，合久必分。周末七国分争，并入于秦。及秦灭之后，楚、汉分争，又并入于汉。这个时候，他们说了很多话。\n"
hant = "　　話說天下大勢，分久必合，合久必分。周末七國分爭，並入於秦。及秦滅之後，楚、漢分爭，又並入於漢。這個時候，他們說了很多話。\n"
def novel(title, body, heads):
    return f"{title}\n作者：羅貫中\n\n" + "".join(f"{h}\n" + body * 20 for h in heads)
(out / "sanguo-gbk.txt").write_bytes(novel("三国演义", hans, ["第一回　宴桃园豪杰三结义", "第二回　张翼德怒鞭督邮"]).encode("gbk"))
(out / "sanguo-big5.txt").write_bytes(novel("三國演義", hant, ["第一回　宴桃園豪傑三結義", "第二回　張翼德怒鞭督郵"]).encode("big5"))
pg_html = """<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" lang="en">
<head><meta charset="utf-8"/><title>The Project Gutenberg eBook of A Christmas Carol, by Charles Dickens</title>
<style>h2 { color: rgb(120, 20, 20); }</style></head>
<body>
<section class="pg-boilerplate pgheader" id="pg-header"><h2>The Project Gutenberg eBook of A Christmas Carol</h2><p>Licence header.</p></section>
<h1>A CHRISTMAS CAROL</h1>
<p class="toc"><a href="#stave2">Stave II</a></p>
<div class="chapter"><h2 id="stave1">STAVE I.</h2>""" + "<p>Marley was dead: to begin with. There is no doubt whatever about that.</p>" * 30 + """
<p><img src="images/ill.png" alt="Marley"/></p></div>
<div class="chapter"><h2 id="stave2">STAVE II.</h2>""" + "<p>When Scrooge awoke, it was so dark.</p>" * 30 + """</div>
<section class="pg-boilerplate" id="pg-footer"><p>Licence footer.</p></section>
</body></html>"""
with zipfile.ZipFile(out / "carol-h.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("46-h/46-h.htm", pg_html)
    z.writestr("46-h/images/ill.png", png(60, 40, (40, 120, 40)))
# Real-world shapes (Project Gutenberg, Wikibooks, archive.org comics).
# A Wikibooks page saved from the browser: HTML without xmlns, the wiki's
# menus and edit links around the article, MathML hidden for a script, and a
# lazy image that would never load in a paginated frame.
wiki_para = "<p>Mathematics is typeset in math mode, between dollar signs or in a display environment.</p>" * 12
wiki_page = (f"""<!DOCTYPE html>
<html class="client-nojs" lang="en" dir="ltr"><head><meta charset="UTF-8"><title>LaTeX/Mathematics - Wikibooks, open books for an open world</title>
<script>document.documentElement.className = "client-js";</script><link rel="stylesheet" href="/w/load.php?modules=site.styles">
<meta name="generator" content="MediaWiki 1.48.0-wmf.7"><link rel="canonical" href="https://en.wikibooks.org/wiki/LaTeX/Mathematics"></head>
<body class="mediawiki ltr"><a class="mw-jump-link" href="#bodyContent">Jump to content</a><nav id="mw-panel">Main menu Random book</nav>
<h1 id="firstHeading" class="firstHeading mw-first-heading"><span class="mw-page-title-main">LaTeX/Mathematics</span></h1>
<div id="mw-content-text" class="mw-body-content"><div class="mw-content-ltr mw-parser-output" lang="en" dir="ltr">
{wiki_para}
<div class="mw-heading mw-heading2"><h2 id="Symbols">Symbols</h2><span class="mw-editsection">[edit]</span></div>
<p>The sum <span class="mwe-math-mathml-a11y" style="display: none;"><math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi><mn>2</mn></msup></math></span><mjx-container>SVG</mjx-container> and a <a href="/wiki/LaTeX/Fractions">fraction</a>.</p>
<p><img src="LaTeX_Mathematics_files/lazy.png" loading="lazy" width="40" height="20" alt="lazy"></p>
{wiki_para}
<div class="mw-heading mw-heading2"><h2 id="Greek">Greek letters</h2><span class="mw-editsection">[edit]</span></div>
{wiki_para}
<table class="navbox"><tr><td>Book navigation box</td></tr></table>
</div></div><div class="printfooter">Retrieved from wikibooks</div><div id="catlinks" class="catlinks">Categories: Book:LaTeX</div>
</body></html>""")
# Saved as "Web page, complete" and zipped: the page and a folder of images.
with zipfile.ZipFile(out / "wiki-page.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("LaTeX_Mathematics.html", wiki_page)
    z.writestr("LaTeX_Mathematics_files/lazy.png", png(40, 20, (20, 20, 160)))
# Project Gutenberg's Japanese plain text (#1982 羅生門): hard-wrapped, no
# Aozora notation.
rashomon = "　或日の暮方の事である。一人の下人が、羅生門の下で雨やみを待っていた。広い門の下には、この男の外に誰もいない。"
rashomon_wrapped = "\n".join(rashomon[k:k + 40] for k in range(0, len(rashomon), 40))
(out / "rashomon-pg.txt").write_text(
    "The Project Gutenberg eBook of 羅生門\n\nTitle: 羅生門\n\nAuthor: Ryūnosuke Akutagawa\n\nLanguage: Japanese\n\n"
    "*** START OF THE PROJECT GUTENBERG EBOOK 羅生門 ***\n\n\n\n\n羅生門\n\n芥川龍之介\n\n"
    + "\n".join([rashomon_wrapped] * 30) + "\n\n*** END OF THE PROJECT GUTENBERG EBOOK 羅生門 ***\n\nSection 1. General Terms of Use\n",
    encoding="utf-8")
# Project Gutenberg's EPUB of a Chinese text (#24264 紅樓夢): the nav lists only
# the licence; chapter lines sit at the end of long wrapped paragraphs.
hlm_line = "此開卷第一回也．作者自云：因曾歷過一番夢幻之后，故將真事隱去，"
hlm_text = ('<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" lang="zh"><head><title>紅樓夢</title></head><body>'
            '<p id="id00000">第一回　甄士隱夢幻識通靈　賈雨村風塵怀閨秀</p>\n'
            '<p id="id00001">' + "\n".join([hlm_line] * 60) + '\n第二回</p>\n'
            '<p id="id00002">-----------------------------------------\n\n賈夫人仙逝揚州城　冷子興演說榮國府\n' + "\n".join([hlm_line] * 60) + '</p></body></html>')
hlm_footer = '<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>licence</title></head><body><h2 id="pg-footer-heading">THE FULL PROJECT GUTENBERG™ LICENSE</h2><p>Licence.</p></body></html>'
hlm_opf = """<?xml version="1.0" encoding="UTF-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">http://www.gutenberg.org/24264</dc:identifier><dc:title>紅樓夢</dc:title><dc:creator>Xueqin Cao</dc:creator><dc:language>zh</dc:language></metadata>
<manifest><item id="t" href="24264-0-0.txt.xhtml" media-type="application/xhtml+xml"/><item id="f" href="pg-footer.xhtml" media-type="application/xhtml+xml"/><item id="nav" href="toc.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest>
<spine><itemref idref="t"/><itemref idref="f"/></spine></package>"""
hlm_nav = '<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>toc</title></head><body><nav epub:type="toc"><ol><li><a href="pg-footer.xhtml#pg-footer-heading">THE FULL PROJECT GUTENBERG™ LICENSE</a></li></ol></nav></body></html>'
with zipfile.ZipFile(out / "hongloumeng-pg.epub", "w") as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>', compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/content.opf", hlm_opf, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/toc.xhtml", hlm_nav, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/24264-0-0.txt.xhtml", hlm_text, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr("OEBPS/pg-footer.xhtml", hlm_footer, compress_type=zipfile.ZIP_DEFLATED)
# A comic without ComicInfo.xml (archive.org's scans): titled by its file name.
with zipfile.ZipFile(out / "Restless_Gun_1045.cbz", "w", zipfile.ZIP_STORED) as z:
    for n in (1, 2):
        z.writestr(f"Four_Color_1045_{n:02}.jpg".replace(".jpg", ".png"), png(30, 40, (200, 80, 40)))
(out / "notes.md").write_text("---\ntitle: Field Notes\nauthor: A. Writer\nlang: en\n---\n\n# Spring\n\nThe *first* entry.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n# Summer\n\nThe second entry.\n", encoding="utf-8")

# Word, OpenDocument and RTF documents.
W = ('xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
     'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
     'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
     'xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"')
def wp(text, style=None):
    ppr = f'<w:pPr><w:pStyle w:val="{style}"/></w:pPr>' if style else ""
    return f'<w:p>{ppr}<w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>'
song = "I celebrate myself, and sing myself, and what I assume you shall assume. "
docx_body = (wp("Song of Myself", "Heading1") + wp(song * 6) * 8
             + '<w:p><w:r><w:t>A note</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:t>.</w:t></w:r></w:p>'
             + '<w:p><w:r><w:drawing><wp:inline><wp:docPr id="1" name="p" descr="Grass"/><a:graphic><a:graphicData><a:blip r:embed="rId9"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>'
             + wp("Children of Adam", "Heading1") + wp(song * 6) * 8)
with zipfile.ZipFile(out / "leaves.docx", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>')
    z.writestr("_rels/.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
    z.writestr("word/document.xml", f'<?xml version="1.0" encoding="UTF-8"?><w:document {W}><w:body>{docx_body}<w:sectPr/></w:body></w:document>')
    z.writestr("word/styles.xml", f'<w:styles {W}><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style></w:styles>')
    z.writestr("word/_rels/document.xml.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/grass.png"/></Relationships>')
    z.writestr("word/footnotes.xml", f'<w:footnotes {W}><w:footnote w:id="1"><w:p><w:r><w:t>Leaves of grass.</w:t></w:r></w:p></w:footnote></w:footnotes>')
    z.writestr("word/media/grass.png", png(40, 40, (60, 160, 60)))
    z.writestr("docProps/core.xml", '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Leaves of Grass</dc:title><dc:creator>Walt Whitman</dc:creator></cp:coreProperties>')
def tc(text, props=""):
    return f'<w:tc><w:tcPr>{props}</w:tcPr>{wp(text)}</w:tc>'
sds_body = (wp("3. 組成及び成分情報", "Heading1")
            + "<w:tbl><w:tr>" + tc("成分名") + tc("CAS番号") + tc("濃度") + "</w:tr>"
            + "<w:tr>" + tc("エタノール") + tc("64-17-5") + tc("60%") + "</w:tr>"
            + "<w:tr>" + tc("水") + tc("7732-18-5") + tc("40%") + "</w:tr></w:tbl>"
            + wp("以上"))
with zipfile.ZipFile(out / "sds.docx", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>')
    z.writestr("_rels/.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
    z.writestr("word/document.xml", f'<?xml version="1.0" encoding="UTF-8"?><w:document {W}><w:body>{sds_body}<w:sectPr/></w:body></w:document>')
    z.writestr("word/styles.xml", f'<w:styles {W}><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style></w:styles>')
# Cells that span, ruby, and pictures from outside.
(out / "cells.html").write_text('<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>cells</title></head><body>'
    '<p><ruby>硫酸<rp>（</rp><rt>りゅうさん</rt><rp>）</rp></ruby>を含む<br>二行目</p><img src="http://book.invalid/blocks.png">'
    '<table><tr><th rowspan="2">甲</th><th colspan="2">乙</th></tr><tr><td>丙</td><td>丁</td></tr></table></body></html>', encoding="utf-8")

odt_para = "<text:p>道可道，非常道；名可名，非常名。無名天地之始，有名萬物之母。這個們說國來時。</text:p>" * 10
odt_content = f"""<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0">
<office:body><office:text><text:h text:outline-level="1">第一章</text:h>{odt_para}<text:h text:outline-level="1">第二章</text:h>{odt_para}</office:text></office:body></office:document-content>"""
with zipfile.ZipFile(out / "daodejing.odt", "w") as z:
    z.writestr("mimetype", "application/vnd.oasis.opendocument.text")
    z.writestr("content.xml", odt_content)
    z.writestr("styles.xml", '<office:document-styles xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"><office:automatic-styles><style:page-layout style:name="pm1"><style:page-layout-properties style:writing-mode="tb-rl"/></style:page-layout></office:automatic-styles></office:document-styles>')
    z.writestr("meta.xml", '<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0"><office:meta><dc:title>道德經</dc:title><meta:initial-creator>老子</meta:initial-creator></office:meta></office:document-meta>')
gbk_hex = "".join(f"\\'{b:02x}" for b in "话说天下大势，分久必合，合久必分。".encode("gbk"))
rtf = ("{\\rtf1\\ansi\\ansicpg936\\deff0{\\fonttbl{\\f0\\fnil\\fcharset134 SimSun;}}"
       "{\\stylesheet{\\s1 heading 1;}}{\\info{\\title Sanguo}{\\author Luo}}\n"
       "{\\pard\\s1 " + "".join(f"\\'{b:02x}" for b in "第一回".encode("gbk")) + "\\par}\n"
       + ("\\pard " + gbk_hex + " \\b bold\\b0\\par\n") * 20 + "}")
(out / "sanguo.rtf").write_bytes(rtf.encode("ascii"))

# Older formats: PalmDOC, TCR, UMD and CHM (uncompressed section only; the
# LZX path is covered by the Rust tests).
expectations = "CHAPTER I\n\n" + ("My father's family name being Pirrip, and my Christian name Philip,\n"
                "my infant tongue could make of both names nothing longer or more explicit\n"
                "than Pip. So, I called myself Pip, and came to be called Pip. Caf\xe9.\n\n") * 6
expectations += "CHAPTER II\n\n" + ("My sister, Mrs. Joe Gargery, was more than twenty years older than I,\n"
                 "and had established a great reputation with herself and the neighbours\n"
                 "because she had brought me up by hand.\n\n") * 6
pd_text = expectations.encode("cp1252")
pd_head = struct.pack(">HHLHHL", 1, 0, len(pd_text), 1, 4096, 0)
pd = bytearray(palmdb(b"TEXtREAd", [pd_head, pd_text]))
pd[:32] = b"Great Expectations".ljust(32, b"\0")
(out / "expectations.pdb").write_bytes(bytes(pd))

tcr_dict = [bytes([i]) for i in range(256)]
tcr_dict[0x80] = b"the "
tcr_body = ("THE FOX AND \x80GRAPES\n\nA hungry fox saw some grapes hanging from \x80vine.\n" * 8).encode("latin-1")
(out / "fables.tcr").write_bytes(b"!!8-Bit!!" + b"".join(bytes([len(d)]) + d for d in tcr_dict) + tcr_body)

def u16(s):
    return s.encode("utf-16-le")
def umd_chunk(cid, data):
    return b"#" + struct.pack("<HBB", cid, 0, 5 + len(data)) + data
def umd_block(check, data):
    return b"$" + struct.pack("<LL", check, 9 + len(data)) + data
umd_chapters = [("第一回", "话说天下大势，分久必合，合久必分。" * 20), ("第二回", "且说董卓字仲颖，陇西临洮人也。" * 20)]
umd_text, umd_offsets = "", []
for t, body in umd_chapters:
    umd_offsets.append(len(u16(umd_text)))
    umd_text += t + " 　　" + body + " "
umd_raw = u16(umd_text)
umd_titles = b"".join(bytes([len(u16(t))]) + u16(t) for t, _ in umd_chapters)
umd = (bytes([0x89, 0x9B, 0x9A, 0xDE]) + umd_chunk(1, b"\x01\0\0") + umd_chunk(2, u16("三国演义"))
       + umd_chunk(3, u16("罗贯中")) + umd_chunk(0x0B, struct.pack("<L", len(umd_raw)))
       + umd_chunk(0x83, struct.pack("<L", 0x3001)) + umd_block(0x3001, b"".join(struct.pack("<L", o) for o in umd_offsets))
       + umd_chunk(0x84, struct.pack("<L", 0x3002)) + umd_block(0x3002, umd_titles)
       + umd_block(0x2001, zlib.compress(umd_raw))
       + umd_chunk(0x81, struct.pack("<L", 0x3003)) + umd_block(0x3003, struct.pack("<L", 0x2001)))
umd += umd_chunk(0x0C, struct.pack("<L", len(umd) + 9))
(out / "sanguo.umd").write_bytes(umd)

def encint(v):
    groups = [v & 0x7F]
    v >>= 7
    while v:
        groups.append((v & 0x7F) | 0x80)
        v >>= 7
    return bytes(reversed(groups))
def chm_file(files, lcid):
    section0, listing = b"", b""
    for name, data in files:
        n = name.encode()
        listing += encint(len(n)) + n + encint(0) + encint(len(section0)) + encint(len(data))
        section0 += data
    chunk = 0x1000
    pmgl = (b"PMGL" + struct.pack("<LLll", chunk - 0x14 - len(listing), 0, -1, -1) + listing).ljust(chunk, b"\0")
    itsp = (b"ITSP" + struct.pack("<LLLLLLlLLlL", 1, 0x54, 0x0A, chunk, 2, 1, -1, 0, 0, -1, 1)).ljust(0x54, b"\0")
    dir_len = len(itsp) + len(pmgl)
    itsf = (b"ITSF" + struct.pack("<LLLLL", 3, 0x60, 1, 0, lcid)).ljust(0x38, b"\0")
    itsf += struct.pack("<QQQQQ", 0x60, 0, 0x60, dir_len, 0x60 + dir_len)
    return itsf + itsp + pmgl + section0
def chm_system(entries):
    out_ = struct.pack("<L", 3)
    for code, data in entries:
        data += b"\0"
        out_ += struct.pack("<HH", code, len(data)) + data
    return out_
chm_page = lambda title, body: (
    "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=gb2312\">"
    f"<title>{title}</title><link rel=\"stylesheet\" href=\"style.css\"></head><body><h1>{title}</h1>{body}</body></html>").encode("gbk")
chm_hhc = """<html><body><ul>
<li><object type="text/sitemap"><param name="Name" value="第一章"><param name="Local" value="html/one.htm"></object>
<li><object type="text/sitemap"><param name="Name" value="第二章"><param name="Local" value="html/two.htm"></object>
</ul></body></html>""".encode("gbk")
(out / "guide.chm").write_bytes(chm_file([
    ("/#SYSTEM", chm_system([(0, b"toc.hhc"), (2, b"html/one.htm"), (3, "帮助手册".encode("gbk"))])),
    ("/toc.hhc", chm_hhc),
    ("/html/one.htm", chm_page("第一章", "<p>这是第一章的内容。</p><p><img src=\"pic.png\" alt=\"图\"></p>" * 10)),
    ("/html/two.htm", chm_page("第二章", "<p>这是第二章的内容。</p>" * 10)),
    ("/html/style.css", b"h1 { color: rgb(200, 0, 0); }"),
    ("/html/pic.png", png(30, 30, (200, 60, 60))),
], 0x0804))

# W3C EPUB Reading Systems tests (https://w3c.github.io/epub-tests/), rebuilt
# small and self-checking, each named after the test it follows. CJK first:
# vertical writing with the prefixed -epub- properties, tate-chu-yoko,
# emphasis dots, ruby, right-to-left progression, fixed-layout spreads.
import hashlib
w3c = out / "w3c"
w3c.mkdir(exist_ok=True)
CONTAINER = '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="EPUB/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>'

def w3c_epub(name, files, metadata="", spine="", items="", spine_attrs="", lang="en", uid="urn:uuid:fumi-w3c", title=None, extra_root=()):
    opf = f"""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" prefix="rendition: http://www.idpf.org/vocab/rendition/#">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="uid">{uid}</dc:identifier><dc:title>{title or name}</dc:title><dc:language>{lang}</dc:language><meta property="dcterms:modified">2026-12-01T00:00:00Z</meta>{metadata}</metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{items}</manifest>
<spine{spine_attrs}>{spine}</spine></package>"""
    with zipfile.ZipFile(w3c / f"{name}.epub", "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        z.writestr("META-INF/container.xml", CONTAINER)
        for path, data in extra_root:
            z.writestr(path, data)
        z.writestr("EPUB/package.opf", opf)
        for path, data in files.items():
            z.writestr(f"EPUB/{path}", data)

def xhtml(body, head="", lang="en"):
    return f'<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="{lang}" lang="{lang}"><head><title>t</title>{head}</head><body>{body}</body></html>'

def nav_doc(links, lang="en"):
    lis = "".join(f'<li><a href="{h}">{t}</a></li>' for h, t in links)
    return xhtml(f'<nav epub:type="toc" id="toc"><h1>Contents</h1><ol>{lis}</ol></nav>', lang=lang)

def reflowable(name, chapters, nav_links, **kw):
    items = "".join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(len(chapters)))
    spine = "".join(f'<itemref idref="c{i}"/>' for i in range(len(chapters)))
    files = {"nav.xhtml": nav_doc(nav_links, kw.get("lang", "en"))}
    for i, c in enumerate(chapters):
        files[f"c{i}.xhtml"] = c
    extra_items = kw.pop("items", "")
    extra_files = kw.pop("files", {})
    files.update(extra_files)
    w3c_epub(name, files, items=items + extra_items, spine=spine + kw.pop("spine", ""), **kw)

# ocf-font_obfuscation(-bis), and the Adobe algorithm: the font is shown only
# after de-obfuscation with the right identifier.
font = (pathlib.Path(__file__).parents[3] / "crates/fumi-pdf/tests/data/box.ttf").read_bytes()
def obfuscate(data, identifier, adobe=False):
    if adobe:
        key = bytes.fromhex(identifier.replace("urn:uuid:", "").replace("-", ""))
        n = 1024
    else:
        key = hashlib.sha1("".join(identifier.split()).encode()).digest()
        n = 1040
    return bytes(b ^ key[i % len(key)] if i < n else b for i, b in enumerate(data))
FONT_CSS = '@font-face { font-family: "Obf"; src: url(fonts/box.ttf); } .obf { font-family: "Obf", monospace; font-size: 40px; }'
def font_book(name, key_id, uid, algorithm="http://www.idpf.org/2008/embedding", adobe=False):
    enc = f'<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#"><enc:EncryptedData><enc:EncryptionMethod Algorithm="{algorithm}"/><enc:CipherData><enc:CipherReference URI="EPUB/fonts/box.ttf"/></enc:CipherData></enc:EncryptedData></encryption>'
    reflowable(
        name,
        [xhtml('<p class="obf" id="t">ABC</p>', f"<style>{FONT_CSS}</style>")],
        [("c0.xhtml", "Start")],
        uid=uid,
        items='<item id="font" href="fonts/box.ttf" media-type="font/ttf"/>',
        files={"fonts/box.ttf": obfuscate(font, key_id, adobe)},
        extra_root=[("META-INF/encryption.xml", enc)],
    )
uid = "urn:uuid:a3e5b4c2-1f0d-4e8b-9a7c-6d5e4f3a2b1c"
font_book("ocf-font_obfuscation", f"  {uid}\n", f"  {uid}\n")
font_book("ocf-font_obfuscation-bis", "urn:uuid:00000000-0000-0000-0000-000000000000", uid)
font_book("ocf-font_obfuscation-adobe", uid, uid, "http://ns.adobe.com/pdf/enc#RC", adobe=True)

# css-epub-writing-mode, -text-combine-horizontal, -text-emphasis,
# -text-orientation, ruby, and nav-activation in vertical text: a Japanese
# book styled only with the prefixed properties, no page-progression-direction
# but primary-writing-mode, and a TOC entry pointing deep into a chapter.
ja_para = "<p>" + "<ruby>吾輩<rt>わがはい</rt></ruby>は猫である。名前はまだ無い。" * 8 + "</p>\n"
ja_css = """html { -epub-writing-mode: vertical-rl; }
.tcy { -epub-text-combine: horizontal; }
.boten { -epub-text-emphasis-style: filled sesame; -epub-text-emphasis-color: #c00; }
.upright { -epub-text-orientation: upright; }
p { -epub-line-break: strict; -epub-word-break: normal; }"""
ja_ch = xhtml(
    '<h1 id="top">第一章</h1><p id="first">平成<span class="tcy" id="tcy">28</span>年、<span class="boten" id="boten">吾輩</span>は<span class="upright" id="upright">ABC</span>を見た。<span style="-epub-text-combine: horizontal" id="tcy-inline">12</span>月。</p>'
    + ja_para * 30 + '<h2 id="deep">第二節</h2>' + ja_para * 10,
    '<link rel="stylesheet" type="text/css" href="style.css"/>', lang="ja")
reflowable(
    "css-epub-vertical-ja",
    [ja_ch, xhtml("<h1 id='c2'>第二章</h1>" + ja_para * 3, '<link rel="stylesheet" type="text/css" href="style.css"/>', lang="ja")],
    [("c0.xhtml", "第一章"), ("c0.xhtml#deep", "第二節"), ("c1.xhtml#c2", "第二章")],
    lang="ja",
    title="縦書き",
    metadata='<meta name="primary-writing-mode" content="vertical-rl"/>',
    items='<item id="css" href="style.css" media-type="text/css"/>',
    files={"style.css": ja_css},
)
# The same in Traditional Chinese with -webkit- prefixes, as many Taiwanese
# and Hong Kong EPUBs are made.
zh_para = "<p>" + "天地玄黃，宇宙洪荒。日月盈昃，辰宿列張。" * 8 + "</p>\n"
zh_css = "html { -webkit-writing-mode: vertical-rl; } .tcy { -webkit-text-combine: horizontal; } .boten { -webkit-text-emphasis-style: dot; }"
reflowable(
    "css-webkit-vertical-zh",
    [xhtml('<h1>第一回</h1><p>民國<span class="tcy" id="tcy">99</span>年，<span class="boten" id="boten">天地</span>。</p>' + zh_para * 20,
           '<link rel="stylesheet" type="text/css" href="style.css"/>', lang="zh-Hant")],
    [("c0.xhtml", "第一回")],
    lang="zh-Hant",
    title="直排",
    metadata='<meta name="primary-writing-mode" content="vertical-rl"/>',
    items='<item id="css" href="style.css" media-type="text/css"/>',
    files={"style.css": zh_css},
)

# pkg-spine-progression-default (right-to-left language, no direction) and
# pkg-spine-progression_ltr / _rtl.
ar = xhtml("<p>" + "مرحبا بالعالم. " * 50 + "</p>", lang="ar")
reflowable("pkg-spine-progression-default", [ar], [("c0.xhtml", "ب")], lang="ar")
reflowable("pkg-spine-progression_ltr", [ar], [("c0.xhtml", "ب")], lang="ar", spine_attrs=' page-progression-direction="ltr"')
reflowable("pkg-spine-progression_rtl", [xhtml("<p>abc</p>")], [("c0.xhtml", "a")], spine_attrs=' page-progression-direction="rtl"')

# Fixed layout: lay-fxl-spread-none / -both / -landscape, fxl-page-spread-center.
def fxl_book(name, spread, props=("", "page-spread-right", "page-spread-left", "page-spread-right", "page-spread-left"), ppd="rtl"):
    items = "".join(f'<item id="p{n}" href="p{n}.xhtml" media-type="application/xhtml+xml"/>' for n in range(len(props)))
    spine = "".join(f'<itemref idref="p{n}"{f" properties={chr(34)}{p}{chr(34)}" if p else ""}/>' for n, p in enumerate(props))
    files = {"nav.xhtml": nav_doc([("p2.xhtml", "Three")], "ja")}
    for n in range(len(props)):
        files[f"p{n}.xhtml"] = f'<html xmlns="http://www.w3.org/1999/xhtml"><head><meta name="viewport" content="width=600, height=800"/><style>html,body{{margin:0;width:600px;height:800px;background:hsl({n * 60},70%,60%)}}</style></head><body><p style="font-size:200px;margin:0">{n}</p></body></html>'
    meta = '<meta property="rendition:layout">pre-paginated</meta>' + (f'<meta property="rendition:spread">{spread}</meta>' if spread else "")
    w3c_epub(name, files, metadata=meta, items=items, spine=spine, spine_attrs=f' page-progression-direction="{ppd}"', lang="ja")
fxl_book("lay-fxl-spread-none", "none")
fxl_book("lay-fxl-spread-both", "both")
fxl_book("lay-fxl-spread-landscape", "landscape")
fxl_book("lay-fxl-spread-default", None)
fxl_book("fxl-page-spread-center", "landscape", ("", "page-spread-right", "rendition:page-spread-center", "page-spread-right", "page-spread-left"))

# nav-spine_in-spine: the navigation document is also in the reading order.
w3c_epub(
    "nav-spine_in-spine",
    {"nav.xhtml": nav_doc([("c0.xhtml", "One")]), "c0.xhtml": xhtml("<h1>One</h1><p>Text.</p>")},
    items='<item id="c0" href="c0.xhtml" media-type="application/xhtml+xml"/>',
    spine='<itemref idref="nav"/><itemref idref="c0"/>',
)
print("W3C-style test books written to", w3c)

# EPUBs behind other bytes (a download wrapper's text, another ZIP) and a
# damaged one, for format detection. CJK first: Japanese and Chinese,
# vertical and right to left.
zh_opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">zh-vertical</dc:identifier><dc:title>紅樓夢</dc:title><dc:creator>曹雪芹</dc:creator><dc:language>zh-Hant</dc:language></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="c2.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine page-progression-direction="rtl"><itemref idref="c1"/><itemref idref="c2"/></spine></package>"""
zh_body = "<p>" + "滿紙荒唐言，一把辛酸淚。都云作者癡，誰解其中味？" * 20 + "</p>\n"
with zipfile.ZipFile(out / "zh-vertical.epub", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
    z.writestr("OEBPS/book.opf", zh_opf)
    z.writestr("OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="c1.xhtml">第一回</a></li><li><a href="c2.xhtml">第二回</a></li></ol></nav></body></html>')
    for n, title in (("c1", "第一回"), ("c2", "第二回")):
        z.writestr(f"OEBPS/{n}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="zh-Hant"><head><title>{title}</title><style>html {{ writing-mode: vertical-rl; }}</style></head><body><h1>{title}</h1>{zh_body * 10}</body></html>')

other_zip = io.BytesIO()
with zipfile.ZipFile(other_zip, "w") as z:
    z.writestr("readme.txt", "not the book")
prefixes = {
    "text": "Downloaded from an example library. 下載自範例書庫。\n".encode(),
    "zip": other_zip.getvalue(),
}
for book in ("vertical", "zh-vertical", "horizontal", "big"):
    data = (out / f"{book}.epub").read_bytes()
    for kind, prefix in prefixes.items():
        (out / f"prefixed-{kind}-{book}.epub").write_bytes(prefix + data)
data = (out / "vertical.epub").read_bytes()
(out / "broken.epub").write_bytes(data[: len(data) // 2])

# Word 97-2003 and Hangul documents, from the converter crate's test data,
# and a small HWPX (whose ZIP also has the META-INF/container.xml of an EPUB).
office_data = pathlib.Path(__file__).resolve().parents[3] / "crates/fumi-office/testdata"
for name in ["headings.doc", "report.hwp"]:
    (out / name).write_bytes((office_data / name).read_bytes())
with zipfile.ZipFile(out / "plan.hwpx", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr(zipfile.ZipInfo("mimetype"), "application/hwp+zip")
    z.writestr("META-INF/container.xml", '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="Contents/content.hpf" media-type="application/hwpml-package+xml"/></rootfiles></container>')
    z.writestr("Contents/content.hpf", '<opf:package xmlns:opf="http://www.idpf.org/2007/opf/"><opf:metadata><opf:title>연구 계획서</opf:title><opf:language>ko</opf:language></opf:metadata><opf:manifest/></opf:package>')
    z.writestr("Contents/section0.xml", '<hs:sec xmlns:hs="s" xmlns:hp="p"><hp:p><hp:run><hp:t>한글 문서의 첫 문단입니다.</hp:t></hp:run></hp:p></hs:sec>')

(out / "scan.djvu").write_bytes((pathlib.Path(__file__).resolve().parents[3] / "crates/fumi-djvu/testdata/scan.djvu").read_bytes())

# CBT, LZH, MHTML, FODT and AZW4 (Kindle Print Replica).
import tarfile, io as _io
with zipfile.ZipFile(out / "manga.cbz") as z:
    pages = [(n, z.read(n)) for n in z.namelist() if not n.endswith("/")]
with tarfile.open(out / "manga.cbt", "w", format=tarfile.USTAR_FORMAT) as t:
    for name, data in pages:
        info = tarfile.TarInfo(name)
        info.size = len(data)
        t.addfile(info, _io.BytesIO(data))
def crc16(data):
    c = 0
    for b in data:
        c ^= b
        for _ in range(8):
            c = (c >> 1) ^ 0xA001 if c & 1 else c >> 1
    return c
lzh = b""
for name, data in pages:
    n = name.encode()
    head = b"-lh0-" + struct.pack("<LLL", len(data), len(data), 0) + bytes([0x20, 0, len(n)]) + n + struct.pack("<H", crc16(data))
    lzh += bytes([len(head), sum(head) & 0xFF]) + head + data
(out / "manga.lzh").write_bytes(lzh + b"\0")

dot = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP4z8DwHwwZGP7/Z2AAACnkBfuGw/N5AAAAAElFTkSuQmCC"
html = '<html lang="zh-Hans"><head><title>网页存档</title></head><body><h1>第一章</h1><p>保存的网页。</p><img src="http://book.invalid/dot.png?a=1&amp;b=2"></body></html>'
quoted = "".join(f"={b:02X}" if b > 126 or b == 61 else chr(b) for b in html.encode("utf-8"))
(out / "saved.mhtml").write_bytes((
    "From: <Saved by Blink>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related; type=\"text/html\"; boundary=\"----b\"\r\n\r\n"
    "------b\r\nContent-Type: text/html; charset=\"utf-8\"\r\nContent-Transfer-Encoding: quoted-printable\r\nContent-Location: http://book.invalid/\r\n\r\n"
    + quoted + "\r\n------b\r\nContent-Type: image/png\r\nContent-Transfer-Encoding: base64\r\nContent-Location: http://book.invalid/dot.png?a=1&b=2\r\n\r\n"
    + dot + "\r\n------b--\r\n").encode("latin-1"))

(out / "notes.fodt").write_text('<?xml version="1.0" encoding="UTF-8"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" office:mimetype="application/vnd.oasis.opendocument.text"><office:body><office:text><text:h text:outline-level="1">第一章</text:h><text:p>単一ファイルの文書。</text:p><text:p><draw:frame><draw:image><office:binary-data>' + dot + '</office:binary-data></draw:image></draw:frame></text:p></office:text></office:body></office:document>', encoding="utf-8")

pdf_bytes = (pathlib.Path(__file__).resolve().parents[3] / "crates/fumi-pdf/tests/data/sample.pdf").read_bytes()
mop = b"%MOP\r\n" + struct.pack(">LLLL", 1, 8, 0, len(pdf_bytes)) + pdf_bytes
chunks = [mop[i:i + 4096] for i in range(0, len(mop), 4096)]
mobi_head = struct.pack(">HHLHHL", 1, 0, len(mop), len(chunks), 4096, 0) + b"MOBI" + struct.pack(">LLL", 232, 2, 65001) + bytes(200)
(out / "replica.azw4").write_bytes(palmdb(b"BOOKMOBI", [mobi_head] + chunks))
