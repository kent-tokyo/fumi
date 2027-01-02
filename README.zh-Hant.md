# fumi：重視中日韓排版的可嵌入電子書與漫畫閱讀器

[English](README.md) · [日本語](README.ja.md) · [简体中文](README.zh-Hans.md) · 繁體中文 · [한국어](README.ko.md)

fumi（npm 套件名稱 fumi-reader）是開源的 Web 元件，讓開發者在自己的網站中呈現書籍。一個 HTML 標籤即可開啟 EPUB、PDF、漫畫壓縮檔等。解析由純 Rust 編譯的 WebAssembly 在瀏覽器內完成，不需伺服器端轉換。

[線上展示](https://kent-tokyo.github.io/fumi/demo.html) · [API 文件（英文）](packages/fumi-reader/README.md) · [npm](https://www.npmjs.com/package/fumi-reader) · [Web](https://kent-tokyo.github.io/fumi/zh-hant.html)

## 快速開始

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.13/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

```sh
npm install fumi-reader
```

## 特色

- 直排、縱中橫、著重號
- 注音與 ruby 標註
- 由右向左翻頁與雙頁顯示
- Big5、GBK / GB18030、Shift_JIS、EUC-KR 等編碼
- 依章節標題分割中文 TXT 小說
- 搜尋、書籤、螢光標示、筆記、朗讀、主題、OPDS 目錄
- 不依賴框架，附 TypeScript 型別
- 純 Rust：解析、轉換與繪製（包括所有相依套件）全部以 Rust 撰寫，不含 C / C++
- 核心 WebAssembly 模組 gzip 後小於 172 KB，其他格式按需載入
- 用 textBlocks() 擷取全書文字（供搜尋或語言模型使用）
- 支援以 Vite 或 webpack 5 打包

## 支援格式

EPUB 2/3, PDF, DjVu, CBZ, CBR, CB7, CBT, LZH, MOBI, AZW3, AZW4, FB2, TXT, HTML, MHTML, Markdown, DOC, DOCX, ODT, FODT, RTF, HWP, HWPX, CHM, UMD, PalmDOC, TCR, Aozora Bunko

## 不支援的項目

- 無法開啟帶 DRM 的書籍。
- 它是閱讀元件，不是藏書管理或編輯工具。
- 在瀏覽器中執行，請於用戶端載入。
- PDF 中未內嵌字型的文字需另行提供字型。

## 指南（英文）

- [Add an EPUB or PDF viewer to a web app (HTML, Vite, React, Vue)](docs/guides/embed.en.md)
- [Show vertical Japanese text with ruby (EPUB and Aozora Bunko)](docs/guides/japanese.en.md)
- [A web viewer for CBZ and manga (CBR, CB7 too)](docs/guides/comics.en.md)
- [Extract text from EPUB, PDF and other books in the browser](docs/guides/extract-text.en.md)
- [Choosing a browser e-book library: fumi, Epub.js, foliate-js, PDF.js](docs/guides/choose.en.md)

## FAQ

### 如何在網頁中顯示 EPUB？

以模組方式載入 fumi-reader.js，並放置設定了高度的 `<fumi-reader src="book.epub" controls></fumi-reader>`。

### 支援直排嗎？

支援。依書籍設定顯示，也可用 `writing-mode="vertical"` 強制直排。

### 選取的檔案會上傳嗎？

不會，檔案在瀏覽器內讀取。

### 授權條款是什麼？

MIT 或 Apache-2.0，任選其一。
