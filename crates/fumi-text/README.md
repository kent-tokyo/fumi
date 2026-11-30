# fumi-text

Plain text, Markdown and HTML to EPUB 3 converters for the fumi reader.

Part of [fumi](https://github.com/kent-tokyo/fumi).

- **Plain text** ([`plain_to_epub`]): Project Gutenberg texts lose their
  licence header and footer and keep their title, author and language;
  hard-wrapped lines are joined into paragraphs (with a space for Western
  text, without one for Chinese and Japanese), verse keeps its line breaks,
  `_italics_` and `* * *` scene breaks are recognised, and chapter headings
  (`CHAPTER IV`, `Book One`, `第十二回`, `第三章`, `卷一`…) start new sections
  and fill the table of contents.
- **Markdown** ([`markdown_to_epub`], feature `markdown`): CommonMark with
  tables, footnotes and strikethrough, split at top-level headings; YAML front
  matter `title`, `author` and `lang` are used as metadata.
- **HTML** ([`html_to_epub`]): a single HTML file, or a ZIP of one with its
  images and styles (Project Gutenberg `-h.zip`, calibre HTMLZ), split at
  chapter headings with in-book links kept working.
- **Language guessing** ([`guess_language`]): Japanese, Simplified or
  Traditional Chinese, Korean, Russian and common European languages, from
  the text itself.

Decoding the bytes (UTF-8, GB18030, Big5, Shift_JIS, windows-1252…) is left
to the caller; in the browser `TextDecoder` does it.
