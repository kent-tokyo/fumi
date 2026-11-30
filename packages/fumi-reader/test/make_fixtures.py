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
