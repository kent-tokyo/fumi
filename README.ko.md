# fumi: 한중일 조판에 강한 임베드형 전자책·만화 리더

[English](README.md) · [日本語](README.ja.md) · [简体中文](README.zh-Hans.md) · [繁體中文](README.zh-Hant.md) · 한국어

fumi(npm 패키지 fumi-reader)는 자신의 사이트에 책을 보여 주려는 개발자를 위한 오픈소스 웹 컴포넌트입니다. HTML 태그 하나로 EPUB, PDF, 만화 압축 파일 등을 엽니다. 순수 Rust를 WebAssembly로 컴파일해 브라우저에서 해석하므로 서버 변환이 필요 없습니다.

[데모](https://kent-tokyo.github.io/fumi/demo.html) · [API 문서(영어)](packages/fumi-reader/README.md) · [npm](https://www.npmjs.com/package/fumi-reader) · [Web](https://kent-tokyo.github.io/fumi/ko.html)

## 빠른 시작

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

```sh
npm install fumi-reader
```

## 특징

- 세로쓰기, 가로중세로(縦中横), 강조점
- 루비 주석
- 오른쪽에서 왼쪽으로 넘기기와 두 쪽 보기
- EUC-KR, Shift_JIS, GB18030, Big5 등 인코딩
- 검색, 책갈피, 하이라이트, 메모, 읽어주기, 테마, OPDS 카탈로그
- 프레임워크 불필요, TypeScript 타입 포함
- 순수 Rust: 해석, 변환, 렌더링을 의존 라이브러리까지 모두 Rust로 작성했으며 C / C++를 쓰지 않습니다
- 핵심 WebAssembly 모듈은 gzip 172 KB 미만, 다른 형식은 필요할 때만 로드
- textBlocks()로 책 전체 텍스트를 추출(검색이나 언어 모델용)
- Vite·webpack 5 번들 지원

## 지원 형식

EPUB 2/3, PDF, DjVu, CBZ, CBR, CB7, CBT, LZH, MOBI, AZW3, AZW4, FB2, TXT, HTML, MHTML, Markdown, DOC, DOCX, ODT, FODT, RTF, HWP, HWPX, CHM, UMD, PalmDOC, TCR, Aozora Bunko

## 지원하지 않는 것

- DRM이 적용된 책은 열 수 없습니다.
- 리더 컴포넌트이며 서재 관리나 편집 도구가 아닙니다.
- 브라우저에서 동작하므로 클라이언트에서 불러와야 합니다.
- PDF에 내장되지 않은 글꼴의 글자는 글꼴을 지정해야 합니다.

## 가이드(영어)

- [Add an EPUB or PDF viewer to a web app (HTML, Vite, React, Vue)](docs/guides/embed.en.md)
- [Show vertical Japanese text with ruby (EPUB and Aozora Bunko)](docs/guides/japanese.en.md)
- [A web viewer for CBZ and manga (CBR, CB7 too)](docs/guides/comics.en.md)
- [Extract text from EPUB, PDF and other books in the browser](docs/guides/extract-text.en.md)
- [Choosing a browser e-book library: fumi, Epub.js, foliate-js, PDF.js](docs/guides/choose.en.md)

## FAQ

### 웹 페이지에 EPUB을 표시하려면?

fumi-reader.js를 모듈로 불러오고 높이를 지정한 `<fumi-reader src="book.epub" controls></fumi-reader>`를 배치합니다.

### 선택한 파일이 업로드되나요?

아니요. 브라우저 안에서 읽습니다.

### 라이선스는?

MIT 또는 Apache-2.0 중에서 선택합니다.
