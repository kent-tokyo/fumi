# fumi-aozora

Aozora Bunko (青空文庫) text and XHTML to ruby-annotated XHTML converter for the fumi reader.

Part of [fumi](https://github.com/kent-tokyo/fumi). Converts Aozora Bunko
text (`.txt`, the distributed `.zip` with illustrations, or XHTML) into
XHTML with ruby, emphasis marks (傍点), headings and a table of contents,
indentation, bottom alignment, page breaks, images and Unicode gaiji.
Shift_JIS decoding is an optional feature (on by default; turn it off for
smaller WASM builds).
