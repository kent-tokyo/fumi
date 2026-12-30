# Show vertical Japanese text with ruby (EPUB and Aozora Bunko)

fumi follows the writing mode and page direction each book declares, so
vertical (tategaki) books with right-to-left pages need no settings. Ruby
(furigana), tate-chu-yoko and emphasis dots are shown.

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/neko.zip" controls ui-lang="ja" style="height: 80vh"></fumi-reader>
```

## Aozora Bunko files

The distributed `.zip` (with illustrations) and `.txt` files, in UTF-8 or
Shift_JIS, open directly. The notation for ruby, emphasis, headings and
kanbun marks is turned into real markup.

## Override the book

- `writing-mode="vertical"` or `"horizontal"` sets the writing mode.
- `direction="rtl"` or `"ltr"` sets the page direction.
- `font-family="serif"` uses a Mincho face, `"sans-serif"` a Gothic face.

## Search, copy and read aloud

Search and copied text leave ruby readings out. Read-aloud speaks a word with
ruby by its reading.

[Try it in the demo](https://kent-tokyo.github.io/fumi/demo.html).
