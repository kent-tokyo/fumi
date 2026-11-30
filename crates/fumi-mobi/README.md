# fumi-mobi

MOBI, AZW and AZW3 (KF8) to EPUB converter for the fumi reader.

Part of [fumi](https://github.com/kent-tokyo/fumi). Reads DRM-free Mobipocket
and Kindle books: PalmDOC and HUFF/CDIC text compression, EXTH metadata,
images and embedded fonts, the KF8 skeleton/fragment layout with its links,
styles and table of contents, and old MOBI 6 books with `filepos` links and
page breaks. Each book is repacked as an EPUB 3. Encrypted books are
rejected.
