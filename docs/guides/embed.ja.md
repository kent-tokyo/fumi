# Web アプリに EPUB / PDF ビューアを組み込む（HTML、Vite、React、Vue）

`fumi-reader` は `<fumi-reader>` というカスタム要素を定義します。フレームワークは不要です。
高さを指定し、ブラウザ側でだけ読み込んでください。

## HTML だけで使う（CDN）

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

## バンドラ（Vite、webpack 5）

```sh
npm install fumi-reader
```

```js
import "fumi-reader";
```

Worker と WASM ファイルもビルドに含まれます。Vite 7 以前では、Vite の設定に
`worker: { format: "es" }` を追加してください。

## React

```jsx
import { useEffect, useRef } from "react";

export function Book({ file }) {
  const ref = useRef(null);
  useEffect(() => {
    // サーバー側レンダリングで読み込まれないよう、ここで import します。
    import("fumi-reader").then(() => file && ref.current?.open(file));
  }, [file]);
  return <fumi-reader ref={ref} controls style={{ height: "80vh" }} />;
}
```

## Vue

`vite.config.js` で、カスタム要素であることをテンプレートコンパイラに伝えます。

```js
vue({ template: { compilerOptions: { isCustomElement: (tag) => tag === "fumi-reader" } } })
```

クライアント側で `import "fumi-reader"` し、テンプレートで `<fumi-reader>` を使います。

## 利用者が選んだファイルを開く

```js
input.onchange = () => reader.open(input.files[0]);
```

ファイルはブラウザ内で読み込まれ、アップロードされません。

## 何も表示されないとき

Worker や WASM ファイルを読み込めない場合や、Content-Security-Policy が本のフレームを
止めた場合、`open()` は失敗し `fumi-error` が発生します。必要な設定は
[API 文書](https://kent-tokyo.github.io/fumi/api.html)を参照してください。
