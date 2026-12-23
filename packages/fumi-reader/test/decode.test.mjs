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

test("modern Chinese in GB18030 and Korean in EUC-KR are told apart", () => {
  const hex = (h) => new Uint8Array(Buffer.from(h, "hex"));
  // GB18030's common characters are hangul in EUC-KR.
  const gb = hex("c4acc8cfb5bcb3f6b1d8d0ebcebbd3dacec4bcfebbf2c4a3bfe9c9f9c3f7b5c4b6a5b2e3a3acb5bcb3f6c0e0b5c4b9abb9b2caf4d0d4d5fdd4dacab9d3c3cbbdd3d0c4a3bfe9d6d0b5c4c3fbb3c6a1a3");
  assert.equal(decodeText(gb), "默认导出必须位于文件或模块声明的顶层，导出类的公共属性正在使用私有模块中的名称。");
  const kr = hex("c0cc20b9aebcadb4c220c4c4c7bbc5cdbfa1bcad20c0d0c0bb20bcf620c0d6b4c220c3a5c0c720c7fcbdc4c0bb20bcb3b8edc7d1b4d92e20bbe7b6f7b5e9c0cc20b8b9c0cc20beb2b4c220b1dbc0dab8a620bcbeb4d92e");
  assert.equal(decodeText(kr), "이 문서는 컴퓨터에서 읽을 수 있는 책의 형식을 설명한다. 사람들이 많이 쓰는 글자를 센다.");
});

test("UTF-16 CJK text without a byte order mark", () => {
  const texts = [
    "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。",
    "　吾輩は猫である。\r\n　名前はまだ無い。\r\n".repeat(50),
    "话说天下大势，分久必合，合久必分。这个时候，他们说了很多话。\n",
    "話說天下大勢，分久必合，合久必分。這個時候，他們說了很多話。\n",
    "이 문서는 컴퓨터에서 읽을 수 있는 책의 형식을 설명한다. 사람들이 많이 쓰는 글자를 센다.",
  ];
  for (const text of texts) {
    const le = new Uint8Array(Buffer.from(text, "utf16le"));
    const be = new Uint8Array(Buffer.from(text, "utf16le").swap16());
    assert.equal(decodeText(le), text);
    assert.equal(decodeText(be), text);
  }
});

test("Latin text in windows-1252 is not taken for UTF-16", () => {
  for (const text of ["módulo '{0}'", "Il était une fois, dans un café de la ville, un garçon."]) {
    assert.equal(decodeText(new Uint8Array(Buffer.from(text, "latin1"))), text);
  }
});

test("a declared encoding wins; an unknown one is detected", () => {
  assert.equal(decodeText(bytes(0xe9), "iso-8859-1"), "é");
  assert.equal(decodeText(new TextEncoder().encode("é"), "no-such-encoding"), "é");
});
