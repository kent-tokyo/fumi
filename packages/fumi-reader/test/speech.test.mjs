// Unit tests for the read-aloud language and voice choice: node --test test/
import { test } from "node:test";
import assert from "node:assert/strict";
import { langAt, parseLang, voiceFor } from "../src/speech.js";

const voices = [
  { name: "Kyoko", lang: "ja-JP" },
  { name: "Samantha", lang: "en-US", default: true },
  { name: "Daniel", lang: "en-GB" },
  { name: "Tingting", lang: "zh-CN" },
  { name: "Meijia", lang: "zh-TW" },
  { name: "Sinji", lang: "zh-HK" },
  { name: "Yuna", lang: "ko-KR" },
  { name: "Milena", lang: "ru_RU" },
  { name: "Carmit", lang: "he-IL" },
];
const pick = (lang, vs = voices) => voiceFor(vs, lang)?.name ?? null;

test("voice follows the language", () => {
  assert.equal(pick("ja"), "Kyoko");
  assert.equal(pick("ko"), "Yuna");
  assert.equal(pick("ru"), "Milena");
  assert.equal(pick("en"), "Samantha");
  assert.equal(pick("en-GB"), "Daniel");
  assert.equal(pick("EN_gb"), "Daniel");
  assert.equal(pick("iw"), "Carmit");
  assert.equal(pick("fr"), null);
  assert.equal(pick(""), null);
});

test("Chinese: Mandarin in the script the text is written in", () => {
  assert.equal(pick("zh"), "Tingting");
  assert.equal(pick("zh-CN"), "Tingting");
  assert.equal(pick("zh-Hans"), "Tingting");
  assert.equal(pick("cmn"), "Tingting");
  assert.equal(pick("zh-TW"), "Meijia");
  assert.equal(pick("zh-Hant"), "Meijia");
  assert.equal(pick("zh-Hant-TW"), "Meijia");
  assert.equal(pick("zh-HK"), "Sinji");
  assert.equal(pick("yue"), "Sinji");
  assert.equal(pick("zh-yue"), "Sinji");
  // Never Cantonese for Mandarin text while a Mandarin voice exists.
  const noTw = voices.filter((v) => v.lang !== "zh-TW");
  assert.equal(pick("zh-Hant", noTw), "Tingting");
  assert.equal(pick("zh", voices.filter((v) => v.lang === "zh-HK")), "Sinji");
});

test("parseLang", () => {
  assert.deepEqual(parseLang("zh-Hant"), { language: "zh", script: "hant", region: "", cantonese: false });
  assert.deepEqual(parseLang("zh_TW"), { language: "zh", script: "hant", region: "tw", cantonese: false });
  assert.deepEqual(parseLang("en-US"), { language: "en", script: "", region: "us", cantonese: false });
});

/** A minimal element tree for langAt. */
function el(attrs, parent = null) {
  return {
    nodeType: 1,
    parentNode: parent,
    getAttributeNS: (ns, name) => attrs[`xml:${name}`] ?? null,
    hasAttributeNS: (ns, name) => `xml:${name}` in attrs,
    getAttribute: (name) => attrs[name] ?? null,
    hasAttribute: (name) => name in attrs,
  };
}

test("langAt: nearest lang or xml:lang, else the book's", () => {
  const root = el({ lang: "zh-Hant" });
  const body = el({}, root);
  const p = el({ "xml:lang": "en" }, body);
  const text = { nodeType: 3, parentNode: p };
  assert.equal(langAt(text, "ja"), "en");
  assert.equal(langAt({ nodeType: 3, parentNode: body }, "ja"), "zh-Hant");
  assert.equal(langAt(el({}, el({})), "ja"), "ja");
  assert.equal(langAt(el({ lang: "und" }), "ja"), "ja");
  assert.equal(langAt(el({ "xml:lang": "fr", lang: "de" }), ""), "fr");
});
