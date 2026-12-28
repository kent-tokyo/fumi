#!/usr/bin/env python3
"""Builds the public site (GitHub Pages) into site/_site.

Every page is static HTML that reads without JavaScript, so search engines and
AI assistants see the whole text. The demo loads the published fumi-reader
from a CDN, so no Rust toolchain is needed to build the site.
"""
import html
import json
import pathlib
import shutil

root = pathlib.Path(__file__).resolve().parent.parent
src = root / "site"
out = src / "_site"
BASE = "https://kent-tokyo.github.io/fumi/"
REPO = "https://github.com/kent-tokyo/fumi"
NPM = "https://www.npmjs.com/package/fumi-reader"
VERSION = json.loads((root / "packages/fumi-reader/package.json").read_text())["version"]
CDN = f"https://cdn.jsdelivr.net/npm/fumi-reader@{VERSION}/dist/"
SNIPPET = (
    f'<script type="module" src="{CDN}fumi-reader.js"></script>\n'
    '<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>'
)

FORMATS = "EPUB 2/3, PDF, DjVu, CBZ, CBR, CB7, CBT, LZH, MOBI, AZW3, AZW4, FB2, TXT, HTML, MHTML, Markdown, DOC, DOCX, ODT, FODT, RTF, HWP, HWPX, CHM, UMD, PalmDOC, TCR, Aozora Bunko"

# One entry per language: the file it is written to and its text.
PAGES = json.loads((src / "content.json").read_text(encoding="utf-8"))

STYLE = """
body{font-family:system-ui,sans-serif;line-height:1.7;max-width:46rem;margin:0 auto;padding:1rem;color:#222;background:#fff}
pre{background:#f4f4f4;padding:.8rem;overflow-x:auto;font-size:.85rem}
h1{font-size:1.6rem;line-height:1.3}h2{font-size:1.2rem;margin-top:2rem}
table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:.3rem .6rem;text-align:left;vertical-align:top}
nav{font-size:.9rem}
@media (prefers-color-scheme:dark){body{color:#ddd;background:#181818}pre{background:#252525}a{color:#9cf}td,th{border-color:#444}}
"""


def url(page):
    return BASE + ("" if page["path"] == "index.html" else page["path"])


def esc(s):
    return html.escape(s, quote=True)


def render(page):
    alternates = "".join(
        f'<link rel="alternate" hreflang="{p["lang"]}" href="{url(p)}">\n' for p in PAGES
    ) + f'<link rel="alternate" hreflang="x-default" href="{BASE}">\n'
    languages = " · ".join(
        f'<a href="{url(p)}" lang="{p["lang"]}">{esc(p["name"])}</a>' for p in PAGES
    )
    faq = "".join(f"<h3>{esc(q)}</h3>\n<p>{esc(a)}</p>\n" for q, a in page["faq"])
    data = {
        "@context": "https://schema.org",
        "@type": "SoftwareSourceCode",
        "name": "fumi",
        "alternateName": "fumi-reader",
        "description": page["description"],
        "inLanguage": page["lang"],
        "url": url(page),
        "codeRepository": REPO,
        "version": VERSION,
        "programmingLanguage": ["Rust", "JavaScript"],
        "runtimePlatform": "Web browser",
        "license": ["https://opensource.org/licenses/MIT", "https://www.apache.org/licenses/LICENSE-2.0"],
        "author": {"@type": "Person", "name": "kent-tokyo", "url": "https://github.com/kent-tokyo"},
        "keywords": page["keywords"],
    }
    bullets = lambda items: "<ul>" + "".join(f"<li>{esc(i)}</li>" for i in items) + "</ul>"
    t = page
    return f"""<!doctype html>
<html lang="{t["lang"]}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{esc(t["title"])}</title>
<meta name="description" content="{esc(t["description"])}">
<link rel="canonical" href="{url(t)}">
{alternates}<meta property="og:type" content="website">
<meta property="og:title" content="{esc(t["title"])}">
<meta property="og:description" content="{esc(t["description"])}">
<meta property="og:url" content="{url(t)}">
<script type="application/ld+json">{json.dumps(data, ensure_ascii=False)}</script>
<style>{STYLE}</style>
</head>
<body>
<nav>{languages}</nav>
<main>
<h1>{esc(t["h1"])}</h1>
<p>{esc(t["intro"])}</p>
<p><a href="{BASE}demo.html">{esc(t["demo"])}</a> · <a href="{REPO}">GitHub</a> · <a href="{NPM}">npm</a> · <a href="{REPO}/blob/main/packages/fumi-reader/README.md">{esc(t["docs"])}</a></p>
<h2>{esc(t["quickstart"])}</h2>
<pre><code>{esc(SNIPPET)}</code></pre>
<pre><code>npm install fumi-reader</code></pre>
<h2>{esc(t["features_title"])}</h2>
{bullets(t["features"])}
<h2>{esc(t["formats_title"])}</h2>
<p>{FORMATS}</p>
<h2>{esc(t["limits_title"])}</h2>
{bullets(t["limits"])}
<h2>FAQ</h2>
{faq}</main>
</body>
</html>
"""


shutil.rmtree(out, ignore_errors=True)
out.mkdir()
for page in PAGES:
    (out / page["path"]).write_text(render(page), encoding="utf-8")

demo = (root / "packages/fumi-reader/demo/index.html").read_text(encoding="utf-8")
demo = demo.replace("../dist/", CDN)
demo = demo.replace(
    "<title>fumi reader demo</title>",
    "<title>fumi demo: open EPUB, PDF, CBZ and Aozora Bunko books in your browser</title>\n"
    '<meta name="description" content="Try the fumi e-book and comic reader. Books you choose stay in your browser and are not uploaded.">\n'
    f'<link rel="canonical" href="{BASE}demo.html">',
)
demo = demo.replace("<h1>fumi</h1>", '<h1><a href="./">fumi</a></h1>\n  <button class="opt" id="sample">縦書き sample</button>')
demo = demo.replace(
    'const src = new URLSearchParams(location.search).get("src");',
    '$("sample").onclick = () => reader.open("sample-ja.txt", { format: "aozora" });\n'
    '  const src = new URLSearchParams(location.search).get("src") ?? "sample-ja.txt";',
)
demo = demo.replace("if (src) reader.open(src);", 'if (src) reader.open(src, src === "sample-ja.txt" ? { format: "aozora" } : {});')
(out / "demo.html").write_text(demo, encoding="utf-8")
shutil.copy(src / "sample-ja.txt", out / "sample-ja.txt")

llms = (root / "llms.txt").read_text(encoding="utf-8")
(out / "llms.txt").write_text(llms, encoding="utf-8")
urls = [url(p) for p in PAGES] + [BASE + "demo.html"]
(out / "sitemap.xml").write_text(
    '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    + "".join(f"<url><loc>{u}</loc></url>\n" for u in urls)
    + "</urlset>\n",
    encoding="utf-8",
)
(out / ".nojekyll").write_text("")
print(f"built {len(urls)} pages in {out}")
