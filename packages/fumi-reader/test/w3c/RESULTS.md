## W3C EPUB tests (w3c/epub-tests@41a08f9)

| | Chromium | WebKit | Firefox |
|---|---:|---:|---:|
| passed | 106 | 106 | 107 |
| failed | 14 | 14 | 13 |
| not checked by machine | 86 | 86 | 86 |

✅ pass · ❌ fail · — not applicable or not checked by machine (reason in the last column)


### Content documents and fonts

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [cnt-css-fonts_ot](https://w3c.github.io/epub-tests/#cnt-css-fonts_ot) | ✅ | ✅ | ✅ |  |
| [cnt-css-fonts_tt](https://w3c.github.io/epub-tests/#cnt-css-fonts_tt) | ✅ | ✅ | ✅ |  |
| [cnt-css-fonts_woff](https://w3c.github.io/epub-tests/#cnt-css-fonts_woff) | ✅ | ✅ | ✅ |  |
| [cnt-css-fonts_woff2](https://w3c.github.io/epub-tests/#cnt-css-fonts_woff2) | ✅ | ✅ | ✅ |  |
| [cnt-mathml-support](https://w3c.github.io/epub-tests/#cnt-mathml-support) | ✅ | ✅ | ✅ |  |
| [cnt-svg-css](https://w3c.github.io/epub-tests/#cnt-svg-css) | ✅ | ✅ | ✅ |  |
| [cnt-svg-css-inclusion](https://w3c.github.io/epub-tests/#cnt-svg-css-inclusion) | ✅ | ✅ | ✅ |  |
| [cnt-svg-css-reference](https://w3c.github.io/epub-tests/#cnt-svg-css-reference) | ✅ | ✅ | ✅ |  |
| [cnt-svg-embedded](https://w3c.github.io/epub-tests/#cnt-svg-embedded) | ✅ | ✅ | ✅ |  |
| [cnt-svg-support](https://w3c.github.io/epub-tests/#cnt-svg-support) | ✅ | ✅ | ✅ |  |
| [cnt-xhtml-support](https://w3c.github.io/epub-tests/#cnt-xhtml-support) | ✅ | ✅ | ✅ |  |

### CSS (EPUB prefixed properties, CJK typesetting)

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [css-epub-hyphens](https://w3c.github.io/epub-tests/#css-epub-hyphens) | ✅ | ✅ | ✅ |  |
| [css-epub-line-break](https://w3c.github.io/epub-tests/#css-epub-line-break) | ✅ | ✅ | ✅ |  |
| [css-epub-text-align-last](https://w3c.github.io/epub-tests/#css-epub-text-align-last) | ✅ | ✅ | ✅ |  |
| [css-epub-text-combine-horizontal](https://w3c.github.io/epub-tests/#css-epub-text-combine-horizontal) | ✅ | ✅ | ✅ |  |
| [css-epub-text-emphasis](https://w3c.github.io/epub-tests/#css-epub-text-emphasis) | ✅ | ✅ | ✅ |  |
| [css-epub-text-orientation](https://w3c.github.io/epub-tests/#css-epub-text-orientation) | ✅ | ✅ | ✅ |  |
| [css-epub-text-transform](https://w3c.github.io/epub-tests/#css-epub-text-transform) | ❌ | ✅ | ✅ | {"tt":"none","wm":"vertical-rl"} |
| [css-epub-text-underline-position](https://w3c.github.io/epub-tests/#css-epub-text-underline-position) | ✅ | ✅ | ✅ |  |
| [css-epub-word-break](https://w3c.github.io/epub-tests/#css-epub-word-break) | ✅ | ✅ | ✅ |  |
| [css-epub-writing-mode](https://w3c.github.io/epub-tests/#css-epub-writing-mode) | ✅ | ✅ | ✅ |  |

### Layout (fixed layout, spreads)

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [fxl-layout-duplication](https://w3c.github.io/epub-tests/#fxl-layout-duplication) | — | — | — | authoring errors (EPUBCheck); a reader may show the book |
| [fxl-page-spread-break](https://w3c.github.io/epub-tests/#fxl-page-spread-break) | ✅ | ✅ | ✅ |  |
| [fxl-page-spread-center](https://w3c.github.io/epub-tests/#fxl-page-spread-center) | ✅ | ✅ | ✅ |  |
| [fxl-spine-overrides_behave-as-global](https://w3c.github.io/epub-tests/#fxl-spine-overrides_behave-as-global) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false]],"got":[true,true]} |
| [fxl-spine-overrides_behave-as-global-bis](https://w3c.github.io/epub-tests/#fxl-spine-overrides_behave-as-global-bis) | ❌ | ❌ | ❌ | {"want":[[0,false],[1,true],[2,false]],"got":[false,false,false]} |
| [fxl-spine-overrides_duplicate](https://w3c.github.io/epub-tests/#fxl-spine-overrides_duplicate) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false]],"got":[true,true]} |
| [lay-fxl-layout-default](https://w3c.github.io/epub-tests/#lay-fxl-layout-default) | ✅ | ✅ | ✅ |  |
| [lay-fxl-layout-pre-paginated](https://w3c.github.io/epub-tests/#lay-fxl-layout-pre-paginated) | ✅ | ✅ | ✅ |  |
| [lay-fxl-layout-pre-paginated-spreads](https://w3c.github.io/epub-tests/#lay-fxl-layout-pre-paginated-spreads) | ✅ | ✅ | ✅ |  |
| [lay-fxl-orientation-default](https://w3c.github.io/epub-tests/#lay-fxl-orientation-default) | — | — | — | optional rendering hint, or judged by eye |
| [lay-fxl-orientation-landscape](https://w3c.github.io/epub-tests/#lay-fxl-orientation-landscape) | — | — | — | optional rendering hint, or judged by eye |
| [lay-fxl-page-spread-combined](https://w3c.github.io/epub-tests/#lay-fxl-page-spread-combined) | ✅ | ✅ | ✅ |  |
| [lay-fxl-page-spread-left](https://w3c.github.io/epub-tests/#lay-fxl-page-spread-left) | ✅ | ✅ | ✅ |  |
| [lay-fxl-page-spread-right](https://w3c.github.io/epub-tests/#lay-fxl-page-spread-right) | ✅ | ✅ | ✅ |  |
| [lay-fxl-spread-auto](https://w3c.github.io/epub-tests/#lay-fxl-spread-auto) | ✅ | ✅ | ✅ |  |
| [lay-fxl-spread-both](https://w3c.github.io/epub-tests/#lay-fxl-spread-both) | ✅ | ✅ | ✅ |  |
| [lay-fxl-spread-default](https://w3c.github.io/epub-tests/#lay-fxl-spread-default) | ✅ | ✅ | ✅ |  |
| [lay-fxl-spread-landscape](https://w3c.github.io/epub-tests/#lay-fxl-spread-landscape) | ✅ | ✅ | ✅ |  |
| [lay-fxl-spread-none](https://w3c.github.io/epub-tests/#lay-fxl-spread-none) | ✅ | ✅ | ✅ |  |
| [lay-fxl-svg-icb_multi](https://w3c.github.io/epub-tests/#lay-fxl-svg-icb_multi) | — | — | — | optional rendering hint, or judged by eye |
| [lay-fxl-xhtml-icb](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb) | ✅ | ✅ | ✅ |  |
| [lay-fxl-xhtml-icb_device_sizes](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_device_sizes) | ✅ | ❌ | ✅ | {"inner":[[984,517]],"box":[984,494]} |
| [lay-fxl-xhtml-icb_invalid_meta](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_invalid_meta) | ✅ | ✅ | ✅ |  |
| [lay-fxl-xhtml-icb_multi](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_multi) | ✅ | ✅ | ✅ |  |
| [lay-fxl-xhtml-icb_multi_declarations](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_multi_declarations) | ✅ | ✅ | ✅ |  |
| [lay-fxl-xhtml-icb_repeated-in-meta](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_repeated-in-meta) | ✅ | ✅ | ✅ |  |
| [lay-fxl-xhtml-icb_units](https://w3c.github.io/epub-tests/#lay-fxl-xhtml-icb_units) | ✅ | ✅ | ✅ |  |
| [lay-page-layout-both](https://w3c.github.io/epub-tests/#lay-page-layout-both) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false],[2,true]],"got":[true,true,true]} |
| [lay-page-layout-both-spread](https://w3c.github.io/epub-tests/#lay-page-layout-both-spread) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false],[2,true],[3,false],[4,true]],"got":[true,true,true,true,true]} |
| [lay-pkg-flow-paginated](https://w3c.github.io/epub-tests/#lay-pkg-flow-paginated) | — | — | — | optional rendering hint, or judged by eye |
| [lay-pkg-flow-scrolled-continuous](https://w3c.github.io/epub-tests/#lay-pkg-flow-scrolled-continuous) | — | — | — | optional rendering hint, or judged by eye |
| [lay-pkg-flow-scrolled-doc](https://w3c.github.io/epub-tests/#lay-pkg-flow-scrolled-doc) | — | — | — | optional rendering hint, or judged by eye |
| [lay-pp-embedded-images](https://w3c.github.io/epub-tests/#lay-pp-embedded-images) | — | — | — | large books, run with fetch.py --large |
| [lay-pp-embedded-images-svg](https://w3c.github.io/epub-tests/#lay-pp-embedded-images-svg) | — | — | — | large books, run with fetch.py --large |
| [lay-pp-images-in-spine](https://w3c.github.io/epub-tests/#lay-pp-images-in-spine) | — | — | — | large books, run with fetch.py --large |
| [lay-pp-images-mixed](https://w3c.github.io/epub-tests/#lay-pp-images-mixed) | — | — | — | large books, run with fetch.py --large |
| [lay-pp-layout-default](https://w3c.github.io/epub-tests/#lay-pp-layout-default) | ✅ | ✅ | ✅ |  |
| [lay-pp-layout-duplication](https://w3c.github.io/epub-tests/#lay-pp-layout-duplication) | — | — | — | authoring errors (EPUBCheck); a reader may show the book |
| [lay-pp-layout-pre-paginated](https://w3c.github.io/epub-tests/#lay-pp-layout-pre-paginated) | ✅ | ✅ | ✅ |  |
| [lay-pp-layout-pre-paginated-spreads](https://w3c.github.io/epub-tests/#lay-pp-layout-pre-paginated-spreads) | ✅ | ✅ | ✅ |  |
| [lay-pp-page-spread-combined](https://w3c.github.io/epub-tests/#lay-pp-page-spread-combined) | ✅ | ✅ | ✅ |  |
| [lay-pp-page-spread-left](https://w3c.github.io/epub-tests/#lay-pp-page-spread-left) | ✅ | ✅ | ✅ |  |
| [lay-pp-page-spread-right](https://w3c.github.io/epub-tests/#lay-pp-page-spread-right) | ✅ | ✅ | ✅ |  |
| [lay-pp-spine-overrides_behave-as-global](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_behave-as-global) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false]],"got":[true,true]} |
| [lay-pp-spine-overrides_behave-as-global-bis](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_behave-as-global-bis) | ❌ | ❌ | ❌ | {"want":[[0,false],[1,true],[2,false]],"got":[false,false,false]} |
| [lay-pp-spine-overrides_image-only-pp](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_image-only-pp) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false]],"got":[true,true]} |
| [lay-pp-spine-overrides_image-only-reflow](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_image-only-reflow) | ❌ | ❌ | ❌ | {"want":[[0,false],[1,true],[2,false]],"got":[false,false,false]} |
| [lay-pp-spine-overrides_image-spine-pp](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_image-spine-pp) | ❌ | ❌ | ❌ | {"want":[[0,true],[1,false]],"got":[true,true]} |
| [lay-pp-spine-overrides_image-spine-reflow](https://w3c.github.io/epub-tests/#lay-pp-spine-overrides_image-spine-reflow) | ❌ | ❌ | ❌ | {"want":[[0,false],[1,true],[2,false]],"got":[false,false,false]} |
| [lay-pp-spread-none](https://w3c.github.io/epub-tests/#lay-pp-spread-none) | ✅ | ✅ | ✅ |  |
| [lay-pp-svg-icb_multi](https://w3c.github.io/epub-tests/#lay-pp-svg-icb_multi) | — | — | — | optional rendering hint, or judged by eye |
| [lay-pp-xhtml-icb](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb) | ✅ | ✅ | ✅ |  |
| [lay-pp-xhtml-icb_invalid_meta](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb_invalid_meta) | ✅ | ✅ | ✅ |  |
| [lay-pp-xhtml-icb_multi](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb_multi) | ✅ | ✅ | ✅ |  |
| [lay-pp-xhtml-icb_multi_declarations](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb_multi_declarations) | ✅ | ✅ | ✅ |  |
| [lay-pp-xhtml-icb_repeated-in-meta](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb_repeated-in-meta) | ✅ | ✅ | ✅ |  |
| [lay-pp-xhtml-icb_units](https://w3c.github.io/epub-tests/#lay-pp-xhtml-icb_units) | ✅ | ✅ | ✅ |  |
| [lay-reflow-align-x-center](https://w3c.github.io/epub-tests/#lay-reflow-align-x-center) | — | — | — | optional rendering hint, or judged by eye |
| [lay-rendition-flow-pre-pag](https://w3c.github.io/epub-tests/#lay-rendition-flow-pre-pag) | ❌ | ❌ | ❌ | {"want":[[0,false],[1,true],[2,true],[3,false]],"got":[false,false,false,false]} |
| [lay-roll-embedded-images](https://w3c.github.io/epub-tests/#lay-roll-embedded-images) | — | — | — | large books, run with fetch.py --large |
| [lay-roll-embedded-images-svg](https://w3c.github.io/epub-tests/#lay-roll-embedded-images-svg) | — | — | — | large books, run with fetch.py --large |
| [lay-roll-images-in-spine](https://w3c.github.io/epub-tests/#lay-roll-images-in-spine) | — | — | — | large books, run with fetch.py --large |
| [lay-roll-images-mixed](https://w3c.github.io/epub-tests/#lay-roll-images-mixed) | — | — | — | large books, run with fetch.py --large |
| [lay-viewport-meta-prop](https://w3c.github.io/epub-tests/#lay-viewport-meta-prop) | ✅ | ✅ | ✅ |  |

### Media overlays

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [mol-audio](https://w3c.github.io/epub-tests/#mol-audio) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-audio-exceeding-clipend](https://w3c.github.io/epub-tests/#mol-audio-exceeding-clipend) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-audio-no-clipbegin](https://w3c.github.io/epub-tests/#mol-audio-no-clipbegin) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-audio-no-clipend](https://w3c.github.io/epub-tests/#mol-audio-no-clipend) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-css](https://w3c.github.io/epub-tests/#mol-css) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-ignore](https://w3c.github.io/epub-tests/#mol-ignore) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-navigation](https://w3c.github.io/epub-tests/#mol-navigation) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml](https://w3c.github.io/epub-tests/#mol-support_xhtml) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml-fxl](https://w3c.github.io/epub-tests/#mol-support_xhtml-fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml-load](https://w3c.github.io/epub-tests/#mol-support_xhtml-load) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml-load-fxl](https://w3c.github.io/epub-tests/#mol-support_xhtml-load-fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml-load-next](https://w3c.github.io/epub-tests/#mol-support_xhtml-load-next) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-support_xhtml-load-next-fxl](https://w3c.github.io/epub-tests/#mol-support_xhtml-load-next-fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization](https://w3c.github.io/epub-tests/#mol-timing-synchronization) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization_fxl](https://w3c.github.io/epub-tests/#mol-timing-synchronization_fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization_multiple_audio](https://w3c.github.io/epub-tests/#mol-timing-synchronization_multiple_audio) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization_multiple_audio-fxl](https://w3c.github.io/epub-tests/#mol-timing-synchronization_multiple_audio-fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization_svg](https://w3c.github.io/epub-tests/#mol-timing-synchronization_svg) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-timing-synchronization_svg-fxl](https://w3c.github.io/epub-tests/#mol-timing-synchronization_svg-fxl) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-tts_multi](https://w3c.github.io/epub-tests/#mol-tts_multi) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |
| [mol-tts_single](https://w3c.github.io/epub-tests/#mol-tts_single) | — | — | — | media overlays: audio playback is checked in test/e2e.mjs, not against these books |

### Navigation

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [nav-access](https://w3c.github.io/epub-tests/#nav-access) | ✅ | ✅ | ✅ |  |
| [nav-activation](https://w3c.github.io/epub-tests/#nav-activation) | ✅ | ✅ | ✅ |  |
| [nav-non-text_img](https://w3c.github.io/epub-tests/#nav-non-text_img) | ✅ | ✅ | ✅ |  |
| [nav-non-text_img_title](https://w3c.github.io/epub-tests/#nav-non-text_img_title) | ✅ | ✅ | ✅ |  |
| [nav-spine_in-spine](https://w3c.github.io/epub-tests/#nav-spine_in-spine) | ✅ | ✅ | ✅ |  |
| [nav-spine_in-spine-hidden-toc-css](https://w3c.github.io/epub-tests/#nav-spine_in-spine-hidden-toc-css) | ✅ | ✅ | ✅ |  |
| [nav-spine_in-spine-hidden-toc-html](https://w3c.github.io/epub-tests/#nav-spine_in-spine-hidden-toc-html) | ✅ | ✅ | ✅ |  |
| [nav-spine_in-spine-no-list-style](https://w3c.github.io/epub-tests/#nav-spine_in-spine-no-list-style) | ✅ | ✅ | ✅ |  |
| [nav-spine_not-in-spine](https://w3c.github.io/epub-tests/#nav-spine_not-in-spine) | ✅ | ✅ | ✅ |  |

### Container (OCF), font obfuscation

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [ocf-font_obfuscation](https://w3c.github.io/epub-tests/#ocf-font_obfuscation) | ✅ | ✅ | ✅ |  |
| [ocf-font_obfuscation_bis](https://w3c.github.io/epub-tests/#ocf-font_obfuscation_bis) | ✅ | ✅ | ✅ |  |
| [ocf-metainf-inc](https://w3c.github.io/epub-tests/#ocf-metainf-inc) | ✅ | ✅ | ✅ |  |
| [ocf-metainf-manifest](https://w3c.github.io/epub-tests/#ocf-metainf-manifest) | ✅ | ✅ | ✅ |  |
| [ocf-package_arbitrary](https://w3c.github.io/epub-tests/#ocf-package_arbitrary) | ✅ | ✅ | ✅ |  |
| [ocf-package_multiple](https://w3c.github.io/epub-tests/#ocf-package_multiple) | ✅ | ✅ | ✅ |  |
| [ocf-url_link-leaking-relative](https://w3c.github.io/epub-tests/#ocf-url_link-leaking-relative) | ✅ | ✅ | ✅ |  |
| [ocf-url_link-path-absolute](https://w3c.github.io/epub-tests/#ocf-url_link-path-absolute) | ✅ | ✅ | ✅ |  |
| [ocf-url_link-relative](https://w3c.github.io/epub-tests/#ocf-url_link-relative) | ✅ | ✅ | ✅ |  |
| [ocf-url_manifest](https://w3c.github.io/epub-tests/#ocf-url_manifest) | ✅ | ✅ | ✅ |  |
| [ocf-url_origin](https://w3c.github.io/epub-tests/#ocf-url_origin) | — | — | — | fumi never runs a book's scripts |
| [ocf-url_parse-leaking-relative](https://w3c.github.io/epub-tests/#ocf-url_parse-leaking-relative) | — | — | — | fumi never runs a book's scripts |
| [ocf-url_parse-path-absolute](https://w3c.github.io/epub-tests/#ocf-url_parse-path-absolute) | — | — | — | fumi never runs a book's scripts |
| [ocf-url_relative](https://w3c.github.io/epub-tests/#ocf-url_relative) | ✅ | ✅ | ✅ |  |
| [ocf-zip-comp](https://w3c.github.io/epub-tests/#ocf-zip-comp) | — | — | — | the W3C builds this book from the same sources with Deflate, so it carries no error to raise |
| [ocf-zip-mult](https://w3c.github.io/epub-tests/#ocf-zip-mult) | — | — | — | the W3C builds this book from the same sources as one segment, so it carries no error to raise |

### Package document

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [pkg-collections-unknown](https://w3c.github.io/epub-tests/#pkg-collections-unknown) | ✅ | ✅ | ✅ |  |
| [pkg-creator-order](https://w3c.github.io/epub-tests/#pkg-creator-order) | ✅ | ✅ | ✅ |  |
| [pkg-dir-auto_root-rtl](https://w3c.github.io/epub-tests/#pkg-dir-auto_root-rtl) | — | — | — | reading system interface: needs a person |
| [pkg-dir-auto_root-unset](https://w3c.github.io/epub-tests/#pkg-dir-auto_root-unset) | — | — | — | reading system interface: needs a person |
| [pkg-dir_but_not_content](https://w3c.github.io/epub-tests/#pkg-dir_but_not_content) | ✅ | ✅ | ✅ |  |
| [pkg-dir_creator-rtl](https://w3c.github.io/epub-tests/#pkg-dir_creator-rtl) | — | — | — | reading system interface: needs a person |
| [pkg-dir_rtl-root-ltr](https://w3c.github.io/epub-tests/#pkg-dir_rtl-root-ltr) | — | — | — | reading system interface: needs a person |
| [pkg-dir_rtl-root-unset](https://w3c.github.io/epub-tests/#pkg-dir_rtl-root-unset) | — | — | — | reading system interface: needs a person |
| [pkg-dir_unset-root-rtl](https://w3c.github.io/epub-tests/#pkg-dir_unset-root-rtl) | — | — | — | reading system interface: needs a person |
| [pkg-dir_unset-root-unset](https://w3c.github.io/epub-tests/#pkg-dir_unset-root-unset) | — | — | — | reading system interface: needs a person |
| [pkg-lang_but_not_content](https://w3c.github.io/epub-tests/#pkg-lang_but_not_content) | ✅ | ✅ | ✅ |  |
| [pkg-linked-records](https://w3c.github.io/epub-tests/#pkg-linked-records) | ✅ | ✅ | ✅ |  |
| [pkg-manifest-unknown](https://w3c.github.io/epub-tests/#pkg-manifest-unknown) | ✅ | ✅ | ✅ |  |
| [pkg-manifest-unlisted-resource](https://w3c.github.io/epub-tests/#pkg-manifest-unlisted-resource) | ❌ | ❌ | ❌ | red image width 800 |
| [pkg-meta-unknown](https://w3c.github.io/epub-tests/#pkg-meta-unknown) | ✅ | ✅ | ✅ |  |
| [pkg-meta-whitespace](https://w3c.github.io/epub-tests/#pkg-meta-whitespace) | ✅ | ✅ | ✅ |  |
| [pkg-spine-duplicate-item-hyperlink](https://w3c.github.io/epub-tests/#pkg-spine-duplicate-item-hyperlink) | — | — | — | reading system interface: needs a person |
| [pkg-spine-duplicate-item-rendering](https://w3c.github.io/epub-tests/#pkg-spine-duplicate-item-rendering) | ✅ | ✅ | ✅ |  |
| [pkg-spine-duplicate-item-ui](https://w3c.github.io/epub-tests/#pkg-spine-duplicate-item-ui) | — | — | — | reading system interface: needs a person |
| [pkg-spine-nonlinear-activation](https://w3c.github.io/epub-tests/#pkg-spine-nonlinear-activation) | ✅ | ✅ | ✅ |  |
| [pkg-spine-order](https://w3c.github.io/epub-tests/#pkg-spine-order) | ✅ | ✅ | ✅ |  |
| [pkg-spine-order-svg](https://w3c.github.io/epub-tests/#pkg-spine-order-svg) | ✅ | ✅ | ✅ |  |
| [pkg-spine-progression-default](https://w3c.github.io/epub-tests/#pkg-spine-progression-default) | ✅ | ✅ | ✅ |  |
| [pkg-spine-progression-pre-paginated](https://w3c.github.io/epub-tests/#pkg-spine-progression-pre-paginated) | ✅ | ✅ | ✅ |  |
| [pkg-spine-progression_ltr](https://w3c.github.io/epub-tests/#pkg-spine-progression_ltr) | ✅ | ✅ | ✅ |  |
| [pkg-spine-progression_rtl](https://w3c.github.io/epub-tests/#pkg-spine-progression_rtl) | ✅ | ✅ | ✅ |  |
| [pkg-spine-unknown](https://w3c.github.io/epub-tests/#pkg-spine-unknown) | ✅ | ✅ | ✅ |  |
| [pkg-title-order](https://w3c.github.io/epub-tests/#pkg-title-order) | ✅ | ✅ | ✅ |  |
| [pkg-unique-id](https://w3c.github.io/epub-tests/#pkg-unique-id) | — | — | — | reading system interface: needs a person |
| [pkg-unique-id_duplicate](https://w3c.github.io/epub-tests/#pkg-unique-id_duplicate) | — | — | — | reading system interface: needs a person |
| [pkg-version-backward](https://w3c.github.io/epub-tests/#pkg-version-backward) | ✅ | ✅ | ✅ |  |

### Structural semantics

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [pss-support](https://w3c.github.io/epub-tests/#pss-support) | ✅ | ✅ | ✅ |  |
| [pss-support_ignore-title](https://w3c.github.io/epub-tests/#pss-support_ignore-title) | — | — | — | not checked |

### Publication resources

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [pub-cmt-avif](https://w3c.github.io/epub-tests/#pub-cmt-avif) | ✅ | ✅ | ✅ |  |
| [pub-cmt-gif](https://w3c.github.io/epub-tests/#pub-cmt-gif) | ✅ | ✅ | ✅ |  |
| [pub-cmt-jpeg](https://w3c.github.io/epub-tests/#pub-cmt-jpeg) | ✅ | ✅ | ✅ |  |
| [pub-cmt-jxl](https://w3c.github.io/epub-tests/#pub-cmt-jxl) | — | — | — | JPEG XL decodes only where the browser does |
| [pub-cmt-mp3](https://w3c.github.io/epub-tests/#pub-cmt-mp3) | — | — | — | audio playback |
| [pub-cmt-mp4](https://w3c.github.io/epub-tests/#pub-cmt-mp4) | — | — | — | audio playback |
| [pub-cmt-opus](https://w3c.github.io/epub-tests/#pub-cmt-opus) | — | — | — | audio playback |
| [pub-cmt-png](https://w3c.github.io/epub-tests/#pub-cmt-png) | ✅ | ✅ | ✅ |  |
| [pub-cmt-svg](https://w3c.github.io/epub-tests/#pub-cmt-svg) | ✅ | ✅ | ✅ |  |
| [pub-cmt-webp](https://w3c.github.io/epub-tests/#pub-cmt-webp) | ✅ | ✅ | ✅ |  |
| [pub-data-urls_browsing-context](https://w3c.github.io/epub-tests/#pub-data-urls_browsing-context) | — | — | — | links and network consent: needs a person |
| [pub-data-urls_top-level-content](https://w3c.github.io/epub-tests/#pub-data-urls_top-level-content) | — | — | — | links and network consent: needs a person |
| [pub-external-links](https://w3c.github.io/epub-tests/#pub-external-links) | — | — | — | links and network consent: needs a person |
| [pub-external-links_consent](https://w3c.github.io/epub-tests/#pub-external-links_consent) | — | — | — | links and network consent: needs a person |
| [pub-file-urls](https://w3c.github.io/epub-tests/#pub-file-urls) | — | — | — | links and network consent: needs a person |
| [pub-foreign_bad-fallback](https://w3c.github.io/epub-tests/#pub-foreign_bad-fallback) | ✅ | ✅ | ✅ |  |
| [pub-foreign_image](https://w3c.github.io/epub-tests/#pub-foreign_image) | ✅ | ✅ | ✅ |  |
| [pub-foreign_json-spine](https://w3c.github.io/epub-tests/#pub-foreign_json-spine) | ✅ | ✅ | ✅ |  |
| [pub-foreign_xml-spine](https://w3c.github.io/epub-tests/#pub-foreign_xml-spine) | ✅ | ✅ | ✅ |  |
| [pub-foreign_xml-suffix-spine](https://w3c.github.io/epub-tests/#pub-foreign_xml-suffix-spine) | ✅ | ✅ | ✅ |  |
| [pub-xml-external-id](https://w3c.github.io/epub-tests/#pub-xml-external-id) | — | — | — | authoring errors (EPUBCheck); a reader may show the book |
| [pub-xml-names](https://w3c.github.io/epub-tests/#pub-xml-names) | — | — | — | authoring errors (EPUBCheck); a reader may show the book |
| [pub-xml-non-validating_comment](https://w3c.github.io/epub-tests/#pub-xml-non-validating_comment) | ✅ | ✅ | ✅ |  |
| [pub-xml-non-validating_unclosed](https://w3c.github.io/epub-tests/#pub-xml-non-validating_unclosed) | — | — | — | authoring errors (EPUBCheck); a reader may show the book |

### Scripting

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [scr-not-support_ccscript-modify-host](https://w3c.github.io/epub-tests/#scr-not-support_ccscript-modify-host) | — | — | — | fumi never runs a book's scripts |
| [scr-not-support_ccscript-modify-size](https://w3c.github.io/epub-tests/#scr-not-support_ccscript-modify-size) | — | — | — | fumi never runs a book's scripts |
| [scr-readingsystem-features](https://w3c.github.io/epub-tests/#scr-readingsystem-features) | — | — | — | fumi never runs a book's scripts |
| [scr-readingsystem-support](https://w3c.github.io/epub-tests/#scr-readingsystem-support) | — | — | — | fumi never runs a book's scripts |
| [scr-readingsystem-support_iframe](https://w3c.github.io/epub-tests/#scr-readingsystem-support_iframe) | — | — | — | fumi never runs a book's scripts |
| [scr-readingsystem-support_iframe_svg](https://w3c.github.io/epub-tests/#scr-readingsystem-support_iframe_svg) | — | — | — | fumi never runs a book's scripts |
| [scr-readingsystem-support_svg](https://w3c.github.io/epub-tests/#scr-readingsystem-support_svg) | — | — | — | fumi never runs a book's scripts |
| [scr-storage-delete](https://w3c.github.io/epub-tests/#scr-storage-delete) | — | — | — | fumi never runs a book's scripts |
| [scr-support](https://w3c.github.io/epub-tests/#scr-support) | — | — | — | fumi never runs a book's scripts |
| [scr-support-fallback](https://w3c.github.io/epub-tests/#scr-support-fallback) | — | — | — | fumi never runs a book's scripts |
| [scr-support_iframe](https://w3c.github.io/epub-tests/#scr-support_iframe) | — | — | — | fumi never runs a book's scripts |
| [scr-support_origin](https://w3c.github.io/epub-tests/#scr-support_origin) | — | — | — | fumi never runs a book's scripts |
| [scr-support_origin_unique](https://w3c.github.io/epub-tests/#scr-support_origin_unique) | — | — | — | fumi never runs a book's scripts |
| [scr-support_scrolled-continuous](https://w3c.github.io/epub-tests/#scr-support_scrolled-continuous) | — | — | — | fumi never runs a book's scripts |
| [scr-support_scrolled-doc](https://w3c.github.io/epub-tests/#scr-support_scrolled-doc) | — | — | — | fumi never runs a book's scripts |
| [scr-support_svg](https://w3c.github.io/epub-tests/#scr-support_svg) | — | — | — | fumi never runs a book's scripts |

### Security

| Test | Chromium | WebKit | Firefox | Note |
|---|:---:|:---:|:---:|---|
| [sec-untrusted-consent_network](https://w3c.github.io/epub-tests/#sec-untrusted-consent_network) | — | — | — | links and network consent: needs a person |
| [sec-untrusted-consent_scripting](https://w3c.github.io/epub-tests/#sec-untrusted-consent_scripting) | — | — | — | fumi never runs a book's scripts |
