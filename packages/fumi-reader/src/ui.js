// @ts-check
/**
 * Built-in reader chrome for <fumi-reader controls>: a toolbar shown by
 * tapping the middle of the page, a side panel with the table of contents,
 * bookmarks, highlights and search, a position slider, display settings,
 * and a menu over selected text (highlight, note, copy, search, look up,
 * share).
 *
 * It only uses the reader's public API, so it doubles as an example for
 * embedders who build their own UI.
 */

const ICONS = {
  toc: '<path d="M4 6h16M4 12h16M4 18h10"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>',
  mark: '<path d="M7 4h10v16l-5-4-5 4z"/>',
  menu: '<circle cx="5" cy="12" r="1.6" fill="currentColor"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/><circle cx="19" cy="12" r="1.6" fill="currentColor"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  speak: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="1.5"/>',
  note: '<path d="M5 4h14v12l-4 4H5z"/><path d="M15 20v-4h4M8 9h8M8 13h5"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
  lookup: '<path d="M4 5.5A1.5 1.5 0 0 1 5.5 4H11v16H5.5A1.5 1.5 0 0 1 4 18.5zM20 5.5A1.5 1.5 0 0 0 18.5 4H13v16h5.5a1.5 1.5 0 0 0 1.5-1.5z"/>',
  share: '<path d="M12 15V4M8 8l4-4 4 4"/><path d="M5 12v7a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-7"/>',
  trash: '<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/>',
};

/** Japanese labels; any other language gets the English ones. @type {Record<string, string>} */
const JA = {
  "Contents (t)": "目次 (t)",
  "Contents": "目次",
  "Search (/)": "検索 (/)",
  "Search": "検索",
  "Read aloud (r)": "読み上げ (r)",
  "Read aloud": "読み上げ",
  "Stop reading (r)": "読み上げを停止 (r)",
  "Bookmark (b)": "しおり (b)",
  "Bookmark": "しおり",
  "Display": "表示設定",
  "Display settings": "表示設定",
  "Menu": "メニュー",
  "Position in book": "本の中の位置",
  "Pages": "ページ",
  "Bookmarks": "しおり",
  "Highlights": "ハイライト",
  "Panels": "パネル",
  "Close": "閉じる",
  "Search this book": "本文を検索",
  "Text size": "文字サイズ",
  "A− smaller text": "A− 文字を小さく",
  "Smaller text": "文字を小さく",
  "A+ larger text": "A+ 文字を大きく",
  "Larger text": "文字を大きく",
  "Flow": "表示方法",
  "Scroll": "スクロール",
  "Font": "書体",
  "As the book": "本の指定どおり",
  "Serif (Mincho)": "明朝",
  "Sans (Gothic)": "ゴシック",
  "Line spacing": "行間",
  "Tight": "狭い",
  "Normal": "標準",
  "Loose": "広い",
  "Very loose": "とても広い",
  "Margins": "余白",
  "Narrow": "狭い",
  "Wide": "広い",
  "Alignment": "文字揃え",
  "Hyphenation": "ハイフネーション",
  "On": "オン",
  "Off": "オフ",
  "Justified": "両端揃え",
  "Ragged": "行頭揃え",
  "Writing": "組み方向",
  "Vertical": "縦書き",
  "Horizontal": "横書き",
  "Auto": "自動",
  "One page": "1ページ",
  "Two pages": "見開き",
  "Page pairs": "見開きの組",
  "Shifted by one": "1ページずらす",
  "Panel by panel": "コマごとに表示",
  "Theme": "テーマ",
  "Light": "ライト",
  "Sepia": "セピア",
  "Dark": "ダーク",
  "System": "システム設定",
  "PDF colors": "PDFの色",
  "Match theme": "テーマに合わせる",
  "Original": "元の色",
  "Turn": "めくり",
  "Slide": "スライド",
  "None": "なし",
  "Voice speed": "読み上げ速度",
  "Selected text": "選択したテキスト",
  "Add note": "メモを追加",
  "Edit note": "メモを編集",
  "Copy": "コピー",
  "Search the book": "本文を検索",
  "Look up": "辞書で調べる",
  "Share": "共有",
  "Remove highlight": "ハイライトを削除",
  "Note": "メモ",
  "Cancel": "キャンセル",
  "Save": "保存",
  "Remove bookmark": "しおりを削除",
  "This book has no table of contents.": "この本には目次がありません。",
  "No bookmarks yet. Press the bookmark button or “b” to add one.": "しおりはまだありません。しおりボタンか「b」キーで追加できます。",
  "No highlights yet. Select text to highlight it or add a note.": "ハイライトはまだありません。文字を選択するとハイライトやメモを付けられます。",
  "Searching…": "検索中…",
  "No results": "見つかりません",
  "results": "件",
  "Page": "ページ",
  "Highlight": "ハイライト"
  };

/** @type {Record<string, string> | null} */
let strings = null;

/** The UI's label for an English string, in the user's language. @param {string} en */
const t = (en) => strings?.[en] ?? en;

/** Swatch colours for the highlight menu (the page paints them translucent). */
const SWATCHES = { yellow: "#f5c400", green: "#3fb55a", blue: "#3b82f6", pink: "#f0508f" };

/** @param {keyof typeof ICONS} name */
const icon = (name) =>
  `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;

const FONT_SIZES = [80, 90, 100, 110, 120, 140, 160, 180, 200];

const STYLE = `
.ui { --ui-bg: color-mix(in srgb, var(--fumi-background, #fff) 92%, var(--fumi-color, #111));
  --ui-line: color-mix(in srgb, var(--fumi-color, #111) 15%, transparent);
  font: 14px/1.4 system-ui, sans-serif; color: var(--fumi-color, #111); }
.ui button, .ui select, .ui input { font: inherit; color: inherit; }
.ui button { background: none; border: 0; border-radius: 6px; padding: 6px; cursor: pointer; display: inline-flex; align-items: center; gap: 4px; }
.ui button:hover, .ui button[aria-pressed="true"] { background: var(--ui-line); }
.ui :focus-visible { outline: 2px solid #3b82f6; outline-offset: 1px; }
.bar { position: absolute; left: 0; right: 0; display: flex; align-items: center; gap: 4px; padding: 6px 8px;
  background: var(--ui-bg); border-color: var(--ui-line); border-style: solid; border-width: 0; z-index: 2;
  transition: transform .18s ease, opacity .18s ease; opacity: 0; pointer-events: none; }
.bar.top { top: 0; border-bottom-width: 1px; transform: translateY(-100%); }
.bar.bottom { bottom: 0; border-top-width: 1px; transform: translateY(100%); }
:host([data-ui-open]) .bar { transform: none; opacity: 1; pointer-events: auto; }
.bar.top { padding-top: max(6px, env(safe-area-inset-top)); padding-left: max(8px, env(safe-area-inset-left)); padding-right: max(8px, env(safe-area-inset-right)); }
.bar.bottom { padding-bottom: max(6px, env(safe-area-inset-bottom)); padding-left: max(8px, env(safe-area-inset-left)); padding-right: max(8px, env(safe-area-inset-right)); }
.aa { font: 600 16px/20px system-ui, sans-serif; min-width: 20px; text-align: center; letter-spacing: -0.02em; }
.fab { position: absolute; z-index: 2; right: max(4px, env(safe-area-inset-right)); bottom: max(2px, env(safe-area-inset-bottom));
  width: 32px; height: 28px; justify-content: center; padding: 0; color: var(--fumi-muted, #6b6b6b) !important;
  background: color-mix(in srgb, var(--fumi-background, #fff) 80%, transparent) !important; border-radius: 14px !important; }
.fab:hover { color: var(--fumi-color, #111) !important; }
:host([data-ui-open]) .fab { visibility: hidden; }
.title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; padding: 0 4px; }
.slider { flex: 1; min-width: 0; accent-color: var(--fumi-color, #111); }
.pct { min-width: 7em; text-align: end; color: var(--fumi-muted, #5f5f5f); font-variant-numeric: tabular-nums; }
.panel { position: absolute; top: 0; bottom: 0; left: 0; width: min(360px, 88%); z-index: 3; display: flex; flex-direction: column;
  background: var(--ui-bg); border-right: 1px solid var(--ui-line); box-shadow: 4px 0 24px rgba(0,0,0,.12); }
.panel[hidden], .settings[hidden], .settings label[hidden] { display: none; }
.tabs { display: flex; gap: 2px; padding: 6px; border-bottom: 1px solid var(--ui-line); }
.tablist { display: flex; gap: 2px; flex-wrap: wrap; }
.ui button[aria-selected="true"] { background: var(--ui-line); }
.tabs .close { margin-left: auto; }
.pane { flex: 1; overflow: auto; padding: 4px 6px 12px; }
.pane[hidden] { display: none; }
.pane ol { list-style: none; margin: 0; padding: 0; }
.pane li > button, .pane li > div > button.go { width: 100%; text-align: start; display: block; padding: 7px 8px; }
.toc ol ol { padding-inline-start: 14px; }
.pages ol { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 10px; padding: 6px 2px; }
.pages li > button { display: flex; flex-direction: column; align-items: center; gap: 4px; width: 100%; padding: 6px; }
.pages .thumb { width: 100%; aspect-ratio: var(--ratio, 0.7); background: color-mix(in srgb, var(--fumi-color, #111) 8%, transparent);
  border-radius: 3px; overflow: hidden; display: flex; align-items: center; justify-content: center; }
.pages img { width: 100%; height: 100%; object-fit: contain; display: block; }
.pages button.current .thumb { outline: 2px solid #3b82f6; outline-offset: 2px; }
.pages small { color: var(--fumi-muted, #5f5f5f); font-variant-numeric: tabular-nums; }
.toc button.current { font-weight: 700; }
.marks li > div { display: flex; align-items: start; }
.marks .go { flex: 1; min-width: 0; }
.marks small, .results small { display: block; color: var(--fumi-muted, #5f5f5f); }
.empty { color: var(--fumi-muted, #5f5f5f); padding: 12px 8px; }
.search form { display: flex; gap: 6px; padding: 4px 2px 8px; }
.search input { flex: 1; min-width: 0; padding: 7px 9px; border: 1px solid var(--ui-line); border-radius: 6px; background: var(--fumi-background, #fff); }
.count { color: var(--fumi-muted, #5f5f5f); padding: 0 8px 6px; }
.results mark { background: rgba(255, 196, 0, .55); color: inherit; border-radius: 2px; }
.settings { position: absolute; top: 48px; right: 8px; z-index: 3; width: 260px; padding: 12px; display: grid; gap: 10px;
  background: var(--ui-bg); border: 1px solid var(--ui-line); border-radius: 10px; box-shadow: 0 8px 24px rgba(0,0,0,.15); }
.settings label { display: grid; grid-template-columns: 6.5em 1fr; align-items: center; gap: 8px; }
.settings .row { display: flex; align-items: center; gap: 6px; }
.settings .size { min-width: 3.5em; text-align: center; font-variant-numeric: tabular-nums; }
.settings label[hidden] { display: none; }
:host([data-format="pdf"][data-theme="dark"]:not([pdf-colors="original"])) .pages .thumb img { filter: var(--fumi-pdf-dark-filter, invert(0.9) hue-rotate(180deg)); }
:host([data-format="pdf"][data-theme="sepia"]:not([pdf-colors="original"])) .pages .thumb img { mix-blend-mode: multiply; }
.settings.sheet { top: auto; left: 0; right: 0; bottom: 0; width: auto; max-height: 75%; overflow: auto; border-radius: 14px 14px 0 0;
  border-width: 1px 0 0; padding: 14px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  box-shadow: 0 -8px 24px rgba(0,0,0,.15); }
.settings.sheet label { grid-template-columns: 7.5em 1fr; }
.settings.sheet .row { justify-content: space-between; }
.settings.sheet .row button { flex: 1; justify-content: center; font-size: 17px; }
.settings select { padding: 4px; border-radius: 6px; border: 1px solid var(--ui-line); background: var(--fumi-background, #fff); }
@media (pointer: coarse) {
  .bar button, .tabs button, .settings button { min-width: 44px; min-height: 44px; justify-content: center; }
  .settings select { min-height: 40px; font-size: 16px; }
  .pane li > button, .pane li > div > button.go { padding: 11px 8px; }
  .fab { width: 44px; height: 36px; border-radius: 18px !important; }
}
.selmenu { position: absolute; z-index: 4; display: flex; flex-wrap: wrap; align-items: center; gap: 2px; padding: 4px; max-width: calc(100% - 16px);
  background: var(--ui-bg); border: 1px solid var(--ui-line); border-radius: 10px; box-shadow: 0 6px 20px rgba(0,0,0,.18); }
.selmenu[hidden], .selmenu [hidden] { display: none; }
.selmenu .swatch { width: 30px; height: 30px; justify-content: center; }
.selmenu .swatch::before { content: ""; width: 16px; height: 16px; border-radius: 50%; background: var(--c); }
.selmenu .swatch[aria-pressed="true"]::before { box-shadow: 0 0 0 2px var(--ui-bg), 0 0 0 4px var(--c); }
.selmenu .sep { width: 1px; align-self: stretch; margin: 4px 2px; background: var(--ui-line); }
.selmenu form { display: grid; gap: 6px; width: min(280px, 70vw); padding: 2px; }
.selmenu textarea { font: inherit; color: inherit; min-height: 4.5em; resize: vertical; padding: 6px 8px; border: 1px solid var(--ui-line); border-radius: 6px; background: var(--fumi-background, #fff); }
.selmenu form .row { display: flex; justify-content: end; gap: 4px; }
.selmenu form button { padding: 5px 10px; }
.selmenu form button[type="submit"] { background: var(--ui-line); }
.notes li > div { display: flex; align-items: start; }
.notes .go { flex: 1; min-width: 0; border-inline-start: 4px solid var(--c); border-radius: 0 6px 6px 0; }
.notes .quote { display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
.notes .memo { display: block; margin-top: 2px; white-space: pre-wrap; }
.notes small { display: block; color: var(--fumi-muted, #5f5f5f); }
`;

export class Controls {
  /** @type {IntersectionObserver | null} */
  pagesObserver = null;

  /**
   * @param {any} reader the <fumi-reader> element
   * @param {ShadowRoot} root
   */
  constructor(reader, root) {
    this.reader = reader;
    // Labels follow the reader's ui-lang attribute, else the browser's language.
    const lang = (reader.getAttribute("ui-lang") || navigator.language || "en").toLowerCase();
    strings = lang.startsWith("ja") ? JA : null;
    const ui = document.createElement("div");
    ui.className = "ui";
    ui.setAttribute("part", "controls");
    ui.innerHTML = `<style>${STYLE}</style>
<div class="bar top" part="toolbar">
  <button data-act="toc" title="${t("Contents (t)")}" aria-label="${t("Contents")}">${icon("toc")}</button>
  <span class="title"></span>
  <button data-act="search" title="${t("Search (/)")}" aria-label="${t("Search")}">${icon("search")}</button>
  <button data-act="speak" title="${t("Read aloud (r)")}" aria-label="${t("Read aloud")}" aria-pressed="false">${icon("speak")}</button>
  <button data-act="mark" title="${t("Bookmark (b)")}" aria-label="${t("Bookmark")}" aria-pressed="false">${icon("mark")}</button>
  <button data-act="settings" title="${t("Display")}" aria-label="${t("Display settings")}" aria-expanded="false"><span class="aa" aria-hidden="true">Aa</span></button>
</div>
<button class="fab" part="menu-button" aria-label="${t("Menu")}" title="${t("Menu")} (m)">${icon("menu")}</button>
<div class="bar bottom">
  <input class="slider" type="range" min="0" max="1000" value="0" aria-label="${t("Position in book")}">
  <span class="pct"></span>
</div>
<div class="panel" hidden role="dialog" aria-label="${t("Contents")}">
  <div class="tabs">
    <div class="tablist" role="tablist" aria-label="${t("Panels")}">
      ${["toc:Contents", "pages:Pages", "marks:Bookmarks", "notes:Highlights", "search:Search"].map((e) => {
        const [k, label] = e.split(":");
        return `<button role="tab" data-tab="${k}" id="tab-${k}" aria-controls="pane-${k}" aria-selected="false" tabindex="-1"${k === "pages" ? " hidden" : ""}>${t(label)}</button>`;
      }).join("")}
    </div>
    <button class="close" aria-label="${t("Close")}">${icon("close")}</button>
  </div>
  <div class="pane toc" data-pane="toc" id="pane-toc" role="tabpanel" aria-labelledby="tab-toc"></div>
  <div class="pane pages" data-pane="pages" id="pane-pages" role="tabpanel" aria-labelledby="tab-pages"></div>
  <div class="pane marks" data-pane="marks" id="pane-marks" role="tabpanel" aria-labelledby="tab-marks"></div>
  <div class="pane notes" data-pane="notes" id="pane-notes" role="tabpanel" aria-labelledby="tab-notes"></div>
  <div class="pane search" data-pane="search" id="pane-search" role="tabpanel" aria-labelledby="tab-search">
    <form><input type="search" placeholder="${t("Search this book")}" aria-label="${t("Search this book")}" enterkeyhint="search"></form>
    <div class="count" aria-live="polite"></div>
    <ol class="results"></ol>
  </div>
</div>
<div class="settings" hidden role="dialog" aria-label="${t("Display settings")}">
  <label>${t("Text size")} <span class="row"><button data-size="-1" aria-label="${t("A− smaller text")}" title="${t("Smaller text")}">A−</button><span class="size">100%</span><button data-size="1" aria-label="${t("A+ larger text")}" title="${t("Larger text")}">A+</button></span></label>
  <label class="flow">${t("Flow")} <select data-attr="flow"><option value="">${t("Pages")}</option><option value="scrolled">${t("Scroll")}</option></select></label>
  <label class="reflow">${t("Font")} <select data-attr="font-family"><option value="">${t("As the book")}</option><option value="serif">${t("Serif (Mincho)")}</option><option value="sans-serif">${t("Sans (Gothic)")}</option></select></label>
  <label class="reflow">${t("Line spacing")} <select data-attr="line-height"><option value="">${t("As the book")}</option><option value="1.4">${t("Tight")}</option><option value="1.7">${t("Normal")}</option><option value="2">${t("Loose")}</option><option value="2.4">${t("Very loose")}</option></select></label>
  <label class="reflow">${t("Margins")} <select data-attr="margin"><option value="">${t("Normal")}</option><option value="narrow">${t("Narrow")}</option><option value="wide">${t("Wide")}</option></select></label>
  <label class="reflow">${t("Alignment")} <select data-attr="text-align"><option value="">${t("As the book")}</option><option value="justify">${t("Justified")}</option><option value="start">${t("Ragged")}</option></select></label>
  <label class="reflow">${t("Hyphenation")} <select data-attr="hyphens"><option value="">${t("As the book")}</option><option value="auto">${t("On")}</option><option value="none">${t("Off")}</option></select></label>
  <label>${t("Writing")} <select data-attr="writing-mode"><option value="">${t("As the book")}</option><option value="vertical">${t("Vertical")}</option><option value="horizontal">${t("Horizontal")}</option></select></label>
  <label>${t("Pages")} <select data-attr="spread"><option value="">${t("Auto")}</option><option value="single">${t("One page")}</option><option value="double">${t("Two pages")}</option></select></label>
  <label class="shift" hidden>${t("Page pairs")} <select data-shift><option value="">${t("As the book")}</option><option value="1">${t("Shifted by one")}</option></select></label>
  <label class="panels" hidden><input type="checkbox" data-panels> ${t("Panel by panel")}</label>
  <label>${t("Theme")} <select data-attr="theme"><option value="">${t("Light")}</option><option value="sepia">${t("Sepia")}</option><option value="dark">${t("Dark")}</option><option value="auto">${t("System")}</option></select></label>
  <label class="pdf-colors" hidden>${t("PDF colors")} <select data-attr="pdf-colors"><option value="">${t("Match theme")}</option><option value="original">${t("Original")}</option></select></label>
  <label>${t("Turn")} <select data-attr="animation"><option value="">${t("Slide")}</option><option value="none">${t("None")}</option></select></label>
  <label>${t("Voice speed")} <select data-attr="speech-rate"><option value="0.8">0.8×</option><option value="">1×</option><option value="1.25">1.25×</option><option value="1.5">1.5×</option><option value="2">2×</option></select></label>
</div>
<div class="selmenu" hidden role="toolbar" aria-label="${t("Selected text")}">
  <span class="tools">
    ${Object.entries(SWATCHES).map(([k, c]) => `<button class="swatch" data-color="${k}" style="--c:${c}" aria-label="${t("Highlight")} ${k}" title="${t("Highlight")} (h)" aria-pressed="false"></button>`).join("")}
    <span class="sep"></span>
    <button data-sel="note" aria-label="${t("Add note")}" title="${t("Note")}">${icon("note")}</button>
    <button data-sel="copy" aria-label="${t("Copy")}" title="${t("Copy")}">${icon("copy")}</button>
    <button data-sel="search" aria-label="${t("Search the book")}" title="${t("Search the book")}">${icon("search")}</button>
    <button data-sel="lookup" aria-label="${t("Look up")}" title="${t("Look up")}">${icon("lookup")}</button>
    <button data-sel="share" aria-label="${t("Share")}" title="${t("Share")}">${icon("share")}</button>
    <button data-sel="remove" aria-label="${t("Remove highlight")}" title="${t("Remove highlight")}">${icon("trash")}</button>
  </span>
  <form hidden><textarea aria-label="${t("Note")}" placeholder="${t("Note")}"></textarea><span class="row"><button type="button" data-sel="cancel">${t("Cancel")}</button><button type="submit">${t("Save")}</button></span></form>
</div>`;
    root.append(ui);
    this.ui = ui;
    /** @param {string} sel */
    const $ = (sel) => /** @type {HTMLElement} */ (ui.querySelector(sel));
    this.panel = $(".panel");
    this.settings = $(".settings");
    this.slider = /** @type {HTMLInputElement} */ ($(".slider"));
    this.input = /** @type {HTMLInputElement} */ ($(".search input"));
    this.menu = $(".selmenu");
    this.noteForm = /** @type {HTMLFormElement} */ ($(".selmenu form"));
    this.noteText = /** @type {HTMLTextAreaElement} */ ($(".selmenu textarea"));
    /** What the selection menu acts on. @type {{ text: string, rect: any, highlight?: any } | null} */
    this.target = null;
    this.noteForm.addEventListener("submit", (e) => {
      e.preventDefault();
      this.#saveNote();
    });

    ui.addEventListener("click", (e) => this.#onClick(e));
    $(".tablist").addEventListener("keydown", (e) => {
      const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"];
      if (!keys.includes(e.key)) return;
      // Keep the reader from turning pages.
      e.preventDefault();
      e.stopPropagation();
      const tabs = /** @type {HTMLElement[]} */ ([...this.panel.querySelectorAll("[data-tab]:not([hidden])")]);
      const i = tabs.indexOf(/** @type {HTMLElement} */ (e.target));
      const n = tabs.length;
      const j = e.key === "Home" ? 0 : e.key === "End" ? n - 1 : (i + (e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1) + n) % n;
      const next = tabs[j];
      this.openPanel(/** @type {any} */ (next.dataset.tab));
      next.focus();
    });
    this.slider.addEventListener("input", () => this.#showPct(Number(this.slider.value) / 1000));
    this.slider.addEventListener("change", () => reader.goToProgress(Number(this.slider.value) / 1000));
    $(".search form").addEventListener("submit", (e) => {
      e.preventDefault();
      this.#runSearch();
    });
    for (const sel of ui.querySelectorAll("select[data-attr]")) {
      sel.addEventListener("change", () => {
        const { attr } = /** @type {HTMLElement} */ (sel).dataset;
        const v = /** @type {HTMLSelectElement} */ (sel).value;
        if (!attr) return;
        v ? reader.setAttribute(attr, v) : reader.removeAttribute(attr);
      });
    }
    const shift = /** @type {HTMLSelectElement} */ ($("select[data-shift]"));
    shift.addEventListener("change", () => (reader.spreadShift = shift.value === "1"));
    const panels = /** @type {HTMLInputElement} */ ($("input[data-panels]"));
    panels.addEventListener("change", () => (reader.panelView = panels.checked));
    reader.addEventListener("fumi-load", () => this.#onLoad());
    reader.addEventListener("fumi-relocate", () => this.#onRelocate());
    reader.addEventListener("fumi-bookmarks", () => this.#renderMarks());
    reader.addEventListener("fumi-speech", () => this.#onSpeech());
    reader.addEventListener("fumi-highlights", () => this.#renderNotes());
    reader.addEventListener("fumi-selection", (/** @type {CustomEvent} */ e) => {
      if (e.detail) this.#showMenu(e.detail);
      else if (!this.target?.highlight && this.noteForm.hidden) this.hideMenu();
    });
    reader.addEventListener("fumi-highlight-click", (/** @type {CustomEvent} */ e) =>
      this.#showMenu({ text: e.detail.highlight.text, rect: e.detail.rect, highlight: e.detail.highlight }),
    );
    if (reader.book) this.#onLoad();
  }

  /** Shows or hides the toolbars. @param {boolean} [open] */
  toggle(open) {
    this.hideMenu();
    const on = open ?? !this.reader.hasAttribute("data-ui-open");
    this.reader.toggleAttribute("data-ui-open", on);
    if (!on) this.settings.hidden = true;
  }

  /**
   * Keyboard shortcuts. Returns "handled", "ignore" (typing in a field) or
   * "" (not ours).
   * @param {KeyboardEvent} e
   */
  key(e) {
    const t = /** @type {HTMLElement} */ (e.composedPath()[0]);
    if (t && /^(INPUT|SELECT|TEXTAREA)$/.test(t.tagName)) {
      if (e.key === "Escape") {
        if (!this.menu.hidden) {
          this.hideMenu();
          this.reader.focus();
          return "handled";
        }
        this.#closeAll();
        return "handled";
      }
      return "ignore";
    }
    switch (e.key) {
      case "/":
        this.openPanel("search");
        return "handled";
      case "t":
        this.openPanel("toc");
        return "handled";
      case "g":
        if (!this.reader.book?.fixedLayout) return "";
        this.openPanel("pages");
        return "handled";
      case "b":
        this.reader.toggleBookmark();
        return "handled";
      case "r":
        this.#toggleSpeech();
        return "handled";
      case "m":
        this.toggle();
        return "handled";
      case "h":
        if (!this.reader.selection) return "";
        this.#highlight("yellow");
        return "handled";
      case "Escape":
        if (!this.menu.hidden) {
          this.hideMenu();
          return "handled";
        }
        if (!this.panel.hidden || !this.settings.hidden || this.reader.hasAttribute("data-ui-open")) {
          this.#closeAll();
          return "handled";
        }
        return "";
      default:
        return "";
    }
  }

  /** Opens the side panel on a tab. @param {"toc" | "pages" | "marks" | "notes" | "search"} tab */
  openPanel(tab) {
    this.settings.hidden = true;
    this.panel.hidden = false;
    for (const b of this.panel.querySelectorAll("[data-tab]")) {
      const on = /** @type {HTMLElement} */ (b).dataset.tab === tab;
      b.setAttribute("aria-selected", String(on));
      // One tab stop for the tab list; arrow keys move between tabs.
      b.setAttribute("tabindex", on ? "0" : "-1");
    }
    for (const p of this.panel.querySelectorAll("[data-pane]")) {
      /** @type {HTMLElement} */ (p).hidden = /** @type {HTMLElement} */ (p).dataset.pane !== tab;
    }
    if (tab === "search") this.input.focus();
    else if (!this.panel.contains(this.reader.shadowRoot.activeElement)) /** @type {HTMLElement | null} */ (this.panel.querySelector(`[data-tab="${tab}"]`))?.focus();
    else if (tab === "toc") this.panel.querySelector(".toc .current")?.scrollIntoView({ block: "center" });
    else if (tab === "pages") this.panel.querySelector(".pages .current")?.scrollIntoView({ block: "center" });
  }

  closePanel() {
    this.panel.hidden = true;
    this.reader.focus();
  }

  #closeAll() {
    this.hideMenu();
    this.panel.hidden = true;
    this.settings.hidden = true;
    this.toggle(false);
    this.reader.focus();
  }

  /** @param {MouseEvent} e */
  #onClick(e) {
    const el = /** @type {HTMLElement} */ (e.target).closest("button");
    if (!el) return;
    if (this.menu.contains(el)) return void this.#onMenu(el);
    const { act, tab, size } = el.dataset;
    if (el.classList.contains("fab")) return void this.toggle(true);
    if (act === "toc") this.panel.hidden ? this.openPanel("toc") : this.closePanel();
    else if (act === "search") this.openPanel("search");
    else if (act === "mark") this.reader.toggleBookmark();
    else if (act === "speak") this.#toggleSpeech();
    else if (act === "settings") {
      this.settings.hidden = !this.settings.hidden;
      // Narrow screens: a sheet from the bottom, in thumb reach.
      this.settings.classList.toggle("sheet", this.reader.getBoundingClientRect().width < 600);
      el.setAttribute("aria-expanded", String(!this.settings.hidden));
      this.#syncSettings();
    } else if (tab) this.openPanel(/** @type {any} */ (tab));
    else if (el.classList.contains("close")) this.closePanel();
    else if (size) this.#stepFont(Number(size));
  }

  /** Narrow screens: close the panel after jumping. */
  #afterJump() {
    if (this.reader.getBoundingClientRect().width < 720) this.panel.hidden = true;
  }

  #onLoad() {
    const book = this.reader.book;
    /** @type {HTMLElement} */ (this.ui.querySelector(".title")).textContent = [book.title, book.author].filter(Boolean).join(" — ");
    this.#renderToc();
    this.#renderPages();
    this.#renderMarks();
    this.#renderNotes();
    this.hideMenu();
    /** @type {HTMLElement} */ (this.ui.querySelector(".results")).replaceChildren();
    /** @type {HTMLElement} */ (this.ui.querySelector(".count")).textContent = "";
    this.input.value = "";
    const searchable = !(book.fixedLayout && book.format !== "epub" && book.format !== "pdf");
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="search"]')).hidden = !searchable;
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-tab="search"]')).hidden = !searchable;
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="speak"]')).hidden = !this.reader.canSpeak;
    /** @type {HTMLElement} */ (this.ui.querySelector(".pdf-colors")).hidden = book.format !== "pdf";
    for (const el of this.ui.querySelectorAll(".settings .reflow")) /** @type {HTMLElement} */ (el).hidden = Boolean(book.fixedLayout);
    // Comics and PDF scroll as one strip; fixed-layout EPUB pages do not.
    /** @type {HTMLElement} */ (this.ui.querySelector(".settings .flow")).hidden = book.fixedLayout && book.format === "epub";
    this.#onSpeech();
    this.#onRelocate();
  }

  #toggleSpeech() {
    if (this.reader.speaking) this.reader.stopSpeaking();
    else this.reader.speak();
  }

  #onSpeech() {
    const on = this.reader.speaking;
    const b = /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="speak"]'));
    b.setAttribute("aria-pressed", String(on));
    b.title = t(on ? "Stop reading (r)" : "Read aloud (r)");
    b.innerHTML = icon(on ? "stop" : "speak");
  }

  #onRelocate() {
    const r = this.reader;
    if (!r.book) return;
    if (this.target && this.noteForm.hidden) this.hideMenu();
    const p = r.progress;
    if (document.activeElement !== r || r.shadowRoot.activeElement !== this.slider) this.slider.value = String(Math.round(p * 1000));
    this.#showPct(p);
    const marked = Boolean(r.bookmarkHere());
    const mark = /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="mark"]'));
    mark.setAttribute("aria-pressed", String(marked));
    mark.querySelector("svg")?.setAttribute("fill", marked ? "currentColor" : "none");
    /** @type {HTMLElement} */ (this.ui.querySelector(".settings .shift")).hidden = !r.canShiftSpreads;
    /** @type {HTMLElement} */ (this.ui.querySelector(".settings .panels")).hidden = !r.canPanelView;
    const path = r.book.sections[r.location.section]?.path;
    let current = null;
    for (const b of this.ui.querySelectorAll(".toc button")) {
      b.classList.remove("current");
      if (!current && /** @type {HTMLElement} */ (b).dataset.href?.split("#")[0] === path) current = b;
    }
    current?.classList.add("current");
    const shown = new Set(r.location.shown ?? []);
    for (const b of this.ui.querySelectorAll(".pages button")) {
      b.classList.toggle("current", shown.has(Number(/** @type {HTMLElement} */ (b).dataset.index)));
    }
  }

  /** Page thumbnails for comics, PDFs and fixed-layout books, loaded as they scroll into view. */
  #renderPages() {
    const pane = /** @type {HTMLElement} */ (this.ui.querySelector(".pages"));
    const tab = /** @type {HTMLElement} */ (this.ui.querySelector('[data-tab="pages"]'));
    const book = this.reader.book;
    this.pagesObserver?.disconnect();
    tab.hidden = !book.fixedLayout;
    pane.replaceChildren();
    if (!book.fixedLayout) return;
    const ol = document.createElement("ol");
    const sizes = book.sizes || [];
    this.pagesObserver = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const b = /** @type {HTMLElement} */ (e.target);
        this.pagesObserver?.unobserve(b);
        this.reader.thumbnail(Number(b.dataset.index)).then((/** @type {string | null} */ url) => {
          if (!url || this.reader.book !== book) return;
          const img = new Image();
          img.alt = "";
          img.src = url;
          b.querySelector(".thumb")?.append(img);
        });
      }
    }, { root: pane, rootMargin: "200px" });
    book.sections.forEach((/** @type {any} */ _, /** @type {number} */ i) => {
      const li = document.createElement("li");
      const b = document.createElement("button");
      b.dataset.index = String(i);
      b.setAttribute("aria-label", `${t("Page")} ${i + 1}`);
      const w = sizes[2 * i];
      const h = sizes[2 * i + 1];
      b.innerHTML = `<span class="thumb"${w && h ? ` style="--ratio:${w / h}"` : ""}></span><small>${i + 1}</small>`;
      b.addEventListener("click", async () => {
        await this.reader.goTo({ section: i });
        this.#afterJump();
      });
      li.append(b);
      ol.append(li);
      this.pagesObserver?.observe(b);
    });
    pane.append(ol);
  }

  /** @param {number} p */
  #showPct(p) {
    const loc = this.reader.location;
    const pct = /** @type {HTMLElement} */ (this.ui.querySelector(".pct"));
    if (loc.shown) {
      const n = this.reader.book.sections.length;
      pct.textContent = `${Math.round(p * (n - 1)) + 1} / ${n}`;
    } else {
      pct.textContent = `${Math.round(p * 100)}%`;
    }
  }

  #renderToc() {
    const pane = /** @type {HTMLElement} */ (this.ui.querySelector(".toc"));
    const toc = this.reader.book.toc;
    if (!toc.length) {
      pane.innerHTML = `<p class="empty">${t("This book has no table of contents.")}</p>`;
      return;
    }
    /** @param {any[]} items */
    const list = (items) => {
      const ol = document.createElement("ol");
      for (const t of items) {
        const li = document.createElement("li");
        const b = document.createElement("button");
        b.textContent = t.label;
        b.dataset.href = t.href;
        if (t.href) {
          b.addEventListener("click", async () => {
            await this.reader.goTo(t.href);
            this.#afterJump();
          });
        } else {
          b.disabled = true;
        }
        li.append(b);
        if (t.children?.length) li.append(list(t.children));
        ol.append(li);
      }
      return ol;
    };
    pane.replaceChildren(list(toc));
  }

  #renderMarks() {
    const pane = /** @type {HTMLElement} */ (this.ui.querySelector(".marks"));
    const marks = this.reader.bookmarks;
    if (!marks.length) {
      pane.innerHTML = `<p class="empty">${t("No bookmarks yet. Press the bookmark button or “b” to add one.")}</p>`;
    } else {
      const ol = document.createElement("ol");
      for (const m of marks) {
        const li = document.createElement("li");
        const row = document.createElement("div");
        const go = document.createElement("button");
        go.className = "go";
        go.textContent = m.label;
        const when = document.createElement("small");
        when.textContent = [m.note, new Date(m.created).toLocaleDateString()].filter(Boolean).join(" · ");
        go.append(when);
        go.addEventListener("click", async () => {
          await this.reader.goTo(m.position);
          this.#afterJump();
        });
        const del = document.createElement("button");
        del.setAttribute("aria-label", t("Remove bookmark"));
        del.innerHTML = icon("close");
        del.addEventListener("click", () => this.reader.removeBookmark(m.id));
        row.append(go, del);
        li.append(row);
        ol.append(li);
      }
      pane.replaceChildren(ol);
    }
    this.#onRelocate();
  }

  // ---- Selection menu and highlights ----

  /** @param {{ text: string, rect: any, highlight?: any }} target */
  #showMenu(target) {
    this.target = target;
    const h = target.highlight;
    const $$ = (/** @type {string} */ sel) => /** @type {HTMLElement} */ (this.menu.querySelector(sel));
    for (const b of this.menu.querySelectorAll(".swatch")) {
      b.setAttribute("aria-pressed", String(Boolean(h) && /** @type {HTMLElement} */ (b).dataset.color === h.color));
    }
    $$('[data-sel="note"]').setAttribute("aria-label", t(h?.note ? "Edit note" : "Add note"));
    $$('[data-sel="search"]').hidden = Boolean(h);
    $$('[data-sel="lookup"]').hidden = Boolean(h) || !this.reader.getAttribute("dictionary-url");
    $$('[data-sel="share"]').hidden = Boolean(h) || typeof navigator.share !== "function";
    $$('[data-sel="remove"]').hidden = !h;
    $$(".tools").hidden = false;
    this.noteForm.hidden = true;
    this.menu.hidden = false;
    this.#placeMenu();
  }

  /** Puts the menu above the text (below when there is no room), inside the reader. */
  #placeMenu() {
    const rect = this.target?.rect;
    if (!rect) return;
    const W = this.reader.clientWidth;
    const H = this.reader.clientHeight;
    const w = this.menu.offsetWidth;
    const h = this.menu.offsetHeight;
    const x = Math.min(Math.max(8, rect.x + rect.width / 2 - w / 2), Math.max(8, W - w - 8));
    let y = rect.y - h - 10;
    if (y < 8) y = rect.y + rect.height + 10;
    y = Math.min(Math.max(8, y), Math.max(8, H - h - 8));
    this.menu.style.left = `${x}px`;
    this.menu.style.top = `${y}px`;
  }

  hideMenu() {
    if (!this.menu) return;
    this.menu.hidden = true;
    this.noteForm.hidden = true;
    this.target = null;
  }

  /** @param {HTMLElement} el */
  async #onMenu(el) {
    const t = this.target;
    if (!t) return;
    const r = this.reader;
    const { color, sel } = el.dataset;
    if (color) {
      if (t.highlight) {
        await r.updateHighlight(t.highlight.id, { color });
        this.hideMenu();
      } else {
        await this.#highlight(color);
      }
    } else if (sel === "note") {
      // A note belongs to a highlight: make one first for plain selected text.
      const h = t.highlight ?? (await r.addHighlight());
      if (!h) return this.hideMenu();
      this.#showMenu({ ...t, highlight: h });
      this.menu.querySelector(".tools")?.setAttribute("hidden", "");
      this.noteForm.hidden = false;
      this.noteText.value = h.note ?? "";
      this.#placeMenu();
      this.noteText.focus();
    } else if (sel === "cancel") {
      this.hideMenu();
      r.focus();
    } else if (sel === "copy") {
      await navigator.clipboard?.writeText(t.text).catch(() => {});
      this.hideMenu();
    } else if (sel === "search") {
      r.clearSelection();
      this.hideMenu();
      this.openPanel("search");
      this.input.value = t.text.slice(0, 100);
      this.#runSearch();
    } else if (sel === "lookup") {
      const tpl = r.getAttribute("dictionary-url") || "";
      const url = tpl.includes("{text}") ? tpl.replace("{text}", encodeURIComponent(t.text)) : tpl + encodeURIComponent(t.text);
      open(url, "_blank", "noopener");
      this.hideMenu();
    } else if (sel === "share") {
      const title = r.book?.title || "";
      await navigator.share?.({ text: title ? `“${t.text}” — ${title}` : t.text }).catch(() => {});
      this.hideMenu();
    } else if (sel === "remove" && t.highlight) {
      await r.removeHighlight(t.highlight.id);
      this.hideMenu();
      r.focus();
    }
  }

  /** Highlights the selection. @param {string} color */
  async #highlight(color) {
    await this.reader.addHighlight({ color });
    this.hideMenu();
    this.reader.focus();
  }

  async #saveNote() {
    const t = this.target;
    if (!t) return;
    const note = this.noteText.value.trim();
    if (t.highlight) await this.reader.updateHighlight(t.highlight.id, { note });
    this.hideMenu();
    this.reader.focus();
  }

  #renderNotes() {
    const pane = /** @type {HTMLElement} */ (this.ui.querySelector(".notes"));
    const tab = /** @type {HTMLElement} */ (this.ui.querySelector('[data-tab="notes"]'));
    const book = this.reader.book;
    tab.hidden = !book || book.fixedLayout;
    const list = this.reader.highlights;
    if (!list.length) {
      pane.innerHTML = `<p class="empty">${t("No highlights yet. Select text to highlight it or add a note.")}</p>`;
      return;
    }
    const labels = this.#sectionLabels();
    const ol = document.createElement("ol");
    for (const h of list) {
      const li = document.createElement("li");
      const row = document.createElement("div");
      const go = document.createElement("button");
      go.className = "go";
      go.style.setProperty("--c", SWATCHES[/** @type {keyof typeof SWATCHES} */ (h.color)] ?? SWATCHES.yellow);
      const quote = document.createElement("span");
      quote.className = "quote";
      quote.textContent = h.text;
      go.append(quote);
      if (h.note) {
        const memo = document.createElement("span");
        memo.className = "memo";
        memo.textContent = h.note;
        go.append(memo);
      }
      const where = document.createElement("small");
      where.textContent = [labels[h.section], new Date(h.created).toLocaleDateString()].filter(Boolean).join(" · ");
      go.append(where);
      go.addEventListener("click", async () => {
        await this.reader.goTo(h.position);
        this.#afterJump();
      });
      const del = document.createElement("button");
      del.setAttribute("aria-label", t("Remove highlight"));
      del.innerHTML = icon("close");
      del.addEventListener("click", () => this.reader.removeHighlight(h.id));
      row.append(go, del);
      li.append(row);
      ol.append(li);
    }
    pane.replaceChildren(ol);
  }

  async #runSearch() {
    const q = this.input.value.trim();
    const results = /** @type {HTMLElement} */ (this.ui.querySelector(".results"));
    const count = /** @type {HTMLElement} */ (this.ui.querySelector(".count"));
    results.replaceChildren();
    if (!q) {
      this.reader.clearSearch();
      count.textContent = "";
      return;
    }
    count.textContent = t("Searching…");
    const t0 = performance.now();
    const hits = await this.reader.search(q, { limit: 500 });
    const ms = Math.round(performance.now() - t0);
    count.textContent = hits.length
      ? `${hits.length >= 500 ? "500+" : hits.length} ${t("results")} (${ms} ms)`
      : t("No results");
    const labels = this.#sectionLabels();
    for (const h of hits) {
      const li = document.createElement("li");
      const b = document.createElement("button");
      const where = document.createElement("small");
      where.textContent = labels[h.section] ?? `${h.section + 1}`;
      const text = document.createElement("span");
      const mark = document.createElement("mark");
      mark.textContent = h.match;
      text.append(`…${h.before}`, mark, `${h.after}…`);
      b.append(where, text);
      b.addEventListener("click", async () => {
        await this.reader.goTo(h);
        this.#afterJump();
      });
      li.append(b);
      results.append(li);
    }
  }

  /** The nearest preceding TOC label for each section. */
  #sectionLabels() {
    const book = this.reader.book;
    /** @type {Map<string, string>} */
    const first = new Map();
    /** @param {any[]} items */
    const walk = (items) => {
      for (const t of items) {
        const path = t.href?.split("#")[0];
        if (path && !first.has(path)) first.set(path, t.label);
        walk(t.children ?? []);
      }
    };
    walk(book.toc);
    /** @type {string[]} */
    const labels = [];
    let last = "";
    book.sections.forEach((/** @type {any} */ s, /** @type {number} */ i) => {
      last = first.get(s.path) ?? last;
      labels[i] = last;
    });
    return labels;
  }

  #syncSettings() {
    for (const sel of this.ui.querySelectorAll("select[data-attr]")) {
      const s = /** @type {HTMLSelectElement} */ (sel);
      s.value = this.reader.getAttribute(s.dataset.attr || "") || "";
    }
    /** @type {HTMLElement} */ (this.ui.querySelector(".size")).textContent = `${this.#fontSize()}%`;
    /** @type {HTMLSelectElement} */ (this.ui.querySelector("select[data-shift]")).value = this.reader.spreadShift ? "1" : "";
    /** @type {HTMLInputElement} */ (this.ui.querySelector("input[data-panels]")).checked = this.reader.panelView;
  }

  #fontSize() {
    const v = parseFloat(this.reader.getAttribute("font-size") || "100");
    return Number.isFinite(v) ? v : 100;
  }

  /** @param {number} dir */
  #stepFont(dir) {
    const cur = this.#fontSize();
    const next = dir > 0 ? FONT_SIZES.find((s) => s > cur) : [...FONT_SIZES].reverse().find((s) => s < cur);
    if (!next) return;
    next === 100 ? this.reader.removeAttribute("font-size") : this.reader.setAttribute("font-size", `${next}%`);
    this.#syncSettings();
  }
}
