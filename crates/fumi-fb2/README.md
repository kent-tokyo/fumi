# fumi-fb2

FictionBook (FB2) to XHTML converter for the fumi reader.

Part of [fumi](https://github.com/kent-tokyo/fumi). Parses an FB2 document
(`.fb2`; unzip `.fb2.zip` first) into metadata, one XHTML section per
top-level `<section>` of the main body, a nested table of contents, note
bodies with working note links, and the embedded `<binary>` images.
Decoding the text (FB2 is often windows-1251) is left to the caller.
