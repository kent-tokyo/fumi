// @ts-check
/**
 * Built-in reader chrome for <fumi-reader controls>: a toolbar shown by
 * tapping the middle of the page, a side panel with the table of contents,
 * bookmarks and search, a position slider and display settings.
 *
 * It only uses the reader's public API, so it doubles as an example for
 * embedders who build their own UI.
 */

const ICONS = {
  toc: '<path d="M4 6h16M4 12h16M4 18h10"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>',
  mark: '<path d="M7 4h10v16l-5-4-5 4z"/>',
  settings: '<path d="M4 18l5-12 5 12M5.8 14h6.4M15 18l3-7 3 7M15.9 16h4.2"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  speak: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="1.5"/>',
};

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
.title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; padding: 0 4px; }
.slider { flex: 1; min-width: 0; accent-color: var(--fumi-color, #111); }
.pct { min-width: 7em; text-align: end; color: var(--fumi-muted, #888); font-variant-numeric: tabular-nums; }
.panel { position: absolute; top: 0; bottom: 0; left: 0; width: min(360px, 88%); z-index: 3; display: flex; flex-direction: column;
  background: var(--ui-bg); border-right: 1px solid var(--ui-line); box-shadow: 4px 0 24px rgba(0,0,0,.12); }
.panel[hidden], .settings[hidden] { display: none; }
.tabs { display: flex; gap: 2px; padding: 6px; border-bottom: 1px solid var(--ui-line); }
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
.pages small { color: var(--fumi-muted, #888); font-variant-numeric: tabular-nums; }
.toc button.current { font-weight: 700; }
.marks li > div { display: flex; align-items: start; }
.marks .go { flex: 1; min-width: 0; }
.marks small, .results small { display: block; color: var(--fumi-muted, #888); }
.empty { color: var(--fumi-muted, #888); padding: 12px 8px; }
.search form { display: flex; gap: 6px; padding: 4px 2px 8px; }
.search input { flex: 1; min-width: 0; padding: 7px 9px; border: 1px solid var(--ui-line); border-radius: 6px; background: var(--fumi-background, #fff); }
.count { color: var(--fumi-muted, #888); padding: 0 8px 6px; }
.results mark { background: rgba(255, 196, 0, .55); color: inherit; border-radius: 2px; }
.settings { position: absolute; top: 48px; right: 8px; z-index: 3; width: 260px; padding: 12px; display: grid; gap: 10px;
  background: var(--ui-bg); border: 1px solid var(--ui-line); border-radius: 10px; box-shadow: 0 8px 24px rgba(0,0,0,.15); }
.settings label { display: grid; grid-template-columns: 6.5em 1fr; align-items: center; gap: 8px; }
.settings .row { display: flex; align-items: center; gap: 6px; }
.settings .size { min-width: 3.5em; text-align: center; font-variant-numeric: tabular-nums; }
.settings label[hidden] { display: none; }
:host([data-format="pdf"][data-theme="dark"]:not([pdf-colors="original"])) .pages .thumb img { filter: var(--fumi-pdf-dark-filter, invert(0.9) hue-rotate(180deg)); }
:host([data-format="pdf"][data-theme="sepia"]:not([pdf-colors="original"])) .pages .thumb img { mix-blend-mode: multiply; }
.settings select { padding: 4px; border-radius: 6px; border: 1px solid var(--ui-line); background: var(--fumi-background, #fff); }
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
    const ui = document.createElement("div");
    ui.className = "ui";
    ui.setAttribute("part", "controls");
    ui.innerHTML = `<style>${STYLE}</style>
<div class="bar top" part="toolbar">
  <button data-act="toc" title="Contents (t)" aria-label="Contents">${icon("toc")}</button>
  <span class="title"></span>
  <button data-act="search" title="Search (/)" aria-label="Search">${icon("search")}</button>
  <button data-act="speak" title="Read aloud (r)" aria-label="Read aloud" aria-pressed="false">${icon("speak")}</button>
  <button data-act="mark" title="Bookmark (b)" aria-label="Bookmark" aria-pressed="false">${icon("mark")}</button>
  <button data-act="settings" title="Display" aria-label="Display settings" aria-expanded="false">${icon("settings")}</button>
</div>
<div class="bar bottom">
  <input class="slider" type="range" min="0" max="1000" value="0" aria-label="Position in book">
  <span class="pct"></span>
</div>
<div class="panel" hidden role="dialog" aria-label="Contents">
  <div class="tabs" role="tablist">
    <button role="tab" data-tab="toc">Contents</button>
    <button role="tab" data-tab="pages" hidden>Pages</button>
    <button role="tab" data-tab="marks">Bookmarks</button>
    <button role="tab" data-tab="search">Search</button>
    <button class="close" aria-label="Close">${icon("close")}</button>
  </div>
  <div class="pane toc" data-pane="toc"></div>
  <div class="pane pages" data-pane="pages"></div>
  <div class="pane marks" data-pane="marks"></div>
  <div class="pane search" data-pane="search">
    <form><input type="search" placeholder="Search this book" aria-label="Search this book" enterkeyhint="search"></form>
    <div class="count" aria-live="polite"></div>
    <ol class="results"></ol>
  </div>
</div>
<div class="settings" hidden role="dialog" aria-label="Display settings">
  <label>Text size <span class="row"><button data-size="-1" aria-label="Smaller">A−</button><span class="size">100%</span><button data-size="1" aria-label="Larger">A+</button></span></label>
  <label>Writing <select data-attr="writing-mode"><option value="">As the book</option><option value="vertical">Vertical</option><option value="horizontal">Horizontal</option></select></label>
  <label>Pages <select data-attr="spread"><option value="">Auto</option><option value="single">One page</option><option value="double">Two pages</option></select></label>
  <label>Theme <select data-attr="theme"><option value="">Light</option><option value="sepia">Sepia</option><option value="dark">Dark</option><option value="auto">System</option></select></label>
  <label class="pdf-colors" hidden>PDF colors <select data-attr="pdf-colors"><option value="">Match theme</option><option value="original">Original</option></select></label>
  <label>Turn <select data-attr="animation"><option value="">Slide</option><option value="none">None</option></select></label>
  <label>Voice speed <select data-attr="speech-rate"><option value="0.8">0.8×</option><option value="">1×</option><option value="1.25">1.25×</option><option value="1.5">1.5×</option><option value="2">2×</option></select></label>
</div>`;
    root.append(ui);
    this.ui = ui;
    /** @param {string} sel */
    const $ = (sel) => /** @type {HTMLElement} */ (ui.querySelector(sel));
    this.panel = $(".panel");
    this.settings = $(".settings");
    this.slider = /** @type {HTMLInputElement} */ ($(".slider"));
    this.input = /** @type {HTMLInputElement} */ ($(".search input"));

    ui.addEventListener("click", (e) => this.#onClick(e));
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
    reader.addEventListener("fumi-load", () => this.#onLoad());
    reader.addEventListener("fumi-relocate", () => this.#onRelocate());
    reader.addEventListener("fumi-bookmarks", () => this.#renderMarks());
    reader.addEventListener("fumi-speech", () => this.#onSpeech());
    if (reader.book) this.#onLoad();
  }

  /** Shows or hides the toolbars. @param {boolean} [open] */
  toggle(open) {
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
      case "Escape":
        if (!this.panel.hidden || !this.settings.hidden || this.reader.hasAttribute("data-ui-open")) {
          this.#closeAll();
          return "handled";
        }
        return "";
      default:
        return "";
    }
  }

  /** Opens the side panel on a tab. @param {"toc" | "pages" | "marks" | "search"} tab */
  openPanel(tab) {
    this.settings.hidden = true;
    this.panel.hidden = false;
    for (const b of this.panel.querySelectorAll("[data-tab]")) {
      b.setAttribute("aria-selected", String(/** @type {HTMLElement} */ (b).dataset.tab === tab));
      b.setAttribute("aria-pressed", String(/** @type {HTMLElement} */ (b).dataset.tab === tab));
    }
    for (const p of this.panel.querySelectorAll("[data-pane]")) {
      /** @type {HTMLElement} */ (p).hidden = /** @type {HTMLElement} */ (p).dataset.pane !== tab;
    }
    if (tab === "search") this.input.focus();
    else if (tab === "toc") this.panel.querySelector(".toc .current")?.scrollIntoView({ block: "center" });
    else if (tab === "pages") this.panel.querySelector(".pages .current")?.scrollIntoView({ block: "center" });
  }

  closePanel() {
    this.panel.hidden = true;
    this.reader.focus();
  }

  #closeAll() {
    this.panel.hidden = true;
    this.settings.hidden = true;
    this.toggle(false);
    this.reader.focus();
  }

  /** @param {MouseEvent} e */
  #onClick(e) {
    const el = /** @type {HTMLElement} */ (e.target).closest("button");
    if (!el) return;
    const { act, tab, size } = el.dataset;
    if (act === "toc") this.panel.hidden ? this.openPanel("toc") : this.closePanel();
    else if (act === "search") this.openPanel("search");
    else if (act === "mark") this.reader.toggleBookmark();
    else if (act === "speak") this.#toggleSpeech();
    else if (act === "settings") {
      this.settings.hidden = !this.settings.hidden;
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
    /** @type {HTMLElement} */ (this.ui.querySelector(".results")).replaceChildren();
    /** @type {HTMLElement} */ (this.ui.querySelector(".count")).textContent = "";
    this.input.value = "";
    const searchable = !(book.fixedLayout && book.format !== "epub" && book.format !== "pdf");
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="search"]')).hidden = !searchable;
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-tab="search"]')).hidden = !searchable;
    /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="speak"]')).hidden = !this.reader.canSpeak;
    /** @type {HTMLElement} */ (this.ui.querySelector(".pdf-colors")).hidden = book.format !== "pdf";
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
    b.title = on ? "Stop reading (r)" : "Read aloud (r)";
    b.innerHTML = icon(on ? "stop" : "speak");
  }

  #onRelocate() {
    const r = this.reader;
    if (!r.book) return;
    const p = r.progress;
    if (document.activeElement !== r || r.shadowRoot.activeElement !== this.slider) this.slider.value = String(Math.round(p * 1000));
    this.#showPct(p);
    const marked = Boolean(r.bookmarkHere());
    const mark = /** @type {HTMLElement} */ (this.ui.querySelector('[data-act="mark"]'));
    mark.setAttribute("aria-pressed", String(marked));
    mark.querySelector("svg")?.setAttribute("fill", marked ? "currentColor" : "none");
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
      b.setAttribute("aria-label", `Page ${i + 1}`);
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
      pane.innerHTML = `<p class="empty">This book has no table of contents.</p>`;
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
      pane.innerHTML = `<p class="empty">No bookmarks yet. Press the bookmark button or “b” to add one.</p>`;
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
        del.setAttribute("aria-label", "Remove bookmark");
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
    count.textContent = "Searching…";
    const t0 = performance.now();
    const hits = await this.reader.search(q, { limit: 500 });
    const ms = Math.round(performance.now() - t0);
    count.textContent = hits.length
      ? `${hits.length >= 500 ? "500+" : hits.length} results (${ms} ms)`
      : "No results";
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
