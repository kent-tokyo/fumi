use criterion::{Criterion, criterion_group, criterion_main};
use fumi_core::zip::testing::build;
use std::hint::black_box;

fn bench(c: &mut Criterion) {
    // A 400-page fixed-layout comic: large manifest and spine, as in real
    // Japanese e-comics.
    let mut opf = String::from(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata><meta property="rendition:layout">pre-paginated</meta></metadata><manifest>"#,
    );
    let mut spine = String::from(r#"<spine page-progression-direction="rtl">"#);
    for i in 0..400 {
        opf.push_str(&format!(
            r#"<item id="p{i}" href="xhtml/p-{i:03}.xhtml" media-type="application/xhtml+xml" properties="svg"/><item id="i{i}" href="image/i-{i:03}.jpg" media-type="image/jpeg"/>"#
        ));
        let side = if i % 2 == 0 { "right" } else { "left" };
        spine.push_str(&format!(
            r#"<itemref idref="p{i}" properties="page-spread-{side}"/>"#
        ));
    }
    opf.push_str("</manifest>");
    opf.push_str(&spine);
    opf.push_str("</spine></package>");
    let data = build(
        &[
            ("META-INF/container.xml", br#"<container><rootfiles><rootfile full-path="item/standard.opf"/></rootfiles></container>"#),
            ("item/standard.opf", opf.as_bytes()),
        ],
        true,
    );
    c.bench_function("open 400-page fixed-layout epub", |b| {
        b.iter(|| fumi_epub::Epub::open(black_box(&data)).unwrap())
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
