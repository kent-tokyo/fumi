# fumi：重视中日韩排版的可嵌入电子书与漫画阅读器

[English](README.md) · [日本語](README.ja.md) · 简体中文 · [繁體中文](README.zh-Hant.md) · [한국어](README.ko.md)

fumi（npm 包名 fumi-reader）是开源的 Web 组件，供开发者在自己的网站中展示书籍。一个 HTML 标签即可打开 EPUB、PDF、漫画压缩包等。解析在浏览器内由纯 Rust 编译的 WebAssembly 完成，无需服务器端转换。

[在线演示](https://kent-tokyo.github.io/fumi/demo.html) · [API 文档（英文）](packages/fumi-reader/README.md) · [npm](https://www.npmjs.com/package/fumi-reader) · [Web](https://kent-tokyo.github.io/fumi/zh-hans.html)

## 快速开始

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

```sh
npm install fumi-reader
```

## 特点

- 竖排、纵中横、着重号
- 注音与 ruby 标注
- 从右向左翻页与双页显示
- GBK / GB18030、Big5、Shift_JIS、EUC-KR 等编码
- 按章节标题切分中文 TXT 小说（第…回、第…章、卷…）
- 搜索、书签、高亮、笔记、朗读、主题、OPDS 目录
- 不依赖框架，附带 TypeScript 类型
- 纯 Rust：解析、转换和渲染（包括所有依赖库）全部用 Rust 编写，不含 C / C++
- 核心 WebAssembly 模块 gzip 后小于 172 KB，其他格式按需加载
- 用 textBlocks() 提取全书文本（用于搜索或语言模型）
- 支持用 Vite 或 webpack 5 打包

## 支持的格式

EPUB 2/3, PDF, DjVu, CBZ, CBR, CB7, CBT, LZH, MOBI, AZW3, AZW4, FB2, TXT, HTML, MHTML, Markdown, DOC, DOCX, ODT, FODT, RTF, HWP, HWPX, CHM, UMD, PalmDOC, TCR, Aozora Bunko

## 不支持的内容

- 无法打开带 DRM 的书籍。
- 它是阅读组件，不是书库管理或编辑工具。
- 在浏览器中运行，请在客户端加载。
- PDF 中未嵌入字体的文字需要另行提供字体。

## 指南（英文）

- [Add an EPUB or PDF viewer to a web app (HTML, Vite, React, Vue)](docs/guides/embed.en.md)
- [Show vertical Japanese text with ruby (EPUB and Aozora Bunko)](docs/guides/japanese.en.md)
- [A web viewer for CBZ and manga (CBR, CB7 too)](docs/guides/comics.en.md)
- [Extract text from EPUB, PDF and other books in the browser](docs/guides/extract-text.en.md)
- [Choosing a browser e-book library: fumi, Epub.js, foliate-js, PDF.js](docs/guides/choose.en.md)

## FAQ

### 如何在网页中显示 EPUB？

以模块方式加载 fumi-reader.js，并放置设置了高度的 `<fumi-reader src="book.epub" controls></fumi-reader>`。

### 能打开 GBK 编码的 TXT 小说吗？

可以。编码和语言会自动检测。

### 选择的文件会被上传吗？

不会，文件在浏览器内读取。

### 许可证是什么？

MIT 或 Apache-2.0，任选其一。
