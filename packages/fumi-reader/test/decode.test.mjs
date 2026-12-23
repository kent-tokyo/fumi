import { test } from "node:test";
import assert from "node:assert/strict";
import { decodeText } from "../src/decode.js";

const bytes = (...b) => new Uint8Array(b);

test("UTF-8, with and without a byte order mark", () => {
  assert.equal(decodeText(new TextEncoder().encode("吾輩は猫")), "吾輩は猫");
  assert.equal(decodeText(bytes(0xef, 0xbb, 0xbf, 0x41)), "A");
});

test("UTF-16 by its byte order mark, or by its zero bytes", () => {
  assert.equal(decodeText(bytes(0xff, 0xfe, 0x2a, 0x73)), "猪");
  assert.equal(decodeText(bytes(0xfe, 0xff, 0x73, 0x2a)), "猪");
  // Without a mark: ASCII alone, zeros and all, is also valid UTF-8.
  for (const text of ["café text", "Plain ASCII text.\r\n".repeat(300), "Chapter 1"]) {
    const le = bytes(...[...text].flatMap((c) => [c.charCodeAt(0), 0]));
    const be = bytes(...[...text].flatMap((c) => [0, c.charCodeAt(0)]));
    assert.equal(decodeText(le), text);
    assert.equal(decodeText(be), text);
  }
});

test("a stray zero byte does not make UTF-8 text UTF-16", () => {
  for (const text of ["abc\0", "ab\0", "abc\0\0\0\0\0\0\0\0\0", "吾輩は猫\0である"]) {
    assert.equal(decodeText(new TextEncoder().encode(text)), text);
  }
});

test("legacy CJK encodings are detected", () => {
  // 我们的国家 in GB18030, 吾輩は猫である in Shift_JIS.
  const gb = bytes(0xce, 0xd2, 0xc3, 0xc7, 0xb5, 0xc4, 0xb9, 0xfa, 0xbc, 0xd2);
  assert.equal(decodeText(gb), "我们的国家");
  const sjis = bytes(0x8c, 0xe1, 0x94, 0x79, 0x82, 0xcd, 0x94, 0x4c, 0x82, 0xc5, 0x82, 0xa0, 0x82, 0xe9);
  assert.equal(decodeText(sjis), "吾輩は猫である");
});

test("a declared encoding wins; an unknown one is detected", () => {
  assert.equal(decodeText(bytes(0xe9), "iso-8859-1"), "é");
  assert.equal(decodeText(new TextEncoder().encode("é"), "no-such-encoding"), "é");
});
