// Embedding <fumi-reader> from TypeScript: compiled (not run) by check.sh
// against the published types. Lines marked @ts-expect-error must fail.
import "fumi-reader";
import { FumiReader, HIGHLIGHT_COLORS } from "fumi-reader";
import type {
  Book,
  Bookmark,
  FumiReaderAttributes,
  GoToTarget,
  Highlight,
  Location,
  OpenOptions,
  PageDirection,
  Position,
  ReaderStorage,
  SearchHit,
  WritingMode,
} from "fumi-reader";

// The tag name maps to the class.
const reader = document.createElement("fumi-reader");
const same: FumiReader = reader;
const found: FumiReader | null = document.querySelector("fumi-reader");
void same;
void found;

// CJK settings are typed: vertical writing, right-to-left binding, fonts.
const attrs: FumiReaderAttributes = {
  src: "/books/neko.zip",
  "writing-mode": "vertical",
  direction: "rtl",
  "font-family": "serif",
  "line-height": 1.8,
  "text-align": "justify",
  spread: "auto",
  theme: "auto",
  "ui-lang": "zh-Hant",
  controls: true,
};
for (const [name, value] of Object.entries(attrs)) {
  if (value === true) reader.toggleAttribute(name, true);
  else if (value !== false && value !== undefined) reader.setAttribute(name, String(value));
}
// @ts-expect-error CSS writing-mode values are not attribute values
const wrongMode: WritingMode = "vertical-rl";
// @ts-expect-error page progression is ltr or rtl
const wrongDirection: PageDirection = "right";
void wrongMode;
void wrongDirection;

document.body.append(reader);

async function main(file: File) {
  const options: OpenOptions = { format: "epub", partial: "auto" };
  await reader.open("https://example.org/big.epub", options);
  await reader.open(file);
  await reader.open(new Uint8Array(8), { format: "aozora" });
  // @ts-expect-error not a format
  await reader.open(file, { format: "lit" });

  const book: Book | null = reader.book;
  if (book) {
    const rtl: boolean = book.direction === "rtl";
    const vertical: boolean = reader.direction === "rtl" && !book.fixedLayout;
    const lines: string[] = book.colophon.split("\n");
    const first = book.toc[0];
    if (first) await reader.goTo(first.href);
    void rtl, vertical, lines;
  }

  const loc: Location = reader.location;
  if ("spreads" in loc) loc.shown.forEach((n: number) => n + 1);

  const pos: Position | null = reader.position;
  if (pos) await reader.open(file, { position: pos });
  if (reader.cfi) await reader.goTo(reader.cfi);
  await reader.goTo({ section: 2, page: 1 });
  await reader.goToProgress(0.5);

  const hits: SearchHit[] = await reader.search("吾輩");
  const hit = hits[0];
  if (hit) await reader.goTo(hit);

  for await (const block of reader.textBlocks()) {
    const cell: number | undefined = block.table?.column;
    const width: number | undefined = block.rect?.width;
    void cell, width, block.text.length;
    await reader.goTo(block);
    await reader.goTo({ section: block.section, start: block.start, end: block.end });
  }

  const mark: Bookmark | null = await reader.addBookmark("栞");
  if (mark) await reader.goTo(mark.position);
  const now: boolean = await reader.toggleBookmark();
  void now;

  const h: Highlight | null = await reader.addHighlight({ color: "pink", note: "メモ" });
  if (h) {
    await reader.updateHighlight(h.id, { color: "blue" });
    const target: GoToTarget = h.position;
    await reader.goTo(target);
  }
  // @ts-expect-error highlight colours are fixed
  await reader.addHighlight({ color: "red" });
  const css: string = HIGHLIGHT_COLORS.yellow;
  void css;

  reader.zoom = 2;
  reader.spreadShift = true;
  reader.panelView = reader.canPanelView;
  reader.panelData = { fumiPanels: 1, pages: [{ page: 0, panels: [{ x: 0.5, y: 0, w: 0.5, h: 0.5 }] }, { path: "p2.png", panels: [] }] };
  reader.panelData = null;
  // @ts-expect-error a page is named by index or path, not both
  reader.panelData = { fumiPanels: 1, pages: [{ page: 0, path: "p1.png", panels: [] }] };
  const thumb: string | null = await reader.thumbnail(0);
  void thumb;
  reader.pdfFonts = { gothic: "/fonts/ipaexg.ttf", mincho: "/fonts/ipaexm.ttf" };
  if (reader.canSpeak) await reader.speak();

  const memory = new Map<string, unknown>();
  const storage: ReaderStorage = {
    get: async (key) => (memory.get(key) as never) ?? null,
    set: (key, value) => void memory.set(key, value),
  };
  reader.storage = storage;
}

// Events carry typed details.
reader.addEventListener("fumi-load", (e) => {
  const title: string = e.detail.title;
  const language: string = e.detail.language;
  void title, language;
});
reader.addEventListener("fumi-relocate", (e) => {
  const section: number = e.detail.section;
  void section;
});
reader.addEventListener("fumi-selection", (e) => {
  if (e.detail) console.log(e.detail.text, e.detail.rect.width);
});
reader.addEventListener("fumi-footnote", (e) => {
  e.preventDefault();
  console.log(e.detail.html);
});
reader.addEventListener("fumi-highlights", (e) => console.log(e.detail.length));
reader.addEventListener("fumi-highlight-click", (e) => console.log(e.detail.highlight.color));
reader.addEventListener("fumi-missing-fonts", (e) => {
  if (e.detail.families.includes("mincho")) reader.pdfFonts = { ...reader.pdfFonts, mincho: "/fonts/ipaexm.ttf" };
});
reader.addEventListener("fumi-panel", (e) => console.log(e.detail.panel, e.detail.count));
reader.addEventListener("fumi-speech", (e) => console.log(e.detail.speaking));
reader.addEventListener("click", (e) => console.log(e.clientX));
// @ts-expect-error the detail of fumi-relocate is a location, not a book
reader.addEventListener("fumi-relocate", (e) => console.log(e.detail.title));

void main;

// The README example.
async function readme(): Promise<void> {
  const r = document.createElement("fumi-reader");
  const cjk: FumiReaderAttributes = { "writing-mode": "vertical", direction: "rtl", "font-family": "serif", "ui-lang": "ja" };
  for (const [name, value] of Object.entries(cjk)) r.setAttribute(name, String(value));
  r.addEventListener("fumi-relocate", (e) => console.log(e.detail.section, e.detail.page));
  await r.open("/books/neko.zip");
  const saved: Position | null = r.position;
  void saved;
}
void readme;
