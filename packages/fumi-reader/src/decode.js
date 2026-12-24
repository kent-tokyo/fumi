// @ts-check
// Decoding a book's text: declared, Unicode or a legacy CJK encoding.

/**
 * Common characters of Chinese and Japanese text (both scripts), Korean
 * syllables and CJK punctuation: decoding with the right encoding yields many
 * of them, a wrong one almost none. (Not hangul at large: most common Chinese
 * characters in GB18030 are some hangul syllable in EUC-KR.)
 */
const FREQUENT = new Set(
  "的一是不了在人有我他这這个個们們中来來上大为為和国國地到以说說时時要就出会會可也你对對生能而子那得于於着著下自之年过過发發后後作里裡用道行所然家种種事成方多经經么麼去法学學如都同现現当當没沒动動面起看定天分还還进進好小部其些主样樣理心她本前开開把日見见月王曰今無无與与長长書书三女已" +
    "이다는을의에가은로하고지한도를그나사어서기아자리들있인게었라수시대해했일것부정과니만오내여보없으상제스전장주구" +
    "，。、「」『』：；！？“”‘’《》（）…—　",
);

/**
 * The encoding of non-UTF-8 text: the CJK encoding, or byte order of UTF-16
 * without a byte order mark, that decodes the start of it into the most common
 * characters; else Cyrillic (windows-1251, KOI8-R); else the Latin code page
 * (windows-1252, -1250 or -1254) whose letters fit a language. A few broken
 * bytes are tolerated.
 * @param {Uint8Array} bytes
 */
function guessEncoding(bytes) {
  const sample = bytes.subarray(0, 64 * 1024);
  let best = "";
  let bestScore = 0.15;
  for (const enc of ["gb18030", "big5", "shift_jis", "euc-jp", "euc-kr", "utf-16le", "utf-16be"]) {
    const utf16 = enc.startsWith("utf-16");
    // (A few Latin words can look like UTF-16; a text is longer.)
    if (utf16 && (bytes.length % 2 || bytes.length < 32)) continue;
    const text = new TextDecoder(enc).decode(sample, { stream: true });
    const kana = utf16 || enc === "shift_jis" || enc === "euc-jp";
    let n = 0;
    let hit = 0;
    let bad = 0;
    let syllabic = 0;
    for (const ch of text) {
      const c = /** @type {number} */ (ch.codePointAt(0));
      if (c < 0x80) continue;
      n++;
      if (c === 0xfffd) bad++;
      else if (kana && c >= 0x3041 && c <= 0x30fa) {
        hit++;
        syllabic++;
      } else if (FREQUENT.has(ch)) hit++;
    }
    // EUC-JP and GB2312 share their ranges: Japanese has kana.
    if (enc === "euc-jp" && syllabic * 10 < n) continue;
    // A damaged byte or two is no reason to give up on an encoding.
    if (bad > Math.max(4, n / 25)) continue;
    const score = n ? (hit - bad) / n : 0;
    if (score > bestScore) {
      best = enc;
      bestScore = score;
    }
  }
  const cyrillic = guessCyrillic(sample);
  if (cyrillic && bestScore < 0.35) return cyrillic;
  return best || guessLatin(sample);
}

/** windows-1251 or KOI8-R, if the text reads as Russian and the like; else "". @param {Uint8Array} sample */
function guessCyrillic(sample) {
  let high = 0;
  let joined = 0;
  for (let i = 0; i < sample.length; i++) {
    if (sample[i] < 0xc0) continue;
    high++;
    if (sample[i - 1] >= 0xc0 || sample[i + 1] >= 0xc0) joined++;
  }
  // Cyrillic words are all high bytes; accented Latin letters stand alone.
  if (high < 4 || joined < high * 0.7) return "";
  for (const enc of ["windows-1251", "koi8-r"]) {
    const text = new TextDecoder(enc).decode(sample);
    let n = 0;
    let lower = 0;
    let frequent = 0;
    for (const ch of text) {
      if (ch < "\u0400" || ch > "\u04ff") continue;
      n++;
      if (ch >= "а" && ch <= "я") lower++;
      if ("оеаинтсрвл".includes(ch)) frequent++;
    }
    if (lower > n * 0.75 && frequent > n * 0.45) return enc;
  }
  return "";
}

/** The non-ASCII letters of languages, by the code page they are written in. */
const ALPHABETS = /** @type {[string, string[]][]} */ ([
  ["windows-1252", ["éèêàçùâîôûëïœ", "äöüß", "áéíóúñü¿¡", "ãõçáéíóúâêôà", "àèéìòù", "æøåé", "åäöé", "áðéíóúýþæö"]],
  ["windows-1250", ["ąćęłńóśźż", "áčďéěíňóřšťúůýž", "áéíóöőúüű", "čćžšđ", "ăâîşţ", "áäčďéíĺľňóôŕšťúýž"]],
  ["windows-1254", ["çğıöşüâîûİ"]],
]);

/** The Latin code page whose letters fit one language; windows-1252 when in doubt. @param {Uint8Array} sample */
function guessLatin(sample) {
  let best = "windows-1252";
  let western = 0;
  let bestScore = 0;
  for (const [enc, alphabets] of ALPHABETS) {
    // Signs and typographic punctuation say nothing about the language.
    const text = new TextDecoder(enc).decode(sample).replace(/[\x00-\x7f‘’‚“”„«»‹›–—…•°§·×÷©®™€\u00a0\u00ad]/g, "");
    let n = 0;
    const hits = alphabets.map(() => 0);
    for (const ch of text) {
      n++;
      const c = ch === "İ" ? ch : ch.toLowerCase();
      alphabets.forEach((a, i) => a.includes(c) && hits[i]++);
    }
    const score = n ? Math.max(...hits) / n : 0;
    if (enc === "windows-1252") western = bestScore = score;
    // Another page has to explain clearly more, and nearly everything.
    else if (score > bestScore && score >= 0.9 && score >= western + 0.1) {
      best = enc;
      bestScore = score;
    }
  }
  return best;
}

/**
 * ISO-2022-JP and HZ-GB-2312 are all ASCII bytes, so valid UTF-8 too.
 * @param {Uint8Array} bytes
 * @returns {string | null}
 */
function decodeSevenBit(bytes) {
  const head = bytes.subarray(0, 64 * 1024);
  if (head.some((b) => b >= 0x80)) return null;
  const ascii = new TextDecoder("windows-1252").decode(head);
  if (/\x1b(\$[@B]|\$\(D)/.test(ascii)) return new TextDecoder("iso-2022-jp").decode(bytes);
  // HZ: GB2312 between "~{" and "~}", with the high bits taken off.
  if (!/~\{(?:[!-w][!-~])+~\}/.test(ascii)) return null;
  const gb = new TextDecoder("gb18030");
  return new TextDecoder("windows-1252")
    .decode(bytes)
    .replace(/~\{((?:[!-w][!-~])*)~\}|~~|~\r?\n/g, (m, pairs) =>
      pairs === undefined ? (m === "~~" ? "~" : "") : gb.decode(Uint8Array.from(pairs, (/** @type {string} */ c) => c.charCodeAt(0) | 0x80)),
    );
}

/** Whether text that is not valid UTF-8 is still UTF-8, with a few broken bytes. @param {Uint8Array} bytes */
function mostlyUtf8(bytes) {
  let good = 0;
  let bad = 0;
  for (const ch of new TextDecoder("utf-8").decode(bytes.subarray(0, 64 * 1024), { stream: true })) {
    if (ch === "\ufffd") bad++;
    else if (ch > "\x7f") good++;
  }
  return good > bad * 8;
}

/**
 * The byte order of UTF-16 text without a byte order mark, or "" if it is
 * not UTF-16. ASCII characters in UTF-16 have a zero byte, always on the same
 * side; text in other encodings has none.
 * @param {Uint8Array} bytes
 */
function guessUtf16(bytes) {
  let even = 0;
  let odd = 0;
  const n = Math.min(bytes.length, 4096) & ~1;
  for (let i = 0; i < n; i += 2) {
    if (bytes[i] === 0) even++;
    if (bytes[i + 1] === 0) odd++;
  }
  // (At least 4: a stray zero, such as a terminator, is not enough.)
  if (odd >= 4 && odd > n / 6 && even < n / 50) return "utf-16le";
  if (even >= 4 && even > n / 6 && odd < n / 50) return "utf-16be";
  return "";
}

/**
 * Decodes text: a byte order mark, the declared encoding if any, UTF-16
 * without a mark and the 7-bit ISO-2022-JP and HZ (before UTF-8, which all of
 * those bytes also are), UTF-8, or else the most likely legacy encoding.
 * @param {Uint8Array} bytes
 * @param {string} [declared]
 */
export function decodeText(bytes, declared) {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be").decode(bytes);
  if (declared) {
    try {
      return new TextDecoder(declared).decode(bytes);
    } catch {
      // Unknown label: detect.
    }
  }
  const utf16 = guessUtf16(bytes);
  if (utf16) return new TextDecoder(utf16).decode(bytes);
  const sevenBit = decodeSevenBit(bytes);
  if (sevenBit !== null) return sevenBit;
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // Not UTF-8, or damaged.
  }
  if (mostlyUtf8(bytes)) return new TextDecoder("utf-8").decode(bytes);
  return new TextDecoder(guessEncoding(bytes)).decode(bytes);
}
