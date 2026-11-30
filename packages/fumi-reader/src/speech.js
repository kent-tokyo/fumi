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
