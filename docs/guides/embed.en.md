# Add an EPUB or PDF viewer to a web app (HTML, Vite, React, Vue)

`fumi-reader` defines the `<fumi-reader>` custom element. It works without a
framework. Give it a height, and import it in the browser only.

## Plain HTML, from a CDN

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

## Bundlers (Vite, webpack 5)

```sh
npm install fumi-reader
```

```js
import "fumi-reader";
```

The worker and the WASM files become part of the build. With Vite 7 or
earlier, add `worker: { format: "es" }` to the Vite config.

## React

```jsx
import { useEffect, useRef } from "react";

export function Book({ file }) {
  const ref = useRef(null);
  useEffect(() => {
    // Imported here so that server rendering never loads it.
    import("fumi-reader").then(() => file && ref.current?.open(file));
  }, [file]);
  return <fumi-reader ref={ref} controls style={{ height: "80vh" }} />;
}
```

## Vue

Tell the template compiler that the tag is a custom element, in
`vite.config.js`:

```js
vue({ template: { compilerOptions: { isCustomElement: (tag) => tag === "fumi-reader" } } })
```

Then `import "fumi-reader"` in client code and use `<fumi-reader>` in the
template.

## Open a file the visitor picks

```js
input.onchange = () => reader.open(input.files[0]);
```

The file is read in the browser. It is not uploaded.

## If nothing opens

`open()` rejects, and the element fires `fumi-error`, when the worker or a WASM
file cannot be loaded or a Content-Security-Policy blocks the book's frame. See
the [API](https://kent-tokyo.github.io/fumi/api.html) for the policy a page needs.
