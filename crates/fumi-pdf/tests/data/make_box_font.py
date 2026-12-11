"""Builds box.ttf: a tiny test font whose printable ASCII glyphs (and a few
CJK ones: 中文日本한글) are solid
boxes, used to check that fallback fonts are drawn. Needs fonttools."""
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

chars = [chr(c) for c in range(0x21, 0x7F)] + list("中文日本한글")
names = [".notdef", "space"] + [f"g{ord(c):02x}" for c in chars]
fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder(names)
fb.setupCharacterMap({0x20: "space", **{ord(c): f"g{ord(c):02x}" for c in chars}})
glyphs = {}
for n in names:
    pen = TTGlyphPen(None)
    if n not in (".notdef", "space"):
        pen.moveTo((50, 0)); pen.lineTo((50, 700)); pen.lineTo((550, 700)); pen.lineTo((550, 0)); pen.closePath()
    glyphs[n] = pen.glyph()
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({n: (600, 0) for n in names})
fb.setupHorizontalHeader(ascent=800, descent=-200)
fb.setupNameTable({"familyName": "FumiBox", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
fb.setupPost()
fb.save("box.ttf")
