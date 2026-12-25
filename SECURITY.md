# Security policy

fumi opens files from untrusted sources (EPUB, ZIP/CBZ, PDF and text), so
bugs in its parsers can matter. Reports are welcome.

## Supported versions

Security fixes go to the `main` branch and into the next release of the
`fumi-reader` npm package. Only the latest release is supported.

## Reporting a vulnerability

Please do not open a public issue. Report privately through GitHub:
**Security** tab → **Report a vulnerability** on
[kent-tokyo/fumi](https://github.com/kent-tokyo/fumi/security/advisories/new).

Include the affected crate or package, a description, and if possible a
file that reproduces the problem. You should hear back within a week.

A book's images, styles and fonts may be links to the web, which are
loaded unless the reader has `remote-content="block"`.

Examples of what is in scope:

- Crashes, hangs or unbounded memory use on crafted files (ZIP bombs,
  malformed EPUB, CBZ or PDF)
- Script in a book escaping the sandboxed iframe of `<fumi-reader>`, or
  reaching the embedding page
- Path traversal or reading outside an archive

Issues in [harumi](https://github.com/kent-tokyo/harumi) itself are best
reported there.
