// @ts-check
/**
 * <fumi-catalog>: browses an OPDS catalog (OPDS 1.x Atom or OPDS 2.0 JSON)
 * and opens its books in a <fumi-reader>.
 *
 *   <fumi-catalog src="https://example.org/opds" reader="reader"></fumi-catalog>
 *   <fumi-reader id="reader"></fumi-reader>
 *
 * Attributes: `src` (the catalog to show), `reader` (id of the reader that
 * opens chosen books; without it, listen for `fumi-catalog-open`),
 * `credentials` (fetch credentials mode, such as "include"), `ui-lang`
 * (language of the labels: ja, zh-Hans, zh-Hant, ko or en; default: the
 * browser's).
 *
 * Events: `fumi-catalog-load` ({ catalog }), `fumi-catalog-open` (cancelable;
 * { url, format, publication, link }), `fumi-catalog-error` ({ error }).
 */

import { stringsOf, translator } from "./i18n.js";
import { bestAcquisition, formatOf, loadCatalog, searchUrl } from "./opds.js";

/** @typedef {import("./opds.js").Catalog} Catalog */
/** @typedef {import("./opds.js").Publication} Publication */
/** @typedef {import("./opds.js").Navigation} Navigation */

const STYLE = `
:host { display: block; font: 14px/1.45 system-ui, sans-serif; color: var(--fumi-color, #111);
  background: var(--fumi-background, #fff); overflow: auto; }
[hidden] { display: none !important; }
header { position: sticky; top: 0; z-index: 1; display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
  padding: 8px 12px; background: inherit; border-bottom: 1px solid color-mix(in srgb, currentColor 15%, transparent); }
h2 { font-size: 16px; margin: 0; flex: 1 1 12em; }
h3 { font-size: 14px; margin: 16px 12px 4px; }
form { display: flex; gap: 4px; }
input[type=search] { font: inherit; padding: 4px 8px; min-width: 10em; }
button { font: inherit; padding: 4px 10px; cursor: pointer; }
.status { padding: 8px 12px; color: #5f5f5f; }
.status.error { color: #b00020; }
ul { list-style: none; margin: 0; padding: 0; }
.nav li a { display: block; padding: 10px 12px; color: inherit; text-decoration: none;
  border-bottom: 1px solid color-mix(in srgb, currentColor 10%, transparent); }
.nav li a:hover, .nav li a:focus-visible { background: color-mix(in srgb, currentColor 6%, transparent); }
.nav .count { float: inline-end; color: #5f5f5f; }
.nav .summary { display: block; color: #5f5f5f; font-size: 13px; }
.pubs { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; padding: 12px; }
.pub { display: grid; grid-template-columns: 72px 1fr; gap: 10px; align-items: start; }
.pub img, .pub .nocover { width: 72px; height: 104px; object-fit: cover; border-radius: 3px;
  background: color-mix(in srgb, currentColor 8%, transparent); }
.pub .title { font-weight: 600; }
.pub .authors, .pub .summary { color: #5f5f5f; font-size: 13px; }
.pub .summary { display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
.pub .actions { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
.pager { display: flex; gap: 8px; justify-content: center; padding: 12px; }
`;

/** A short label for an acquisition's format. @param {string} type */
const formatLabel = (type) => {
  const f = formatOf(type);
  return f === "comic" ? "CBZ" : f ? f.toUpperCase() : type.split(";")[0].split("/").pop()?.toUpperCase() || "File";
};

export class FumiCatalog extends HTMLElement {
  static observedAttributes = ["src"];

  /** @type {Catalog | null} */
  #catalog = null;
  /** Feeds visited before this one, for Back. @type {string[]} */
  #history = [];
  #loading = 0;
  #root;
  /** The catalog's own origin, the only one `credentials="include"` goes to. */
  #home = "";

  constructor() {
    super();
    this.#root = this.attachShadow({ mode: "open" });
    this.#root.innerHTML = `<style>${STYLE}</style>
<header part="header"><button class="back" part="back" hidden aria-label="Back">‹ Back</button><h2 class="title" part="title">Catalog</h2>
<form class="search" role="search" hidden><input type="search" aria-label="Search the catalog" placeholder="Search"><button>Search</button></form></header>
<div class="status" role="status" aria-live="polite"></div>
<section class="body" part="body"></section>
<nav class="pager" aria-label="Pages"><button class="prev" hidden>‹ Previous</button><button class="next" hidden>Next ›</button></nav>`;
    const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (this.#root.querySelector(s));
    $(".back").addEventListener("click", () => this.back());
    $(".prev").addEventListener("click", () => this.#catalog?.previous && this.load(this.#catalog.previous));
    $(".next").addEventListener("click", () => this.#catalog?.next && this.load(this.#catalog.next));
    $(".search").addEventListener("submit", (e) => {
      e.preventDefault();
      const q = /** @type {HTMLInputElement} */ (this.#root.querySelector("input[type=search]")).value.trim();
      if (q) this.search(q);
    });
  }

  /** The label for an English string, in the user's language. @param {string} en */
  #t(en) {
    return translator(stringsOf(this))(en);
  }

  connectedCallback() {
    const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (this.#root.querySelector(s));
    const back = $(".back");
    back.textContent = this.#t("‹ Back");
    back.setAttribute("aria-label", this.#t("Back"));
    if (!this.#catalog) $(".title").textContent = this.#t("Catalog");
    const input = $("input[type=search]");
    input.setAttribute("aria-label", this.#t("Search the catalog"));
    input.setAttribute("placeholder", this.#t("Search"));
    $(".search button").textContent = this.#t("Search");
    $(".pager").setAttribute("aria-label", this.#t("Pages"));
    $(".prev").textContent = this.#t("‹ Previous");
    $(".next").textContent = this.#t("Next ›");
  }

  /** @param {string} name @param {string | null} _old @param {string | null} value */
  attributeChangedCallback(name, _old, value) {
    if (name === "src" && value) {
      this.#history = [];
      this.#home = "";
      this.load(value, { push: false });
    }
  }

  /** The catalog shown, or null. */
  get catalog() {
    return this.#catalog;
  }

  /**
   * Fetch options for `url`. Feeds link to other servers (and search on
   * them): those get no credentials because the catalog's own server does.
   * @param {string} url @returns {RequestInit}
   */
  #init(url) {
    const c = this.getAttribute("credentials");
    if (!c) return {};
    const origin = new URL(url, document.baseURI).origin;
    this.#home ||= new URL(this.getAttribute("src") || url, document.baseURI).origin;
    return { credentials: /** @type {RequestCredentials} */ (c === "include" && origin !== this.#home ? "same-origin" : c) };
  }

  /**
   * Shows the feed at `url`.
   * @param {string} url
   * @param {{ push?: boolean }} [options] push: remember the current feed for Back (default true)
   */
  async load(url, { push = true } = {}) {
    const ticket = ++this.#loading;
    this.#status(this.#t("Loading…"));
    try {
      const catalog = await loadCatalog(url, this.#init(url));
      if (ticket !== this.#loading) return catalog;
      if (push && this.#catalog) this.#history.push(this.#catalog.url);
      // Feeds without their own search keep the one from where they were reached.
      if (!catalog.search && this.#catalog?.search) catalog.search = { ...this.#catalog.search, inherited: true };
      this.#catalog = catalog;
      this.#render();
      this.#status("");
      this.dispatchEvent(new CustomEvent("fumi-catalog-load", { detail: { catalog } }));
      return catalog;
    } catch (error) {
      if (ticket === this.#loading) this.#fail(error);
      throw error;
    }
  }

  /** Goes back to the previous feed. */
  async back() {
    const url = this.#history.pop();
    if (url) await this.load(url, { push: false });
  }

  /** Searches the catalog shown. @param {string} terms */
  async search(terms) {
    if (!this.#catalog?.search) throw new Error("the catalog has no search");
    try {
      return await this.load(await searchUrl(this.#catalog, terms, this.#init(this.#catalog.search.href)));
    } catch (error) {
      this.#fail(error);
      throw error;
    }
  }

  /**
   * Opens a publication: fires `fumi-catalog-open`, then (unless canceled)
   * opens it in the reader named by the `reader` attribute.
   * @param {Publication} publication
   * @param {import("./opds.js").Link} [link] which acquisition (default: the best one)
   */
  async open(publication, link = bestAcquisition(publication)) {
    if (!link) throw new Error("nothing to open");
    const detail = { url: link.href, format: formatOf(link.type), publication, link };
    const event = new CustomEvent("fumi-catalog-open", { detail, cancelable: true, bubbles: true, composed: true });
    if (!this.dispatchEvent(event)) return;
    const id = this.getAttribute("reader");
    const reader = /** @type {any} */ (id ? document.getElementById(id) : null);
    if (reader?.open) await reader.open(detail.url, detail.format ? { format: detail.format } : {});
  }

  /** @param {unknown} error */
  #fail(error) {
    this.#status(`${this.#t("Could not load the catalog:")} ${error instanceof Error ? error.message : error}`, true);
    this.dispatchEvent(new CustomEvent("fumi-catalog-error", { detail: { error } }));
  }

  /** @param {string} message @param {boolean} [error] */
  #status(message, error = false) {
    const el = /** @type {HTMLElement} */ (this.#root.querySelector(".status"));
    el.textContent = message;
    el.classList.toggle("error", error);
    el.hidden = !message;
  }

  #render() {
    const c = /** @type {Catalog} */ (this.#catalog);
    const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (this.#root.querySelector(s));
    $(".title").textContent = c.title || this.#t("Catalog");
    $(".back").hidden = !this.#history.length;
    $(".search").hidden = !c.search;
    $(".prev").hidden = !c.previous;
    $(".next").hidden = !c.next;
    const body = $(".body");
    body.replaceChildren();
    if (c.navigation.length) body.append(this.#navList(c.navigation));
    if (c.publications.length) body.append(this.#pubList(c.publications));
    for (const g of c.groups) {
      const h = document.createElement("h3");
      h.textContent = g.title;
      body.append(h);
      if (g.navigation.length) body.append(this.#navList(g.navigation));
      if (g.publications.length) body.append(this.#pubList(g.publications));
    }
    if (!body.childElementCount) this.#status(this.#t("This catalog is empty."));
    this.scrollTop = 0;
  }

  /** @param {Navigation[]} items */
  #navList(items) {
    const ul = document.createElement("ul");
    ul.className = "nav";
    ul.part.add("navigation");
    for (const n of items) {
      const li = document.createElement("li");
      const a = document.createElement("a");
      a.href = n.href;
      a.textContent = n.title;
      if (n.count != null) {
        const s = document.createElement("span");
        s.className = "count";
        s.textContent = String(n.count);
        a.append(s);
      }
      if (n.summary) {
        const s = document.createElement("span");
        s.className = "summary";
        s.textContent = n.summary;
        a.append(s);
      }
      a.addEventListener("click", (e) => {
        e.preventDefault();
        this.load(n.href).catch(() => {});
      });
      li.append(a);
      ul.append(li);
    }
    return ul;
  }

  /** @param {Publication[]} pubs */
  #pubList(pubs) {
    const ul = document.createElement("ul");
    ul.className = "pubs";
    ul.part.add("publications");
    for (const p of pubs) {
      const li = document.createElement("li");
      li.className = "pub";
      li.part.add("publication");
      const src = p.thumbnail || p.cover;
      const img = document.createElement(src ? "img" : "div");
      if (img instanceof HTMLImageElement) {
        img.src = src;
        img.alt = "";
        img.loading = "lazy";
      } else img.className = "nocover";
      const info = document.createElement("div");
      const title = document.createElement("div");
      title.className = "title";
      title.textContent = p.title;
      info.append(title);
      if (p.authors.length) {
        const a = document.createElement("div");
        a.className = "authors";
        a.textContent = p.authors.join(", ");
        info.append(a);
      }
      if (p.summary) {
        const s = document.createElement("div");
        s.className = "summary";
        s.textContent = p.summary;
        info.append(s);
      }
      const actions = document.createElement("div");
      actions.className = "actions";
      const best = bestAcquisition(p);
      if (best) {
        const b = document.createElement("button");
        b.textContent = this.#t("Read");
        b.setAttribute("aria-label", `${this.#t("Read")}: ${p.title}`);
        b.addEventListener("click", () => this.open(p, best).catch((e) => this.#fail(e)));
        actions.append(b);
      }
      for (const l of p.acquisitions) {
        if (l === best || !formatOf(l.type)) continue;
        const b = document.createElement("button");
        b.textContent = formatLabel(l.type);
        b.setAttribute("aria-label", `${formatLabel(l.type)}: ${this.#t("Read")} ${p.title}`);
        b.addEventListener("click", () => this.open(p, l).catch((e) => this.#fail(e)));
        actions.append(b);
      }
      info.append(actions);
      li.append(img, info);
      ul.append(li);
    }
    return ul;
  }
}

if (!customElements.get("fumi-catalog")) customElements.define("fumi-catalog", FumiCatalog);
export { bestAcquisition, formatOf, loadCatalog, parseOpds, searchCatalog, searchUrl } from "./opds.js";
