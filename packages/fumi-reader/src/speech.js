// Speech synthesis helpers: the language of a passage, and the voice to read
// it with.

const XML_NS = "http://www.w3.org/XML/1998/namespace";

/**
 * The language of the text at `node`: the nearest `xml:lang` or `lang` on it
 * or an ancestor (the reader puts the book's language on the root where the
 * document gives none), else `fallback`. "und" counts as unknown.
 * @param {Node | null} node @param {string} [fallback]
 */
export function langAt(node, fallback = "") {
  for (let n = node; n; n = n.parentNode) {
    if (n.nodeType !== 1) continue;
    const el = /** @type {Element} */ (n);
    const lang = (el.getAttributeNS(XML_NS, "lang") ?? el.getAttribute("xml:lang") ?? el.getAttribute("lang") ?? "").trim();
    if (el.hasAttributeNS(XML_NS, "lang") || el.hasAttribute("xml:lang") || el.hasAttribute("lang")) {
      return lang && lang.toLowerCase() !== "und" ? lang : fallback;
    }
  }
  return fallback;
}

/** Chinese regions written in Traditional characters. */
const HANT = new Set(["tw", "hk", "mo"]);
/** Language subtags read by a Chinese voice, and the region they imply. */
const CHINESE = /** @type {Record<string, string>} */ ({ zh: "", cmn: "", yue: "hk" });

/**
 * Splits a BCP 47 tag into language, script and region (lower case).
 * Chinese varieties fold into "zh"; Chinese gets its script from its region
 * where the tag gives none (Taiwan, Hong Kong, Macau: Traditional).
 * @param {string} tag
 */
export function parseLang(tag) {
  const parts = tag.trim().toLowerCase().replace(/_/g, "-").split("-");
  let language = parts[0] || "";
  let script = "";
  let region = "";
  for (const p of parts.slice(1)) {
    if (!script && !region && /^[a-z]{4}$/.test(p)) script = p;
    else if (!region && /^(?:[a-z]{2}|\d{3})$/.test(p)) region = p;
  }
  let cantonese = false;
  if (language in CHINESE) {
    cantonese = language === "yue" || parts.includes("yue");
    region ||= CHINESE[language];
    language = "zh";
    script ||= HANT.has(region) ? "hant" : region ? "hans" : "";
    if (region === "hk" || region === "mo") cantonese = true;
  }
  if (language === "iw") language = "he";
  if (language === "in") language = "id";
  if (language === "nb" || language === "nn") language = "no";
  if (language === "fil") language = "tl";
  return { language, script, region, cantonese };
}

/**
 * The voice to read text in `lang` with: the same language, preferring the
 * same region and script (for Chinese: Mandarin in Traditional or Simplified
 * characters as the text is written; Cantonese only for Cantonese or Hong
 * Kong text), then the platform's default and local voices. Null when no
 * voice speaks the language, so that the browser chooses from `lang` alone.
 * @param {readonly { lang: string, default?: boolean, localService?: boolean }[]} voices
 * @param {string} lang
 */
export function voiceFor(voices, lang) {
  if (!lang) return null;
  const want = parseLang(lang);
  if (!want.language) return null;
  const tag = lang.trim().toLowerCase().replace(/_/g, "-");
  let best = null;
  let bestScore = -Infinity;
  for (const v of voices) {
    if (!v?.lang) continue;
    const have = parseLang(v.lang);
    if (have.language !== want.language) continue;
    let score = 0;
    if (v.lang.toLowerCase().replace(/_/g, "-") === tag) score += 100;
    if (want.region && have.region === want.region) score += 20;
    if (want.language === "zh") {
      // Unknown script: Simplified (Mainland Mandarin) is the usual default.
      const script = want.script || "hans";
      if (have.script === script) score += 10;
      if (have.cantonese !== want.cantonese) score -= 15;
    } else if (want.script && have.script === want.script) score += 10;
    if (v.default) score += 2;
    if (v.localService) score += 1;
    if (score > bestScore) {
      best = v;
      bestScore = score;
    }
  }
  return best;
}

const BLOCKS = new Set(["p", "div", "li", "dd", "dt", "blockquote", "figcaption", "td", "th", "pre", "section", "article", "aside", "header", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "br", "hr", "tr"]);
const SENTENCE_END = /[。．！？!?…]/;
const CLOSERS = /[」』）)】〕"'”’]/;

/**
 * Splits a section into sentences to speak, starting with the one that
 * contains `from`. Ruby bases are spoken by their reading (the <rt> text).
 * @param {Document} doc
 * @param {{ node: Node, offset: number } | null} from
 * @returns {{ text: string, range: Range }[]}
 */
export function speechSentences(doc, from) {
  /** @type {({ node: Text, offset: number, end: number, say: string } | null)[]} null = block boundary */
  const units = [];
  /** @param {Node} el */
  const walk = (el) => {
    for (const n of el.childNodes) {
      if (n.nodeType === Node.TEXT_NODE) {
        const t = /** @type {Text} */ (n);
        let offset = 0;
        for (const ch of t.data) {
          units.push({ node: t, offset, end: offset + ch.length, say: ch });
          offset += ch.length;
        }
        continue;
      }
      if (n.nodeType !== Node.ELEMENT_NODE) continue;
      const e = /** @type {Element} */ (n);
      const tag = e.localName;
      if (tag === "rt" || tag === "rp" || tag === "script" || tag === "style") continue;
      if (tag === "ruby") {
        const reading = [...e.querySelectorAll("rt")].map((r) => r.textContent || "").join("").trim();
        const start = units.length;
        walk(e);
        if (reading && units.length > start) {
          units[start] = { .../** @type {any} */ (units[start]), say: reading };
          for (let i = start + 1; i < units.length; i++) if (units[i]) /** @type {any} */ (units[i]).say = "";
        }
        continue;
      }
      const block = BLOCKS.has(tag);
      if (block) units.push(null);
      walk(e);
      if (block) units.push(null);
    }
  };
  if (doc.body) walk(doc.body);

  /** @type {{ text: string, range: Range }[]} */
  const out = [];
  let first = -1;
  let text = "";
  const flush = (/** @type {number} */ last) => {
    if (first >= 0 && text.trim()) {
      const a = /** @type {any} */ (units[first]);
      const b = /** @type {any} */ (units[last]);
      const range = doc.createRange();
      range.setStart(a.node, a.offset);
      range.setEnd(b.node, b.end);
      out.push({ text: text.replace(/\s+/g, " ").trim(), range });
    }
    first = -1;
    text = "";
  };
  let last = -1;
  for (let i = 0; i < units.length; i++) {
    const u = units[i];
    if (!u) {
      flush(last);
      continue;
    }
    if (first < 0) {
      if (!u.say.trim()) continue;
      first = i;
    }
    text += u.say;
    last = i;
    const next = units[i + 1];
    const ends = SENTENCE_END.test(u.say.slice(-1)) || (CLOSERS.test(u.say) && SENTENCE_END.test(/** @type {any} */ (units[i - 1])?.say ?? ""));
    if (ends && !(next && (CLOSERS.test(next.say) || SENTENCE_END.test(next.say)))) flush(i);
    else if (text.length > 200 && /[、，,\s]/.test(u.say)) flush(i);
  }
  flush(last);

  if (!from) return out;
  // Start with the sentence that contains (or follows) the starting point.
  const start = out.findIndex((s) => {
    try {
      return s.range.comparePoint(from.node, from.offset) <= 0;
    } catch {
      return false;
    }
  });
  return start < 0 ? out : out.slice(start);
}
