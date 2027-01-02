# CBZ・漫画の Web ビューア（CBR、CB7 も対応）

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.13/dist/fumi-reader.js"></script>
<fumi-reader src="/comics/vol1.cbz" controls direction="rtl" style="height: 80vh"></fumi-reader>
```

- 形式：画像の CBZ / ZIP、CBR、CB7、CBT、LZH、画像フォルダ。ページは自然順（`p2` は `p10` の前）。
- 右綴じは `ComicInfo.xml` から判定します。`direction="rtl"` で指定もできます。
- 見開き：`spread="auto"` / `"single"` / `"double"`。横長のページは単独で表示します。
- `flow="scrolled"` で縦スクロール（webtoon 形式）になります。
- `panel-view` でコマごとに送れます。コマは余白から検出するか、書庫内の `fumi-panels.json` で指定します。
- URL の大きな CBZ は、サーバーが Range リクエストに対応していれば分割して読み込みます。

DRM がかかったファイルは開けません。
