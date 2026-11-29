// @ts-check
/**
 * <fumi-reader>: an embeddable e-book reader.
 *
 * Parsing and conversion run in Rust/WebAssembly inside a Web Worker; this
 * file only moves pages around. Each section is shown in a sandboxed iframe
 * (scripts disabled) and paginated with CSS multi-column layout: columns run
 * left/right for horizontal text and top/bottom for vertical text, so pages
 * always break between lines.
 *
 * Attributes: src, writing-mode ("vertical" | "horizontal"), font-size (CSS
 * length or percentage), no-status.
 * Events: fumi-load, fumi-relocate, fumi-error.
 */

const XHTML_NS = "http://www.w3.org/1999/xhtml";
const XLINK_NS = "http://www.w3.org/1999/xlink";
const WORKER_URL = new URL("./worker.js", import.meta.url);

function createWorker() {
  // Module workers must be same-origin. When this file is served from a CDN,
  // start the worker from a same-origin blob that imports the real module.
  if (WORKER_URL.origin === location.origin) {
    return new Worker(WORKER_URL, { type: "module" });
  }
  const boot = new Blob([`import ${JSON.stringify(WORKER_URL.href)};`], { type: "text/javascript" });
  return new Worker(URL.createObjectURL(boot), { type: "module" });
}

class Rpc {
  /** @param {Worker} worker */
  constructor(worker) {
    this.worker = worker;
    this.seq = 0;
    /** @type {Map<number, {resolve: (v: any) => void, reject: (e: Error) => void}>} */
    this.pending = new Map();
    worker.onmessage = (e) => {
      const { id, ok, value, error } = e.data;
      const p = this.pending.get(id);
      if (!p) return;
      this.pending.delete(id);
      ok ? p.resolve(value) : p.reject(new Error(error));
    };
  }

  /** @param {string} type @param {object} msg @param {Transferable[]} [transfer] */
  call(type, msg = {}, transfer = []) {
    const id = ++this.seq;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.worker.postMessage({ id, type, ...msg }, transfer);
    });
  }
}

// Space between page columns. It is never on screen (the viewport is one
// column wide) but keeps glyph overhang, such as the tail of a "j" that
// starts a line, from bleeding into the neighbouring page.
const GAP = 64;

const STYLE = `
:host { display: block; position: relative; overflow: hidden; height: 100%; min-height: 240px;
  background: var(--fumi-background, #fff); color: var(--fumi-color, #111); outline: none; }
.page { position: absolute; inset: var(--fumi-margin, 32px 40px); }
iframe { border: 0; width: 100%; height: 100%; display: block; background: transparent; }
.status { position: absolute; inset: auto 0 8px 0; text-align: center; pointer-events: none;
  font: 12px/1 system-ui, sans-serif; color: var(--fumi-muted, #888); }
:host([no-status]) .status { display: none; }
`;

const ABSOLUTE = /^(?:[a-z][a-z0-9+.-]*:|#|\/\/)/i;
const CSS_URL = /url\(\s*(['"]?)([^'")]+)\1\s*\)|@import\s+(['"])([^'"]+)\3/g;

export class FumiReader extends HTMLElement {
  static observedAttributes = ["src", "writing-mode", "font-size"];

  #rpc = /** @type {Rpc | null} */ (null);
  #book = /** @type {any} */ (null);
  #section = 0;
  #page = 0;
  #pages = 1;
  #vertical = false;
  #rtlColumns = false;
  #token = 0;
  #docUrl = "";
  /** @type {Map<string, Promise<string>>} resource path -> blob URL */
  #urls = new Map();
  #lastWheel = 0;
  #resize = /** @type {ResizeObserver | null} */ (null);

  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${STYLE}</style><div class="page"><iframe sandbox="allow-same-origin" title="book"></iframe></div><div class="status" part="status"></div>`;
    this.iframe = /** @type {HTMLIFrameElement} */ (root.querySelector("iframe"));
    this.status = /** @type {HTMLElement} */ (root.querySelector(".status"));
    this.tabIndex = 0;
    this.addEventListener("keydown", (e) => this.#onKey(e));
  }

  connectedCallback() {
    this.#resize = new ResizeObserver(() => this.#relayout());
    this.#resize.observe(this);
  }

  disconnectedCallback() {
    this.#resize?.disconnect();
    this.#rpc?.worker.terminate();
    this.#rpc = null;
    this.#clearUrls();
  }

  /** @param {string} name @param {string | null} old @param {string | null} value */
  attributeChangedCallback(name, old, value) {
    if (old === value) return;
    if (name === "src" && value) this.open(value).catch(() => {});
    else if (this.#book) this.#relayout();
  }

  /** Metadata of the open book (title, author, direction, toc…). */
  get book() {
    return this.#book;
  }

  /** Current position: section index, page within the section and page count. */
  get location() {
    return { section: this.#section, page: this.#page, pages: this.#pages };
  }

  /**
   * Opens a book from a URL, Blob/File, ArrayBuffer or typed array.
   * @param {string | URL | Blob | ArrayBuffer | ArrayBufferView} source
   * @param {{ format?: string }} [options] format: "epub" | "aozora-zip" | "text"
   */
  async open(source, options = {}) {
    try {
      let bytes;
      if (typeof source === "string" || source instanceof URL) {
        const res = await fetch(source);
        if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
        bytes = await res.arrayBuffer();
      } else if (source instanceof Blob) {
        bytes = await source.arrayBuffer();
      } else if (ArrayBuffer.isView(source)) {
        bytes = source.buffer.slice(source.byteOffset, source.byteOffset + source.byteLength);
      } else {
        bytes = source.slice(0);
      }
      this.#rpc ??= new Rpc(createWorker());
      this.#clearUrls();
      this.#book = await this.#rpc.call("open", { bytes, format: options.format }, [bytes]);
      const first = this.#book.sections.findIndex((/** @type {any} */ s) => s.linear);
      await this.#render(Math.max(0, first), 0);
      this.dispatchEvent(new CustomEvent("fumi-load", { detail: this.#book }));
    } catch (err) {
      this.dispatchEvent(new CustomEvent("fumi-error", { detail: err }));
      throw err;
    }
  }

  /** Turns to the next page (or the start of the next section). */
  async next() {
    if (!this.#book) return;
    if (this.#page + 1 < this.#pages) return this.#show(this.#page + 1);
    const s = this.#step(this.#section, 1);
    if (s >= 0) await this.#render(s, 0);
  }

  /** Turns to the previous page (or the end of the previous section). */
  async prev() {
    if (!this.#book) return;
    if (this.#page > 0) return this.#show(this.#page - 1);
    const s = this.#step(this.#section, -1);
    if (s >= 0) await this.#render(s, "last");
  }

  /**
   * Goes to a section and page, or to a path such as a TOC entry's href.
   * @param {{ section: number, page?: number } | string} target
   */
  async goTo(target) {
    if (!this.#book) return;
    if (typeof target === "string") {
      // TOC hrefs are full paths inside the book.
      const { section, fragment } = await this.#call("locate", { base: "", href: target });
      if (section >= 0) await this.#render(section, 0, fragment);
      return;
    }
    await this.#render(target.section, target.page ?? 0);
  }

  /** @param {number} from @param {number} dir */
  #step(from, dir) {
    const sections = this.#book.sections;
    for (let i = from + dir; i >= 0 && i < sections.length; i += dir) {
      if (sections[i].linear) return i;
    }
    return -1;
  }

  /** @param {string} type @param {object} msg */
  #call(type, msg) {
    if (!this.#rpc) throw new Error("no book is open");
    return this.#rpc.call(type, msg);
  }

  /**
   * @param {number} index
   * @param {number | "last"} page
   * @param {string} [fragment]
   */
  async #render(index, page, fragment = "") {
    const token = ++this.#token;
    const { html, path } = await this.#call("section", { index });
    const { text, type } = await this.#prepare(html, path);
    if (token !== this.#token) return;

    const url = URL.createObjectURL(new Blob([text], { type }));
    await new Promise((resolve) => {
      this.iframe.onload = resolve;
      this.iframe.src = url;
    });
    if (this.#docUrl) URL.revokeObjectURL(this.#docUrl);
    this.#docUrl = url;
    if (token !== this.#token) return;

    const doc = /** @type {Document} */ (this.iframe.contentDocument);
    await Promise.race([doc.fonts?.ready, new Promise((r) => setTimeout(r, 1500))]);
    await Promise.all(
      [...doc.images].map((img) => (img.complete ? null : img.decode().catch(() => {}))),
    );
    this.#section = index;
    this.#layout();
    this.#wire(doc);

    let p = page === "last" ? this.#pages - 1 : page;
    const target = fragment ? doc.getElementById(fragment) : null;
    if (target) p = this.#pageOf(target);
    this.#show(p);
  }

  /**
   * Rewrites a content document so that it can be shown from a blob URL:
   * scripts removed, resources replaced by blob URLs, layout style added.
   * @param {string} html
   * @param {string} path
   */
  async #prepare(html, path) {
    let type = "application/xhtml+xml";
    let doc = new DOMParser().parseFromString(html, type);
    if (doc.getElementsByTagName("parsererror").length) {
      type = "text/html";
      doc = new DOMParser().parseFromString(html, type);
    }
    for (const s of [...doc.getElementsByTagName("script")]) s.remove();

    /** @type {Promise<void>[]} */
    const jobs = [];
    /** @param {Element} el @param {string} attr @param {string | null} [ns] */
    const rewrite = (el, attr, ns = null) => {
      const href = ns ? el.getAttributeNS(ns, attr) : el.getAttribute(attr);
      if (!href || ABSOLUTE.test(href)) return;
      jobs.push(
        this.#resourceUrl(path, href).then((u) => {
          if (!u) return;
          ns ? el.setAttributeNS(ns, attr, u) : el.setAttribute(attr, u);
        }),
      );
    };
    for (const el of doc.querySelectorAll("[src]")) rewrite(el, "src");
    for (const el of doc.querySelectorAll("link[href]")) {
      if (/stylesheet/i.test(el.getAttribute("rel") || "")) rewrite(el, "href");
    }
    for (const el of doc.getElementsByTagNameNS("http://www.w3.org/2000/svg", "image")) {
      if (el.hasAttributeNS(XLINK_NS, "href")) rewrite(el, "href", XLINK_NS);
      else rewrite(el, "href");
    }
    for (const el of doc.getElementsByTagName("style")) {
      const css = el.textContent || "";
      jobs.push(this.#rewriteCss(css, path).then((c) => void (el.textContent = c)));
    }
    await Promise.all(jobs);

    const head = doc.head || doc.documentElement.insertBefore(doc.createElementNS(XHTML_NS, "head"), doc.documentElement.firstChild);
    const style = doc.createElementNS(XHTML_NS, "style");
    style.setAttribute("id", "fumi-layout");
    head.appendChild(style);

    const text =
      type === "text/html"
        ? `<!DOCTYPE html>\n${doc.documentElement.outerHTML}`
        : new XMLSerializer().serializeToString(doc);
    return { text, type };
  }

  /** @param {string} base @param {string} href @returns {Promise<string>} */
  #resourceUrl(base, href) {
    const key = `${base}\n${href}`;
    let url = this.#urls.get(key);
    if (!url) {
      url = this.#call("resource", { base, href }).then(async (res) => {
        if (!res) return "";
        if (res.type === "text/css") {
          const css = await this.#rewriteCss(new TextDecoder().decode(res.bytes), res.path);
          return URL.createObjectURL(new Blob([css], { type: "text/css" }));
        }
        return URL.createObjectURL(new Blob([res.bytes], { type: res.type }));
      });
      this.#urls.set(key, url);
    }
    return url;
  }

  /** @param {string} css @param {string} base */
  async #rewriteCss(css, base) {
    /** @type {Map<string, string>} */
    const found = new Map();
    for (const m of css.matchAll(CSS_URL)) {
      const href = m[2] ?? m[4];
      if (href && !ABSOLUTE.test(href)) found.set(href, "");
    }
    await Promise.all([...found.keys()].map(async (h) => found.set(h, await this.#resourceUrl(base, h))));
    return css.replace(CSS_URL, (all, _q, u, _q2, imp) => {
      const href = u ?? imp;
      const blob = found.get(href);
      if (!blob) return all;
      return u !== undefined ? `url("${blob}")` : `@import "${blob}"`;
    });
  }

  /** Applies pagination styles and measures the page count. */
  #layout() {
    const doc = this.iframe.contentDocument;
    if (!doc) return;
    const style = /** @type {HTMLStyleElement | null} */ (doc.getElementById("fumi-layout"));
    if (!style) return;
    // Snap the viewport to whole pixels: a fractional width would let a
    // sliver of the next column show at the edge.
    this.iframe.style.width = this.iframe.style.height = "";
    const rect = this.iframe.getBoundingClientRect();
    const W = Math.floor(rect.width);
    const H = Math.floor(rect.height);
    this.iframe.style.width = `${W}px`;
    this.iframe.style.height = `${H}px`;

    let css = "";
    const mode = this.getAttribute("writing-mode");
    if (mode === "vertical") css += "html, body { writing-mode: vertical-rl !important; }\n";
    if (mode === "horizontal") css += "html, body { writing-mode: horizontal-tb !important; }\n";
    const size = this.getAttribute("font-size");
    if (size) css += `html { font-size: ${size} !important; }\n`;
    style.textContent = css;

    // Paginate on the root: give it the body's writing mode so that the
    // columns run along the body's inline axis.
    const body = doc.body || doc.documentElement;
    const wm = getComputedStyle(body).writingMode;
    this.#vertical = wm.startsWith("vertical") || wm.startsWith("sideways");
    this.#rtlColumns = !this.#vertical && getComputedStyle(body).direction === "rtl";
    css += `html { writing-mode: ${wm} !important; margin: 0 !important; padding: 0 !important;
  width: ${W}px !important; height: ${H}px !important; overflow: hidden !important;
  column-width: ${this.#vertical ? H : W}px !important; column-gap: ${GAP}px !important; column-fill: auto !important; }
body { margin: 0 !important; }
img, svg, video { max-width: ${W}px; max-height: ${H}px; object-fit: contain; }\n`;
    style.textContent = css;

    const root = /** @type {Element} */ (doc.scrollingElement || doc.documentElement);
    const extent = this.#vertical ? root.scrollHeight : root.scrollWidth;
    this.#pages = Math.max(1, Math.round((extent + GAP) / ((this.#vertical ? H : W) + GAP)));
    this.#host = { W, H };
  }

  #host = { W: 1, H: 1 };

  /** @param {Element} el */
  #pageOf(el) {
    const win = /** @type {Window} */ (this.iframe.contentWindow);
    const r = el.getBoundingClientRect();
    const { W, H } = this.#host;
    const p = this.#vertical
      ? Math.floor((r.top + win.scrollY) / (H + GAP))
      : Math.floor(Math.abs(r.left + win.scrollX) / (W + GAP));
    return Math.min(this.#pages - 1, Math.max(0, p));
  }

  /** @param {number} page */
  #show(page) {
    const win = this.iframe.contentWindow;
    if (!win) return;
    this.#page = Math.min(this.#pages - 1, Math.max(0, page));
    const { W, H } = this.#host;
    if (this.#vertical) win.scrollTo({ top: this.#page * (H + GAP), left: 0, behavior: "instant" });
    else win.scrollTo({ left: (this.#rtlColumns ? -1 : 1) * this.#page * (W + GAP), top: 0, behavior: "instant" });
    const n = this.#book.sections.length;
    this.status.textContent = `${this.#page + 1} / ${this.#pages}` + (n > 1 ? ` · ${this.#section + 1} / ${n}` : "");
    this.dispatchEvent(new CustomEvent("fumi-relocate", { detail: this.location }));
  }

  #relayout() {
    if (!this.#book || !this.iframe.contentDocument) return;
    const fraction = this.#pages > 1 ? this.#page / this.#pages : 0;
    this.#layout();
    this.#show(Math.round(fraction * this.#pages));
  }

  /** Wires input handlers inside the content document. @param {Document} doc */
  #wire(doc) {
    doc.addEventListener("keydown", (e) => this.#onKey(e));
    doc.addEventListener("click", (e) => {
      const link = /** @type {Element} */ (e.target).closest?.("a[href]");
      if (link) {
        e.preventDefault();
        const href = link.getAttribute("href") || "";
        if (!/^[a-z][a-z0-9+.-]*:/i.test(href)) this.#follow(href);
        return;
      }
      const x = e.clientX / this.#host.W;
      if (x < 1 / 3) this.#turn("left");
      else if (x > 2 / 3) this.#turn("right");
    });
    doc.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        const now = performance.now();
        if (now - this.#lastWheel < 250) return;
        this.#lastWheel = now;
        const d = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
        if (d > 0) this.next();
        else if (d < 0) this.prev();
      },
      { passive: false },
    );
  }

  /** @param {string} href */
  async #follow(href) {
    const base = this.#book.sections[this.#section].path;
    const { section, fragment } = await this.#call("locate", { base, href });
    if (section === this.#section && fragment) {
      const el = this.iframe.contentDocument?.getElementById(fragment);
      if (el) this.#show(this.#pageOf(el));
    } else if (section >= 0) {
      await this.#render(section, 0, fragment);
    }
  }

  /** @param {"left" | "right"} side */
  #turn(side) {
    // In a right-to-left book the next page is on the left.
    const forward = (side === "left") === (this.#book?.direction === "rtl");
    return forward ? this.next() : this.prev();
  }

  /** @param {KeyboardEvent} e */
  #onKey(e) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    switch (e.key) {
      case "ArrowLeft":
        this.#turn("left");
        break;
      case "ArrowRight":
        this.#turn("right");
        break;
      case "PageDown":
      case " ":
        this.next();
        break;
      case "PageUp":
        this.prev();
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  #clearUrls() {
    for (const p of this.#urls.values()) p.then((u) => u && URL.revokeObjectURL(u));
    this.#urls.clear();
  }
}

if (!customElements.get("fumi-reader")) customElements.define("fumi-reader", FumiReader);
