// @ts-check
/**
 * OPDS catalogs: OPDS 1.x (Atom) and OPDS 2.0 (JSON) feeds parsed into one
 * shape, with OpenSearch and templated search, for browsing a library and
 * opening its books in <fumi-reader>. `<fumi-catalog>` (fumi-catalog.js) is
 * a ready-made browser built on these functions.
 *
 * Catalogs on other origins must allow CORS for the page to read them.
 */

const ATOM = "http://www.w3.org/2005/Atom";
const ACQ = "http://opds-spec.org/acquisition";

/**
 * @typedef {{ href: string, type: string, rel: string, title: string }} Link
 * @typedef {{ title: string, href: string, type: string, summary: string, count?: number }} Navigation
 * @typedef {{
 *   id: string, title: string, authors: string[], summary: string, language: string,
 *   published: string, cover: string, thumbnail: string,
 *   acquisitions: Link[], links: Link[]
 * }} Publication
 * @typedef {{ title: string, navigation: Navigation[], publications: Publication[] }} Group
 * @typedef {{
 *   url: string, title: string, subtitle: string,
 *   navigation: Navigation[], publications: Publication[], groups: Group[],
 *   next: string, previous: string, first: string, last: string, start: string, up: string,
 *   search: { href: string, type: string, templated: boolean, base: string, inherited?: boolean } | null,
 *   links: Link[]
 * }} Catalog
 */

/**
 * A feed's link made absolute, or "" when it is not one to follow: only web
 * addresses, and images given inline. A feed comes from elsewhere, and an
 * embedding page may well put these in an `href` or `src`.
 * @param {string} href @param {string} base
 */
const abs = (href, base) => {
  try {
    const url = new URL(href, base);
    return /^https?:$/.test(url.protocol) || /^data:image\//i.test(url.href) ? url.href : "";
  } catch {
    return "";
  }
};

/** Whether a link leads to another catalog feed. @param {string} type */
const isFeed = (type) => /^application\/(atom\+xml|opds\+json)/i.test(type) && !/type=entry/i.test(type);

/** Whether a rel is an acquisition that can be opened (not buy or subscribe). @param {string} rel */
const isAcquisition = (rel) => rel === ACQ || rel === `${ACQ}/open-access` || rel === `${ACQ}/borrow` || rel === `${ACQ}/sample` || rel === "preview";

/**
 * @param {Partial<Catalog>} c
 * @returns {Catalog}
 */
function catalog(c) {
  return {
    url: "", title: "", subtitle: "", navigation: [], publications: [], groups: [],
    next: "", previous: "", first: "", last: "", start: "", up: "", search: null, links: [],
    ...c,
  };
}

/** @param {Link[]} links @param {Catalog} c */
function feedLinks(links, c) {
  for (const l of links) {
    const rel = l.rel.split(/\s+/);
    if (rel.includes("next")) c.next ||= l.href;
    if (rel.includes("previous") || rel.includes("prev")) c.previous ||= l.href;
    if (rel.includes("first")) c.first ||= l.href;
    if (rel.includes("last")) c.last ||= l.href;
    if (rel.includes("start")) c.start ||= l.href;
    if (rel.includes("up")) c.up ||= l.href;
    if (rel.includes("search") && !c.search) {
      c.search = { href: l.href, type: l.type, templated: /\{/.test(l.href), base: c.url };
    }
  }
}

// ---------------------------------------------------------------- OPDS 1 (Atom)

/** @param {Element} el @param {string} name */
const child = (el, name) => [...el.children].find((c) => c.localName === name) ?? null;
/** @param {Element} el @param {string} name */
const children = (el, name) => [...el.children].filter((c) => c.localName === name);
/** @param {Element} el @param {string} name */
const text = (el, name) => (child(el, name)?.textContent ?? "").trim();

/** @param {Element} el @param {string} base @returns {Link[]} */
const atomLinks = (el, base) =>
  children(el, "link")
    .map((l) => ({
    href: abs(l.getAttribute("href") ?? "", base),
    type: l.getAttribute("type") ?? "",
    rel: l.getAttribute("rel") ?? "",
    title: l.getAttribute("title") ?? "",
    }))
    .filter((l) => l.href);

/** @param {Document} doc @param {string} url @returns {Catalog} */
function parseAtom(doc, url) {
  const feed = doc.documentElement;
  if (feed.localName !== "feed" || (feed.namespaceURI && feed.namespaceURI !== ATOM)) throw new Error("not an OPDS feed");
  const c = catalog({ url, title: text(feed, "title"), subtitle: text(feed, "subtitle"), links: atomLinks(feed, url) });
  feedLinks(c.links, c);
  for (const e of children(feed, "entry")) {
    const links = atomLinks(e, url);
    const acquisitions = links.filter((l) => isAcquisition(l.rel));
    const title = text(e, "title");
    const content = child(e, "content") ?? child(e, "summary");
    const summary = (content?.textContent ?? "").replace(/\s+/g, " ").trim();
    const nav = acquisitions.length ? undefined : links.find((l) => isFeed(l.type));
    if (nav) {
      const raw = children(e, "link").map((l) => l.getAttributeNS("http://purl.org/syndication/thread/1.0", "count")).find((v) => v != null);
      const count = raw == null ? NaN : Number(raw);
      c.navigation.push({ title, href: nav.href, type: nav.type, summary, ...(Number.isFinite(count) ? { count } : {}) });
      continue;
    }
    const image = (/** @type {string} */ rel) => links.find((l) => l.rel === rel)?.href ?? "";
    c.publications.push({
      id: text(e, "id"),
      title,
      authors: children(e, "author").map((a) => text(a, "name")).filter(Boolean),
      summary,
      language: [...e.children].find((x) => x.localName === "language")?.textContent?.trim() ?? "",
      published: [...e.children].find((x) => x.localName === "issued" || x.localName === "published")?.textContent?.trim() ?? "",
      cover: image("http://opds-spec.org/image") || image("http://opds-spec.org/cover") || image("http://opds-spec.org/image/thumbnail"),
      thumbnail: image("http://opds-spec.org/image/thumbnail") || image("http://opds-spec.org/thumbnail") || image("http://opds-spec.org/image"),
      acquisitions,
      links,
    });
  }
  return c;
}

// ------------------------------------------------------------- OPDS 2 (JSON)

/** @param {any} v @returns {string} */
const str = (v) => (typeof v === "string" ? v : v && typeof v === "object" ? (v.en ?? Object.values(v)[0] ?? "") : "");
/** @param {any} v @returns {string[]} */
const names = (v) => (v == null ? [] : (Array.isArray(v) ? v : [v]).map((a) => (typeof a === "string" ? a : str(a?.name))).filter(Boolean));

/** @param {any[]} links @param {string} base @returns {Link[]} */
const jsonLinks = (links, base) =>
  (Array.isArray(links) ? links : []).map((l) => ({
    // A template is kept as written, if what it makes is one to follow.
    href: l.templated ? (abs(String(l.href ?? "").replace(/\{[^{}]*\}/g, ""), base) ? String(l.href ?? "") : "") : abs(String(l.href ?? ""), base),
    type: String(l.type ?? ""),
    rel: Array.isArray(l.rel) ? l.rel.join(" ") : String(l.rel ?? ""),
    title: str(l.title),
    templated: Boolean(l.templated),
  })).filter((l) => l.href);

/** @param {any} p @param {string} base @returns {Publication} */
function jsonPublication(p, base) {
  const m = p.metadata ?? {};
  const links = jsonLinks(p.links, base);
  const images = jsonLinks(p.images, base).filter((l) => !(/** @type {any} */ (l).templated));
  const small = images.slice().sort((a, b) => Number(/** @type {any} */ (a).width ?? 0) - Number(/** @type {any} */ (b).width ?? 0));
  return {
    id: String(m.identifier ?? ""),
    title: str(m.title),
    authors: names(m.author),
    summary: String(m.description ?? "").replace(/<[^<>]*>/g, " ").replace(/\s+/g, " ").trim(),
    language: Array.isArray(m.language) ? m.language.join(", ") : String(m.language ?? ""),
    published: String(m.published ?? ""),
    cover: images[0]?.href ?? "",
    thumbnail: small[0]?.href ?? "",
    acquisitions: links.filter((l) => !(/** @type {any} */ (l).templated) && l.rel.split(" ").some(isAcquisition)),
    links,
  };
}

/** @param {any[]} nav @param {string} base @returns {Navigation[]} */
const jsonNavigation = (nav, base) =>
  (Array.isArray(nav) ? nav : []).map((n) => ({
    title: str(n.title),
    href: abs(String(n.href ?? ""), base),
    type: String(n.type ?? ""),
    summary: "",
    ...(Number.isFinite(n.properties?.numberOfItems) ? { count: n.properties.numberOfItems } : {}),
  })).filter((n) => n.href);

/** @param {any} json @param {string} url @returns {Catalog} */
function parseJson(json, url) {
  if (!json || typeof json !== "object" || !json.metadata) throw new Error("not an OPDS feed");
  const c = catalog({ url, title: str(json.metadata.title), subtitle: str(json.metadata.subtitle), links: jsonLinks(json.links, url) });
  feedLinks(c.links, c);
  const search = c.links.find((l) => l.rel.split(" ").includes("search"));
  if (search) c.search = { href: search.href, type: search.type, templated: Boolean(/** @type {any} */ (search).templated), base: url };
  c.navigation = jsonNavigation(json.navigation, url);
  c.publications = (json.publications ?? []).map((/** @type {any} */ p) => jsonPublication(p, url));
  c.groups = (json.groups ?? []).map((/** @type {any} */ g) => ({
    title: str(g.metadata?.title),
    navigation: jsonNavigation(g.navigation, url),
    publications: (g.publications ?? []).map((/** @type {any} */ p) => jsonPublication(p, url)),
  }));
  return c;
}

// ------------------------------------------------------------------ public

/**
 * Parses an OPDS feed (Atom XML or JSON, detected from the content).
 * @param {string} body
 * @param {string} url the feed's address, for resolving relative links
 * @returns {Catalog}
 */
export function parseOpds(body, url) {
  const t = body.trimStart();
  if (t.startsWith("{")) return parseJson(JSON.parse(t), url);
  const doc = new DOMParser().parseFromString(t, "application/xml");
  if (doc.getElementsByTagName("parsererror").length) throw new Error("the feed is not valid XML");
  return parseAtom(doc, url);
}

/**
 * Fetches and parses an OPDS feed.
 * @param {string | URL} url
 * @param {RequestInit} [init] fetch options (credentials, headers…)
 * @returns {Promise<Catalog>}
 */
export async function loadCatalog(url, init = {}) {
  const href = new URL(url, location.href).href;
  const res = await fetch(href, { ...init, headers: { Accept: "application/opds+json, application/atom+xml;q=0.9, */*;q=0.5", ...init.headers } });
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  return parseOpds(await res.text(), res.url || href);
}

/**
 * Expands a URI template's `{searchTerms}`, `{query}` or `{?query}` (and
 * drops other OpenSearch parameters).
 * @param {string} template @param {string} terms @param {string} base
 */
function expand(template, terms, base) {
  const q = encodeURIComponent(terms);
  const out = template
    .replace(/\{\?([^{}]+)\}/g, (_, vars) => {
      const parts = String(vars).split(",").filter((v) => v === "query" || v === "searchTerms").map((v) => `${v}=${q}`);
      return parts.length ? `?${parts.join("&")}` : "";
    })
    .replace(/\{(searchTerms|query)\??\}/g, q)
    .replace(/\{[^{}]*\?\}/g, "")
    .replace(/\{[^{}]*\}/g, "");
  return abs(out, base);
}

/**
 * The address of a search of `catalog` for `terms`: an OPDS 2 templated
 * link, an Atom link with `{searchTerms}`, or an OpenSearch description.
 * @param {Catalog} catalog @param {string} terms @param {RequestInit} [init]
 * @returns {Promise<string>}
 */
export async function searchUrl(catalog, terms, init = {}) {
  const s = catalog.search;
  if (!s) throw new Error("the catalog has no search");
  if (s.templated || /\{(searchTerms|query)/.test(s.href)) return expand(s.href, terms, s.base || catalog.url);
  // OpenSearch description: pick the Atom (OPDS) template.
  const res = await fetch(s.href, init);
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  const doc = new DOMParser().parseFromString(await res.text(), "application/xml");
  const urls = [...doc.getElementsByTagNameNS("*", "Url")];
  const url = urls.find((u) => /atom|opds/i.test(u.getAttribute("type") ?? "")) ?? urls[0];
  const template = url?.getAttribute("template");
  if (!template) throw new Error("the search description has no template");
  return expand(template, terms, res.url || s.href);
}

/**
 * Searches a catalog.
 * @param {Catalog} catalog @param {string} terms @param {RequestInit} [init]
 */
export async function searchCatalog(catalog, terms, init = {}) {
  return loadCatalog(await searchUrl(catalog, terms, init), init);
}

/** Formats `<fumi-reader>` opens, by acquisition media type. */
const FORMATS = /** @type {Record<string, string>} */ ({
  "application/epub+zip": "epub",
  "application/pdf": "pdf",
  "image/vnd.djvu": "djvu",
  "image/x-djvu": "djvu",
  "application/x-cbz": "comic",
  "application/vnd.comicbook+zip": "comic",
  "application/x-cbr": "cbr",
  "application/vnd.comicbook-rar": "cbr",
  "application/x-cb7": "cb7",
  "application/x-cbt": "cbt",
  "application/vnd.comicbook+tar": "cbt",
  "application/x-lzh-compressed": "lzh",
  "multipart/related": "mhtml",
  "message/rfc822": "mhtml",
  "application/x-fictionbook+xml": "fb2",
  "application/x-fictionbook": "fb2",
  "application/x-mobipocket-ebook": "mobi",
  "application/vnd.amazon.ebook": "mobi",
  "application/x-mobi8-ebook": "mobi",
  "text/plain": "text",
  "text/html": "html",
  "application/xhtml+xml": "html",
  "text/markdown": "markdown",
  "application/vnd.openxmlformats-officedocument.wordprocessingml.document": "docx",
  "application/vnd.oasis.opendocument.text": "odt",
  "application/rtf": "rtf",
  "application/msword": "doc",
  "application/x-hwp": "hwp",
  "application/vnd.hancom.hwp": "hwp",
  "application/hwp+zip": "hwpx",
  "application/vnd.hancom.hwpx": "hwpx",
  "text/rtf": "rtf",
  "application/vnd.ms-htmlhelp": "chm",
  "application/x-chm": "chm",
  "application/vnd.palm": "palmdoc",
  "application/x-palm-database": "palmdoc",
  "application/x-umd": "umd",
  "text/x-markdown": "markdown",
});

/**
 * The reader format for an acquisition link's media type, or `undefined`
 * to let the reader detect it.
 * @param {string} type
 */
export function formatOf(type) {
  return FORMATS[type.split(";")[0].trim().toLowerCase()];
}

/**
 * The acquisition link of `pub` that `<fumi-reader>` can open best (EPUB
 * first), or `undefined`.
 * @param {Publication} pub
 */
export function bestAcquisition(pub) {
  const order = ["epub", "fb2", "mobi", "comic", "cbr", "cb7", "cbt", "lzh", "pdf", "djvu", "html", "mhtml", "docx", "odt", "hwpx", "hwp", "doc", "rtf", "chm", "umd", "palmdoc", "text", "markdown"];
  const rank = (/** @type {Link} */ l) => {
    const f = formatOf(l.type);
    const i = f ? order.indexOf(f) : -1;
    return (i < 0 ? order.length : i) + (/sample|preview/.test(l.rel) ? 0.5 : 0);
  };
  return pub.acquisitions.filter((l) => !/\/(buy|subscribe)$/.test(l.rel)).sort((a, b) => rank(a) - rank(b))[0];
}
