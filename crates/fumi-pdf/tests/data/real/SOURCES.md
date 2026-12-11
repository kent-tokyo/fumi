# Real CJK PDFs

Small, real documents used as ground truth for text, search, copy and
selection rectangles (`src/tests_real.rs`). All are in the public domain;
the files are kept as published except where noted.

| File | Document | Why it is here |
|---|---|---|
| `ja-judgment.pdf` | Judgment of the Supreme Court of Japan, First Petty Bench (one page). Source: [courts.go.jp hanrei-pdf-70000](https://www.courts.go.jp/assets/hanrei/hanrei-pdf-70000.pdf). Court judgments have no copyright (Japanese Copyright Act, Art. 13). | FPDF 1.6, `MS-Mincho` not embedded, `90msp-RKSJ-H` (Shift_JIS) without `/ToUnicode`, ideographic spaces for layout. |
| `zh-hant-vertical.pdf` | 中華民國權度標準 (1928, one page). Source: [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:NLC462-z-019013-4997_%E4%B8%AD%E8%8F%AF%E6%B0%91%E5%9C%8B%E6%AC%8A%E5%BA%A6%E6%A8%99%E6%BA%96.pdf), National Library of China; public domain (PD-China). | Vertical Traditional Chinese on a `/Rotate 90` page with rotated text matrices; `Identity-V` fonts: one embedded with `/ToUnicode`, one embedded without, and `SimSun` not embedded; vertical punctuation (︵︶). |
| `ko-decree.pdf` | 소방청과 그 소속기관 직제 (Presidential Decree No. 29754, 7 pages), printed by the National Law Information Center. Source: [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:%EC%86%8C%EB%B0%A9%EC%B2%AD%EA%B3%BC_%EA%B7%B8_%EC%86%8C%EC%86%8D%EA%B8%B0%EA%B4%80_%EC%A7%81%EC%A0%9C.pdf); laws and decrees have no copyright (Korean Copyright Act, Art. 7). | iText 2.1.7, `HYSMyeongJo-Medium` / `HYGoThic-Medium` not embedded, `UniKS-UCS2-H` without `/ToUnicode`, Hangul mixed with Latin, digits and 「」ㆍ①. |

`ko-decree.txt` is the decree's text, one page per form feed, as poppler's
`pdftotext -raw` reads it (with the Adobe CMaps installed); it is compared
with spaces and line breaks removed.

`ja-judgment.pdf` is rebuilt by `make_ja_judgment.py` from the objects of
the court's file: the dictionaries and the decoded content stream are the
same byte for byte (the script checks the stream's SHA-256), only the
stream is compressed again, so the file is one byte longer.

Known harumi issues these files show (tests marked `#[ignore]` until they
are fixed): [#189](https://github.com/kent-tokyo/harumi/issues/189)
`\b` / `\f` string escapes (Korean 예, 초, 파, 브, 금, 「),
[#190](https://github.com/kent-tokyo/harumi/issues/190) rotated text
matrices (Chinese glyph positions),
[#191](https://github.com/kent-tokyo/harumi/issues/191) CID → Unicode
tables (Japanese ideographic space read as U+2003),
[#192](https://github.com/kent-tokyo/harumi/issues/192) `SimSun` given the
Hei fallback,
[#193](https://github.com/kent-tokyo/harumi/issues/193) widths of
`UniKS-UCS2-H` fonts (Korean spaces and digits full-width),
[#194](https://github.com/kent-tokyo/harumi/issues/194) PMingLiU drawn
with missing strokes (rendering only, not tested here).
