# fumi-office

Word (DOC, DOCX), OpenDocument Text (ODT), RTF and Hangul (HWP 5, HWPX) to
EPUB 3 converters for the fumi reader.

Part of [fumi](https://github.com/kent-tokyo/fumi). Documents keep their
headings (as chapters and the table of contents), paragraphs, bold, italic,
underline, strikethrough, superscript and subscript, lists, tables, links
and bookmarks, images, footnotes and endnotes (as EPUB footnotes), ruby
(Word's phonetic guide and ODT ruby) and vertical writing (Word `tbRl`
sections, ODT `tb-rl` pages). Metadata comes from the document properties;
the language, when missing, is guessed from the text.

RTF text in legacy code pages (`\'hh`) is decoded by a function the caller
provides (in the browser, `TextDecoder`); windows-1252 is built in.

DOC and HWP are read from their compound-file (OLE2) containers, following
the published [MS-DOC] and HWP 5.0 specifications. Encrypted documents,
distribution-only HWP documents and documents of Word 95 or earlier are
refused.
