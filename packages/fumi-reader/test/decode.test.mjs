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

test("EUC-JP, ISO-2022-JP, HZ, Cyrillic and Latin code pages are detected", () => {
  for (const [encoding, hex, text] of [
    ["euc_jp", "b8e3c7daa4cfc7ada4c7a4a2a4eba1a3ccbec1b0a4cfa4dea4c0ccb5a4a4a1a3a4c9a4b3a4c7c0b8a4eca4bfa4aba4c8a4f3a4c8b8abc5f6a4aca4c4a4aba4cca1a3", "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。"],
    ["iso2022_jp", "1b24423863475a244f472d24472422246b21234c3e4130244f245e24404c35242421231b2842", "吾輩は猫である。名前はまだ無い。"],
    ["hz", "7e7b3b304b354c6c4f4234734a46232c37563e4331583a4f232c3a4f3e433158375621237e7d", "话说天下大势，分久必合，合久必分。"],
    ["cp1251", "c2f1e520f1f7e0f1f2ebe8e2fbe520f1e5ecfce820efeef5eee6e820e4f0f3e320ede020e4f0f3e3e02c20eae0e6e4e0ff20ede5f1f7e0f1f2ebe8e2e0ff20f1e5ecfcff20ede5f1f7e0f1f2ebe8e2e020efee2df1e2eee5ecf32e", "Все счастливые семьи похожи друг на друга, каждая несчастливая семья несчастлива по-своему."],
    ["koi8_r", "f7d3c520d3dec1d3d4ccc9d7d9c520d3c5cdd8c920d0cfc8cfd6c920c4d2d5c720cec120c4d2d5c7c12c20cbc1d6c4c1d120cec5d3dec1d3d4ccc9d7c1d120d3c5cdd8d120cec5d3dec1d3d4ccc9d7c120d0cf2dd3d7cfc5cdd52e", "Все счастливые семьи похожи друг на друга, каждая несчастливая семья несчастлива по-своему."],
    ["cp1250", "4c6974776f21204f6a637a797a6e6f206d6f6a6121207479206a657374659c206a616b207a64726f7769652e20496c65206369ea2074727a6562612063656e69e62c2074656e2074796c6b6f207369ea20646f7769652c206b746f206369ea20737472616369b32e", "Litwo! Ojczyzno moja! ty jesteś jak zdrowie. Ile cię trzeba cenić, ten tylko się dowie, kto cię stracił."],
    ["cp1250", "50f8ed6c699a209e6c759d6f75e86bfd206bf9f220fa70ec6c20efe162656c736be920f364792e2042796c20706f7a646eed207665e865722c207072766eed206de16a2c207665e865726eed206de16a2c2062796c206ce1736b7920e861732e", "Příliš žluťoučký kůň úpěl ďábelské ódy. Byl pozdní večer, první máj, večerní máj, byl lásky čas."],
    ["cp1254", "427567fc6e206861766120e76f6b2067fc7a656c2c2064fdfe6172fd64612079fc72fc79fcfe207961706d616b2069e7696e20696465616c206269722067fc6e2e20de696d64692069fe652067696469796f72756d2c20616bfe616d2067f672fcfefc72fc7a2e", "Bugün hava çok güzel, dışarıda yürüyüş yapmak için ideal bir gün. Şimdi işe gidiyorum, akşam görüşürüz."],
    ["cp1252", "dee12076617220fe61f02061f0206d61f07572206e6f6b6b75722067656b6b20fa7420ed20676172f0696e6e206f672073e12061f020626cf36d696e2068f666f07520f66c6c20737072756e6769f020fa7420756d206ef37474696e612e", "Þá var það að maður nokkur gekk út í garðinn og sá að blómin höfðu öll sprungið út um nóttina."],
  ]) {
    assert.equal(decodeText(new Uint8Array(Buffer.from(hex, "hex"))), text, encoding);
  }
});

test("a broken byte does not lose the rest of the text", () => {
  const line = "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。\n";
  const utf8 = Buffer.from(line.repeat(5));
  utf8[utf8.length - 20] = 0xff;
  assert.ok(decodeText(new Uint8Array(utf8)).startsWith(line.repeat(4)));
  const sjis = Buffer.from("8ce1947982cd944c82c582a082e9814296bc914f82cd82dc82be96b382a281420a".repeat(5) + "ff0a", "hex");
  assert.ok(decodeText(new Uint8Array(sjis)).startsWith("吾輩は猫である。名前はまだ無い。\n".repeat(5)));
});
