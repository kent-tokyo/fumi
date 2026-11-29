"""Generates small test books into test/fixtures/ (not committed)."""
import pathlib, zipfile, struct, zlib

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
