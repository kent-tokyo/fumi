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
 * characters, else windows-1252 (older Project Gutenberg texts are ISO-8859-1).
 * @param {Uint8Array} bytes
 */
function guessEncoding(bytes) {
  const sample = bytes.subarray(0, 64 * 1024);
  let best = "windows-1252";
  let bestScore = 0.15;
  for (const enc of ["gb18030", "big5", "shift_jis", "euc-kr", "utf-16le", "utf-16be"]) {
    const utf16 = enc.startsWith("utf-16");
    // (A few Latin words can look like UTF-16; a text is longer.)
    if (utf16 && (bytes.length % 2 || bytes.length < 32)) continue;
    let text;
    try {
      text = new TextDecoder(enc, { fatal: true }).decode(sample, { stream: true });
    } catch {
      continue;
    }
    const kana = utf16 || enc === "shift_jis";
    let n = 0;
    let hit = 0;
    for (const ch of text) {
      const c = /** @type {number} */ (ch.codePointAt(0));
      if (c < 0x80) continue;
      n++;
      if (FREQUENT.has(ch) || (kana && c >= 0x3041 && c <= 0x30fa)) hit++;
    }
    const score = n ? hit / n : 0;
    if (score > bestScore) {
      best = enc;
      bestScore = score;
    }
  }
  return best;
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
 * without a mark (before UTF-8, which ASCII with zero bytes also is), UTF-8,
 * or else the most likely of GB18030, Big5, Shift_JIS, EUC-KR, UTF-16 with
 * little ASCII, and windows-1252.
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
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // Not UTF-8.
  }
  return new TextDecoder(guessEncoding(bytes)).decode(bytes);
}
