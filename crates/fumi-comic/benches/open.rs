use criterion::{Criterion, criterion_group, criterion_main};
use fumi_comic::Comic;
use fumi_core::zip::testing::build;
use std::hint::black_box;

/// A 300-page CBZ of stored ~200 KB "JPEGs" (header plus filler).
fn cbz() -> Vec<u8> {
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
    jpeg.extend([0u8; 14]);
    jpeg.extend([0xFF, 0xC0, 0, 11, 8, 0x06, 0x40, 0x04, 0x4C, 3, 0, 0, 0, 0]);
    jpeg.resize(200_000, 0x55);
    let names: Vec<String> = (1..=300).map(|i| format!("vol/{i}.jpg")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &jpeg[..])).collect();
    build(&files, false)
}

fn bench(c: &mut Criterion) {
    let data = cbz();
    c.bench_function("open 300-page cbz", |b| {
        b.iter(|| Comic::open(black_box(&data[..])).unwrap())
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
